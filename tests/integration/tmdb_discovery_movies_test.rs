use std::time::Duration;

use cameo::{
    RateLimit, into_stream,
    providers::tmdb::{TmdbClient, TmdbConfig},
};
use futures::StreamExt;
use serde_json::json;
use wiremock::{
    Mock, MockServer, Request, Respond, ResponseTemplate,
    matchers::{method, path, query_param},
};

fn setup_tmdb_client(server: &MockServer) -> TmdbClient {
    TmdbClient::new(TmdbConfig::new_with_base_url("test-token", server.uri())).unwrap()
}

/// Bound on a whole-stream test, so a stream that never ends fails instead of
/// hanging the suite.
const STREAM_BOUND: Duration = Duration::from_secs(60);

/// A list response for the requested `page` (default `1`) holding one movie
/// with id `page`, claiming `total_pages` pages: more than TMDB lets a client
/// request.
struct EchoPage {
    total_pages: u32,
}

impl Respond for EchoPage {
    fn respond(&self, request: &Request) -> ResponseTemplate {
        let page: u32 = request
            .url
            .query_pairs()
            .find(|(k, _)| k == "page")
            .and_then(|(_, v)| v.parse().ok())
            .unwrap_or(1);
        ResponseTemplate::new(200).set_body_json(json!({
            "page": page,
            "results": [{ "id": page, "title": format!("Movie {page}") }],
            "total_pages": self.total_pages,
            "total_results": u64::from(self.total_pages) * 20,
        }))
    }
}

// ── Trending ──────────────────────────────────────────────────────────────────

#[tokio::test]
async fn trending_movies_deserializes_response() {
    let server = MockServer::start().await;
    let client = setup_tmdb_client(&server);

    Mock::given(method("GET"))
        .and(path("/3/trending/movie/week"))
        .respond_with(ResponseTemplate::new(200).set_body_raw(
            include_str!("../fixtures/trending_movies_response.json"),
            "application/json",
        ))
        .mount(&server)
        .await;

    let page = client
        .trending_movies(cameo::TimeWindow::Week, None)
        .await
        .unwrap();

    assert_eq!(page.page, 1);
    assert_eq!(page.total_results, 1);
    assert_eq!(page.results.len(), 1);
    assert_eq!(page.results[0].provider_id, "tmdb:550");
    assert_eq!(page.results[0].title, "Fight Club");
}

/// A stream over trending requests each page TMDB reports once, then ends.
#[tokio::test]
async fn trending_movies_stream_walks_every_page() {
    let server = MockServer::start().await;
    let client = setup_tmdb_client(&server);

    Mock::given(method("GET"))
        .and(path("/3/trending/movie/day"))
        .respond_with(EchoPage { total_pages: 3 })
        .expect(3)
        .mount(&server)
        .await;

    let stream = into_stream(move |page| {
        let client = client.clone();
        async move {
            client
                .trending_movies(cameo::TimeWindow::Day, Some(page))
                .await
        }
    });
    let items: Vec<_> = tokio::time::timeout(STREAM_BOUND, stream.collect::<Vec<_>>())
        .await
        .expect("trending stream terminates");
    let ids: Vec<_> = items
        .iter()
        .map(|item| item.as_ref().unwrap().provider_id.to_string())
        .collect();
    assert_eq!(ids, ["tmdb:1", "tmdb:2", "tmdb:3"]);
}

/// A trending page past TMDB's limit is clamped to page 500, which is the
/// last page whatever total TMDB reports.
#[tokio::test]
async fn trending_movies_page_500_is_the_last_page() {
    let server = MockServer::start().await;
    let client = setup_tmdb_client(&server);

    Mock::given(method("GET"))
        .and(path("/3/trending/movie/day"))
        .and(query_param("page", "500"))
        .respond_with(EchoPage { total_pages: 1000 })
        .mount(&server)
        .await;

    let page = client
        .trending_movies(cameo::TimeWindow::Day, Some(501))
        .await
        .unwrap();

    assert_eq!(page.page, 500);
    assert!(!page.has_next);
    assert_eq!(page.next, None);
    assert_eq!(page.total_pages, 500);
    assert_eq!(page.total_results, 20_000);
}

/// A trending body without a page number falls back to the requested page.
#[tokio::test]
async fn trending_movies_page_falls_back_to_the_requested_page() {
    let server = MockServer::start().await;
    let client = setup_tmdb_client(&server);

    Mock::given(method("GET"))
        .and(path("/3/trending/movie/day"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "total_pages": 5 })))
        .mount(&server)
        .await;

    let page = client
        .trending_movies(cameo::TimeWindow::Day, Some(2))
        .await
        .unwrap();

    assert_eq!(page.page, 2);
    assert_eq!(page.next_page(), Some(3));
}

/// TMDB honours `page` on the movie trending list, though its spec omits it.
#[cfg(feature = "live-tests")]
#[tokio::test]
async fn live_trending_movies_page_two_differs_from_page_one() {
    let token = std::env::var("TMDB_API_TOKEN").expect("TMDB_API_TOKEN must be set for live tests");
    let c = TmdbClient::new(TmdbConfig::new(token).with_language("en-US")).unwrap();
    let first = c
        .trending_movies(cameo::TimeWindow::Week, None)
        .await
        .unwrap();
    let second = c
        .trending_movies(cameo::TimeWindow::Week, Some(2))
        .await
        .unwrap();

    assert!(first.has_next);
    assert_eq!(second.page, 2);
    assert!(!second.results.is_empty());
    assert_ne!(first.results[0].provider_id, second.results[0].provider_id);
}

// ── Popular ───────────────────────────────────────────────────────────────────

/// Page 500 of a result set TMDB says is longer is the last page the client
/// can request, so it advertises no next page and caps `total_pages` at 500.
#[tokio::test]
async fn popular_movies_page_500_is_the_last_page() {
    let server = MockServer::start().await;
    let client = setup_tmdb_client(&server);

    Mock::given(method("GET"))
        .and(path("/3/movie/popular"))
        .and(query_param("page", "500"))
        .respond_with(EchoPage { total_pages: 1000 })
        .mount(&server)
        .await;

    let page = client.popular_movies(Some(500)).await.unwrap();

    assert_eq!(page.page, 500);
    assert!(!page.has_next);
    assert_eq!(page.next, None);
    assert_eq!(page.total_pages, 500);
    assert_eq!(page.total_results, 20_000);
}

/// A stream over a list TMDB says has 1000 pages ends after page 500 instead
/// of re-fetching page 500 forever.
#[tokio::test]
async fn popular_movies_stream_terminates_at_the_page_limit() {
    let server = MockServer::start().await;
    let client = TmdbClient::new(
        TmdbConfig::new_with_base_url("test-token", server.uri())
            .with_rate_limit(RateLimit::per(10_000, Duration::from_secs(1))),
    )
    .unwrap();

    Mock::given(method("GET"))
        .and(path("/3/movie/popular"))
        .respond_with(EchoPage { total_pages: 1000 })
        .expect(500)
        .mount(&server)
        .await;

    let stream = into_stream(move |page| {
        let client = client.clone();
        async move { client.popular_movies(Some(page)).await }
    });
    let items: Vec<_> = tokio::time::timeout(STREAM_BOUND, stream.collect::<Vec<_>>())
        .await
        .expect("popular stream terminates");

    assert_eq!(items.len(), 500);
    assert_eq!(items[499].as_ref().unwrap().provider_id, "tmdb:500");
}

#[tokio::test]
async fn popular_movies_deserializes_response() {
    let server = MockServer::start().await;
    let client = setup_tmdb_client(&server);

    Mock::given(method("GET"))
        .and(path("/3/movie/popular"))
        .respond_with(ResponseTemplate::new(200).set_body_raw(
            include_str!("../fixtures/popular_movies_response.json"),
            "application/json",
        ))
        .mount(&server)
        .await;

    let page = client.popular_movies(None).await.unwrap();

    assert_eq!(page.page, 1);
    assert_eq!(page.total_results, 200);
    assert_eq!(page.results.len(), 1);
    assert_eq!(page.results[0].provider_id, "tmdb:157336");
    assert_eq!(page.results[0].title, "Interstellar");
}

// ── Top Rated ─────────────────────────────────────────────────────────────────

#[tokio::test]
async fn top_rated_movies_deserializes_response() {
    let server = MockServer::start().await;
    let client = setup_tmdb_client(&server);

    Mock::given(method("GET"))
        .and(path("/3/movie/top_rated"))
        .respond_with(ResponseTemplate::new(200).set_body_raw(
            include_str!("../fixtures/top_rated_movies_response.json"),
            "application/json",
        ))
        .mount(&server)
        .await;

    let page = client.top_rated_movies(None).await.unwrap();

    assert_eq!(page.page, 1);
    assert_eq!(page.total_results, 100);
    assert_eq!(page.results.len(), 1);
    assert_eq!(page.results[0].provider_id, "tmdb:278");
    assert_eq!(page.results[0].title, "The Shawshank Redemption");
}

// ── Discover ─────────────────────────────────────────────────────────────────

#[tokio::test]
async fn discover_movies_execute_deserializes_response() {
    let server = MockServer::start().await;
    let client = setup_tmdb_client(&server);

    Mock::given(method("GET"))
        .and(path("/3/discover/movie"))
        .respond_with(ResponseTemplate::new(200).set_body_raw(
            include_str!("../fixtures/discover_movies_response.json"),
            "application/json",
        ))
        .mount(&server)
        .await;

    let page = client.discover_movies().execute().await.unwrap();

    assert_eq!(page.page, 1);
    assert_eq!(page.total_results, 1);
    assert_eq!(page.results.len(), 1);
    assert_eq!(page.results[0].provider_id, "tmdb:550");
    assert_eq!(page.results[0].title, "Fight Club");
}

/// The discover builder's page 500 of a longer result set is the last page.
#[tokio::test]
async fn discover_movies_page_500_is_the_last_page() {
    let server = MockServer::start().await;
    let client = setup_tmdb_client(&server);

    Mock::given(method("GET"))
        .and(path("/3/discover/movie"))
        .and(query_param("page", "500"))
        .respond_with(EchoPage { total_pages: 1000 })
        .mount(&server)
        .await;

    let page = client.discover_movies().page(500).execute().await.unwrap();

    assert_eq!(page.page, 500);
    assert!(!page.has_next);
    assert_eq!(page.next, None);
    assert_eq!(page.total_pages, 500);
}

#[tokio::test]
async fn discover_tv_execute_deserializes_response() {
    let server = MockServer::start().await;
    let client = setup_tmdb_client(&server);

    Mock::given(method("GET"))
        .and(path("/3/discover/tv"))
        .respond_with(ResponseTemplate::new(200).set_body_raw(
            include_str!("../fixtures/discover_tv_response.json"),
            "application/json",
        ))
        .mount(&server)
        .await;

    let page = client.discover_tv().execute().await.unwrap();

    assert_eq!(page.page, 1);
    assert_eq!(page.total_results, 1);
    assert_eq!(page.results.len(), 1);
    assert_eq!(page.results[0].provider_id, "tmdb:202250");
    assert_eq!(page.results[0].name, "Dirty Linen");
}
