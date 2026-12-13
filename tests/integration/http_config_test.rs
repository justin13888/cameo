//! Shared HTTP configuration: timeouts, `User-Agent` and redirect policy, for
//! TMDB and AniList (TheTVDB's redirect test is in `tvdb_client_test.rs`).

use std::time::Duration;

use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{any, header_regex, method},
};

/// A server on another origin that answers anything with 200, and its URL as
/// the client sees it: addressed as `localhost` rather than `127.0.0.1`, so
/// it is a different host from the provider mock.
async fn other_origin() -> (MockServer, String) {
    let other = MockServer::start().await;
    Mock::given(any())
        .respond_with(ResponseTemplate::new(200))
        .mount(&other)
        .await;
    let url = other.uri().replace("127.0.0.1", "localhost");
    (other, url)
}

/// A `302` pointing at `location`.
fn found(location: &str) -> ResponseTemplate {
    ResponseTemplate::new(302).insert_header("Location", location)
}

/// How many requests `server` received.
async fn hits(server: &MockServer) -> usize {
    server
        .received_requests()
        .await
        .map_or(0, |requests| requests.len())
}

// ── TMDB ──────────────────────────────────────────────────────────────────────

#[cfg(feature = "tmdb")]
mod tmdb {
    use cameo::providers::tmdb::{TmdbClient, TmdbConfig, TmdbError};
    use wiremock::matchers::path;

    use super::*;

    /// The client sends a `cameo/<version>` User-Agent. The mock only matches
    /// when that header is present, returning 401; an unmatched request would
    /// yield wiremock's default 404, so a 401 proves the UA was sent.
    #[tokio::test]
    async fn sends_cameo_user_agent() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/3/movie/550"))
            .and(header_regex("user-agent", r"^cameo/\d"))
            .respond_with(ResponseTemplate::new(401).set_body_raw(
                r#"{"status_code":7,"status_message":"Invalid API key."}"#,
                "application/json",
            ))
            .mount(&server)
            .await;
        let client = TmdbClient::new(TmdbConfig::new_with_base_url("t", server.uri())).unwrap();

        match client.movie_details(550).await.unwrap_err() {
            TmdbError::Api { status, .. } => assert_eq!(status, 401, "UA header did not match"),
            other => panic!("expected Api 401, got {other:?}"),
        }
    }

    /// A configured request timeout aborts a slow response as a transport error.
    ///
    /// The mock sets no `expect`: the timeout covers connecting and sending,
    /// so under heavy parallel load it can expire before the server has read
    /// the request, which is still the timeout this test is about.
    #[tokio::test]
    async fn request_timeout_is_honored() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/3/movie/550"))
            .respond_with(ResponseTemplate::new(200).set_delay(Duration::from_secs(10)))
            .mount(&server)
            .await;
        // Retry disabled: one attempt, no backoff sleep (timeout retries are
        // pinned in `retry_test.rs`).
        let config = TmdbConfig::new_with_base_url("t", server.uri())
            .with_request_timeout(Duration::from_millis(50))
            .with_retry(cameo::RetryPolicy::disabled());
        let client = TmdbClient::new(config).unwrap();

        match client.movie_details(550).await.unwrap_err() {
            TmdbError::Http(e) => assert!(e.is_timeout(), "expected a timeout, got {e:?}"),
            other => panic!("expected Http timeout, got {other:?}"),
        }
    }

    /// `movie_details(550)` against `server` under `policy` (`None`: the
    /// config default), reduced to `Ok` or the API error's status.
    async fn movie_details_status(
        server: &MockServer,
        policy: Option<cameo::RedirectPolicy>,
    ) -> Result<(), u16> {
        let mut config = TmdbConfig::new_with_base_url("t", server.uri());
        if let Some(policy) = policy {
            config = config.with_redirect_policy(policy);
        }
        let client = TmdbClient::new(config).unwrap();
        match client.movie_details(550).await {
            Ok(_) => Ok(()),
            Err(TmdbError::Api { status, .. }) => Err(status),
            Err(other) => panic!("expected an Api error, got {other:?}"),
        }
    }

    /// By default a `302` to another origin is not followed: the request
    /// never leaves the configured host, and the `302` surfaces as the error.
    #[tokio::test]
    async fn default_policy_does_not_follow_a_cross_origin_redirect() {
        let (other, other_url) = other_origin().await;
        let server = MockServer::start().await;
        Mock::given(any())
            .respond_with(found(&format!("{other_url}/landing")))
            .mount(&server)
            .await;

        assert_eq!(movie_details_status(&server, None).await, Err(302));
        assert_eq!(hits(&other).await, 0, "followed the redirect off-origin");
    }

    /// By default a `302` within the base URL's origin is followed.
    #[tokio::test]
    async fn default_policy_follows_a_same_origin_redirect() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/3/movie/550"))
            .respond_with(found(&format!("{}/moved", server.uri())))
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/moved"))
            .respond_with(ResponseTemplate::new(401).set_body_raw(
                r#"{"status_code":7,"status_message":"Invalid API key."}"#,
                "application/json",
            ))
            .expect(1)
            .mount(&server)
            .await;

        assert_eq!(movie_details_status(&server, None).await, Err(401));
    }

    /// `RedirectPolicy::None` follows not even a same-origin redirect.
    #[tokio::test]
    async fn none_policy_follows_no_redirect() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/3/movie/550"))
            .respond_with(found(&format!("{}/moved", server.uri())))
            .mount(&server)
            .await;

        let status = movie_details_status(&server, Some(cameo::RedirectPolicy::None)).await;
        assert_eq!(status, Err(302));
        assert_eq!(hits(&server).await, 1, "followed a redirect");
    }

    /// `RedirectPolicy::Any` restores following a redirect to another host.
    #[tokio::test]
    async fn any_policy_follows_a_cross_origin_redirect() {
        let (other, other_url) = other_origin().await;
        let server = MockServer::start().await;
        Mock::given(any())
            .respond_with(found(&format!("{other_url}/landing")))
            .mount(&server)
            .await;

        // The other host answers 200 with no body, which fails to decode.
        let config = TmdbConfig::new_with_base_url("t", server.uri())
            .with_redirect_policy(cameo::RedirectPolicy::Any);
        let client = TmdbClient::new(config).unwrap();
        let _ = client.movie_details(550).await;
        assert_eq!(hits(&other).await, 1, "did not follow the redirect");
    }
}

// ── AniList ───────────────────────────────────────────────────────────────────

#[cfg(feature = "anilist")]
mod anilist {
    use cameo::providers::anilist::{AniListClient, AniListConfig, AniListError};

    use super::*;

    fn empty_page() -> serde_json::Value {
        serde_json::json!({
            "data": { "Page": {
                "pageInfo": { "total": 0, "currentPage": 1, "lastPage": 1, "hasNextPage": false, "perPage": 20 },
                "media": []
            }}
        })
    }

    /// The client sends a `cameo/<version>` User-Agent. The mock only matches
    /// when the header is present; an unmatched request would fail, so a
    /// successful call proves the UA was sent.
    #[tokio::test]
    async fn sends_cameo_user_agent() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(header_regex("user-agent", r"^cameo/\d"))
            .respond_with(ResponseTemplate::new(200).set_body_json(empty_page()))
            .mount(&server)
            .await;
        let client = AniListClient::new(AniListConfig::new_with_base_url(server.uri())).unwrap();

        let result = client.search_tv_shows("anything", None).await;
        assert!(result.is_ok(), "UA header did not match: {result:?}");
    }

    /// A configured request timeout aborts a slow response as a transport error.
    #[tokio::test]
    async fn request_timeout_is_honored() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_json(empty_page())
                    .set_delay(Duration::from_secs(10)),
            )
            .mount(&server)
            .await;
        // Retry disabled: one attempt, no real backoff sleeps.
        let config = AniListConfig::new_with_base_url(server.uri())
            .with_request_timeout(Duration::from_millis(50))
            .with_retry(cameo::RetryPolicy::disabled());
        let client = AniListClient::new(config).unwrap();

        let err = client.search_tv_shows("anything", None).await.unwrap_err();
        let AniListError::Http(transport) = &err else {
            panic!("expected transport (timeout) error, got {err:?}");
        };
        assert!(transport.is_timeout(), "{transport:?}");
        // The original HTTP-client error stays reachable, without its URL.
        let original = std::error::Error::source(transport)
            .and_then(|e| e.downcast_ref::<reqwest::Error>())
            .unwrap_or_else(|| panic!("no reqwest source: {transport:?}"));
        assert!(
            original.is_timeout() && original.url().is_none(),
            "{original:?}"
        );
    }

    /// By default a `302` to another origin is not followed.
    #[tokio::test]
    async fn default_policy_does_not_follow_a_cross_origin_redirect() {
        let (other, other_url) = other_origin().await;
        let server = MockServer::start().await;
        Mock::given(any())
            .respond_with(found(&format!("{other_url}/landing")))
            .mount(&server)
            .await;
        let client = AniListClient::new(AniListConfig::new_with_base_url(server.uri())).unwrap();

        let err = client.search_tv_shows("anything", None).await.unwrap_err();
        assert!(
            matches!(err, AniListError::Status { status: 302, .. }),
            "{err:?}"
        );
        assert_eq!(hits(&other).await, 0, "followed the redirect off-origin");
    }
}
