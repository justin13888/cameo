use super::*;

/// Every public `ProviderError` variant is constructible.
#[test]
fn all_variants_construct() {
    let variants = [
        ProviderError::NotFound,
        ProviderError::WrongKind {
            actual: MatchKind::Movie,
        },
        ProviderError::Unsupported,
        ProviderError::RateLimited {
            retry_after: Some(Duration::from_secs(1)),
        },
        ProviderError::Auth("bad token".into()),
        ProviderError::Api {
            status: 500,
            message: "boom".into(),
        },
        ProviderError::Transport("connection reset".into()),
        ProviderError::Deserialization("bad json".into()),
        ProviderError::InvalidInput("negative id".into()),
        ProviderError::Other("misc".into()),
    ];
    // Each renders without panicking.
    for v in &variants {
        assert!(!v.to_string().is_empty());
    }
}

/// Every `ProviderError` variant renders its own exact message.
#[test]
fn every_variant_display_is_pinned() {
    let cases = [
        (ProviderError::NotFound, "resource not found"),
        (
            ProviderError::WrongKind {
                actual: MatchKind::Movie,
            },
            "the id names a movie, not the requested kind",
        ),
        (
            ProviderError::WrongKind {
                actual: MatchKind::TvShow,
            },
            "the id names a TV show, not the requested kind",
        ),
        (
            ProviderError::Unsupported,
            "operation not supported by this provider",
        ),
        (
            ProviderError::RateLimited { retry_after: None },
            "rate limited",
        ),
        (
            ProviderError::RateLimited {
                retry_after: Some(Duration::from_secs(7)),
            },
            "rate limited (retry after 7s)",
        ),
        (
            ProviderError::Auth("bad token".into()),
            "authentication failed: bad token",
        ),
        (
            ProviderError::Api {
                status: 500,
                message: "boom".into(),
            },
            "API error (HTTP 500): boom",
        ),
        (
            ProviderError::Transport("reset".into()),
            "transport error: reset",
        ),
        (
            ProviderError::Deserialization("bad json".into()),
            "deserialization error: bad json",
        ),
        (
            ProviderError::InvalidInput("negative id".into()),
            "invalid input: negative id",
        ),
        (ProviderError::Other("misc".into()), "provider error: misc"),
    ];
    for (err, expected) in cases {
        assert_eq!(err.to_string(), expected);
    }
}

/// `from_http_status` classifies every status branch, carrying the
/// message or `retry_after`.
#[test]
fn from_http_status_classifies_each_branch() {
    let retry = Some(Duration::from_secs(4));
    let map = |status| ProviderError::from_http_status(status, "msg".into(), retry);
    for status in [401, 403] {
        assert_eq!(map(status), ProviderError::Auth("msg".into()), "{status}");
    }
    assert_eq!(map(404), ProviderError::NotFound);
    assert_eq!(map(429), ProviderError::RateLimited { retry_after: retry });
    for status in [400, 418, 500, 503] {
        assert_eq!(
            map(status),
            ProviderError::Api {
                status,
                message: "msg".into()
            },
            "{status}"
        );
    }
}

/// A `reqwest::Error` whose request URL carries a v3 `api_key`: a send to
/// a loopback port nothing listens on, refused without leaving the host.
async fn reqwest_error_with_url() -> reqwest::Error {
    match reqwest::Client::new()
        .get("http://127.0.0.1:1/3/movie/1?api_key=SECRET")
        .send()
        .await
    {
        Ok(response) => panic!("expected a send error, got {response:?}"),
        Err(e) => e,
    }
}

/// `from_reqwest` keeps the original as `source()`, stripped of its URL,
/// classifies it, and describes it through the caller's closure.
#[tokio::test]
async fn transport_error_keeps_url_free_reqwest_source() {
    let original = reqwest_error_with_url().await;
    assert!(original.url().is_some(), "fixture must carry a URL");
    let err = TransportError::from_reqwest(original, |e| format!("described: {e}"));

    assert!(err.to_string().starts_with("described: "), "{err}");
    assert!(err.is_connect() && !err.is_timeout(), "{err:?}");
    let source = std::error::Error::source(&err).expect("source");
    let inner = source
        .downcast_ref::<reqwest::Error>()
        .expect("source downcasts to reqwest::Error");
    assert!(inner.url().is_none(), "source kept its URL: {inner:?}");
    assert!(!format!("{err:?}").contains("SECRET"), "{err:?}");
    // Clone shares the source.
    assert!(std::error::Error::source(&err.clone()).is_some());
}

/// `TransportError::new` classifies by its kind and has no source.
#[test]
fn transport_error_new_has_kind_and_no_source() {
    let err = TransportError::new(TransportKind::Timeout, "slow".into());
    assert!(err.is_timeout() && !err.is_connect());
    assert_eq!(err.to_string(), "slow");
    assert!(std::error::Error::source(&err).is_none());
    let err = TransportError::new(TransportKind::Connect, "refused".into());
    assert!(err.is_connect() && !err.is_timeout());
}

/// `DecodeError::json` prints the parser's message and returns the parser
/// error from `source()`; `DecodeError::new` has no source.
#[test]
fn decode_error_source_is_the_json_error() {
    let Err(json) = serde_json::from_str::<u32>("not json") else {
        panic!("expected a JSON error");
    };
    let text = json.to_string();
    let err = DecodeError::json(json);
    assert_eq!(err.to_string(), text);
    let source = std::error::Error::source(&err).expect("source");
    assert!(source.downcast_ref::<serde_json::Error>().is_some());
    assert!(std::error::Error::source(&err.clone()).is_some());

    let err = DecodeError::new("results[0].id".into());
    assert_eq!(err.to_string(), "results[0].id");
    assert!(std::error::Error::source(&err).is_none());
}
