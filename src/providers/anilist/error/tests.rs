use super::*;
use crate::providers::http::test_support::{json_error, reqwest_builder_error};

/// Table-driven: every `AniListError` variant maps to the pinned
/// `ProviderError`.
#[test]
fn maps_every_anilist_error_branch() {
    let retry = Some(Duration::from_secs(5));
    let status = |status| AniListError::Status {
        status,
        retry_after: retry,
        message: "msg".into(),
    };
    for code in [401, 403] {
        match ProviderError::from(status(code)) {
            ProviderError::Auth(m) => assert_eq!(m, "msg", "status {code}"),
            other => panic!("status {code}: expected Auth, got {other:?}"),
        }
    }
    assert!(matches!(
        ProviderError::from(status(404)),
        ProviderError::NotFound
    ));
    match ProviderError::from(status(429)) {
        ProviderError::RateLimited { retry_after } => assert_eq!(retry_after, retry),
        other => panic!("expected RateLimited, got {other:?}"),
    }
    for code in [400, 500, 502] {
        match ProviderError::from(status(code)) {
            ProviderError::Api { status: s, message } => {
                assert_eq!((s, message.as_str()), (code, "msg"));
            }
            other => panic!("status {code}: expected Api, got {other:?}"),
        }
    }

    let http = reqwest_builder_error();
    let http_text = http.to_string();
    match ProviderError::from(AniListError::from_reqwest(http)) {
        ProviderError::Transport(m) => assert_eq!(m, http_text),
        other => panic!("expected Transport, got {other:?}"),
    }

    let json = json_error();
    let json_text = json.to_string();
    match ProviderError::from(AniListError::Deserialization(DecodeError::json(json))) {
        ProviderError::Deserialization(m) => assert_eq!(m, json_text),
        other => panic!("expected Deserialization, got {other:?}"),
    }

    match ProviderError::from(AniListError::InvalidConfig("per_page".into())) {
        ProviderError::InvalidInput(m) => assert_eq!(m, "per_page"),
        other => panic!("expected InvalidInput, got {other:?}"),
    }
    match ProviderError::from(AniListError::InvalidInput("id".into())) {
        ProviderError::InvalidInput(m) => assert_eq!(m, "id"),
        other => panic!("expected InvalidInput, got {other:?}"),
    }
    assert!(matches!(
        ProviderError::from(AniListError::NotFound),
        ProviderError::NotFound
    ));
    for actual in [MatchKind::Movie, MatchKind::TvShow] {
        let err = AniListError::WrongKind { actual };
        assert!(!err.is_retryable(), "{actual:?}");
        assert_eq!(
            ProviderError::from(err),
            ProviderError::WrongKind { actual }
        );
    }
    assert_eq!(
        AniListError::WrongKind {
            actual: MatchKind::TvShow
        }
        .to_string(),
        "the AniList id names a TV show, not the requested kind"
    );
    match ProviderError::from(AniListError::NoData) {
        ProviderError::Other(m) => assert_eq!(m, "no data returned"),
        other => panic!("expected Other, got {other:?}"),
    }
    match ProviderError::from(AniListError::PageOutOfRange {
        field: "total",
        value: -1,
    }) {
        ProviderError::Deserialization(m) => {
            assert_eq!(m, "AniList reported an out-of-range `total`: -1");
        }
        other => panic!("expected Deserialization, got {other:?}"),
    }
}

/// A GraphQL 429 keeps the response's `retry_after`; an unclassified
/// GraphQL error keeps the joined messages in `Other`.
#[test]
fn maps_anilist_graphql_retry_after_and_other_message() {
    let errors = |v| serde_json::from_value(v).expect("valid GraphQL error fixture");
    let limited = AniListError::GraphQL {
        errors: errors(serde_json::json!([{ "message": "slow down", "status": 429 }])),
        retry_after: Some(Duration::from_secs(9)),
    };
    match ProviderError::from(limited) {
        ProviderError::RateLimited { retry_after } => {
            assert_eq!(retry_after, Some(Duration::from_secs(9)));
        }
        other => panic!("expected RateLimited, got {other:?}"),
    }
    let unclassified = AniListError::GraphQL {
        errors: errors(serde_json::json!([{ "message": "a" }, { "message": "b" }])),
        retry_after: None,
    };
    match ProviderError::from(unclassified) {
        ProviderError::Other(m) => assert_eq!(m, "GraphQL errors: a; b"),
        other => panic!("expected Other, got {other:?}"),
    }
}

#[test]
fn maps_anilist_error() {
    assert!(matches!(
        ProviderError::from(AniListError::NotFound),
        ProviderError::NotFound
    ));
    assert!(matches!(
        ProviderError::from(AniListError::Status {
            status: 429,
            retry_after: Some(Duration::from_secs(5)),
            message: "x".into(),
        }),
        ProviderError::RateLimited {
            retry_after: Some(_)
        }
    ));
    assert!(matches!(
        ProviderError::from(AniListError::InvalidConfig("x".into())),
        ProviderError::InvalidInput(_)
    ));
}

fn gql(errors: serde_json::Value) -> AniListError {
    AniListError::GraphQL {
        errors: serde_json::from_value(errors).expect("valid GraphQL error fixture"),
        retry_after: None,
    }
}

#[test]
fn maps_anilist_graphql_5xx_to_api() {
    let err = ProviderError::from(gql(serde_json::json!([
        { "message": "Bad input", "status": 400 },
        { "message": "Internal", "status": 500 }
    ])));
    match err {
        ProviderError::Api { status, message } => {
            assert_eq!(status, 500, "5xx outranks 4xx");
            assert_eq!(message, "Bad input; Internal");
        }
        other => panic!("expected Api, got {other:?}"),
    }
}

#[test]
fn maps_anilist_graphql_special_statuses() {
    assert!(matches!(
        ProviderError::from(gql(serde_json::json!([
            { "message": "Internal", "status": 500 },
            { "message": "Too Many Requests.", "status": 429 }
        ]))),
        ProviderError::RateLimited { .. }
    ));
    assert!(matches!(
        ProviderError::from(gql(serde_json::json!([
            { "message": "Not Found.", "status": 404 }
        ]))),
        ProviderError::NotFound
    ));
    assert!(matches!(
        ProviderError::from(gql(serde_json::json!([
            { "message": "Invalid token", "status": 401 }
        ]))),
        ProviderError::Auth(_)
    ));
    assert!(matches!(
        ProviderError::from(gql(serde_json::json!([
            { "message": "Forbidden", "status": 403 }
        ]))),
        ProviderError::Auth(_)
    ));
    // A 5xx outranks an auth status.
    assert!(matches!(
        ProviderError::from(gql(serde_json::json!([
            { "message": "Forbidden", "status": 403 },
            { "message": "Internal", "status": 502 }
        ]))),
        ProviderError::Api { status: 502, .. }
    ));
    // No HTTP-error status at all stays `Other`.
    assert!(matches!(
        ProviderError::from(gql(serde_json::json!([
            { "message": "no status" },
            { "message": "non-fatal", "status": 200 }
        ]))),
        ProviderError::Other(_)
    ));
}

/// GraphQL statuses outside `u16` (or outside 429/5xx) are not retryable.
#[test]
fn graphql_retryability_follows_the_shared_status_rule() {
    assert!(gql(serde_json::json!([{ "message": "a", "status": 503 }])).is_retryable());
    assert!(gql(serde_json::json!([{ "message": "a", "status": 429 }])).is_retryable());
    assert!(!gql(serde_json::json!([{ "message": "a", "status": 404 }])).is_retryable());
    assert!(!gql(serde_json::json!([{ "message": "a", "status": 65_965 }])).is_retryable());
    assert!(!gql(serde_json::json!([{ "message": "a", "status": -500 }])).is_retryable());
}

/// Connect failures and timeouts are transient; other transport failures are not.
#[test]
fn transport_retryability_follows_the_failure_kind() {
    use crate::core::error::TransportKind;
    let http = |kind| AniListError::Http(TransportError::new(kind, "x".into()));
    assert!(http(TransportKind::Connect).is_retryable());
    assert!(http(TransportKind::Timeout).is_retryable());
    assert!(!http(TransportKind::Other).is_retryable());
}
