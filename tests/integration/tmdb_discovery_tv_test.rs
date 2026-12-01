use std::time::Duration;

use cameo::{
    into_stream,
    providers::tmdb::{TmdbClient, TmdbConfig},
};
use futures::StreamExt;
use serde_json::json;
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{method, path, query_param},
};

async fn setup_mock_client() -> (MockServer, TmdbClient) {
    let server = MockServer::start().await;
    let client =
        TmdbClient::new(TmdbConfig::new_with_base_url("test-token", server.uri())).unwrap();
    (server, client)
}

#[tokio::test]
async fn tv_popular_list_deserializes_response() {
    let (server, client) = setup_mock_client().await;

    Mock::given(method("GET"))
        .and(path("/3/tv/popular"))
        .respond_with(ResponseTemplate::new(200).set_body_raw(
            include_str!("../fixtures/tv_popular_response.json"),
            "application/json",
        ))
        .mount(&server)
        .await;

    let page = client.popular_tv_shows(None).await.unwrap();

    assert_eq!(page.page, 1);
    assert_eq!(page.total_results, 200);
    assert_eq!(page.results.len(), 1);
    assert_eq!(page.results[0].provider_id, "tmdb:202250");
    assert_eq!(page.results[0].name, "Dirty Linen");
}

/// A stream over trending requests each page TMDB reports once, then ends.
#[tokio::test]
async fn trending_tv_stream_walks_every_page() {
    let (server, client) = setup_mock_client().await;

    for page in 1..=2 {
        Mock::given(method("GET"))
            .and(path("/3/trending/tv/week"))
            .and(query_param("page", page.to_string()))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "page": page,
                "results": [{ "id": page, "name": format!("Show {page}") }],
                "total_pages": 2,
                "total_results": 40,
            })))
            .expect(1)
            .mount(&server)
            .await;
    }

    let stream = into_stream(move |page| {
        let client = client.clone();
        async move {
            client
                .trending_tv_shows(cameo::TimeWindow::Week, Some(page))
                .await
        }
    });
    let items: Vec<_> = tokio::time::timeout(Duration::from_secs(60), stream.collect::<Vec<_>>())
        .await
        .expect("trending stream terminates");
    let ids: Vec<_> = items
        .iter()
        .map(|item| item.as_ref().unwrap().provider_id.to_string())
        .collect();
    assert_eq!(ids, ["tmdb:1", "tmdb:2"]);
}

/// A trending page past TMDB's limit is clamped to page 500, which is the
/// last page whatever total TMDB reports.
#[tokio::test]
async fn trending_tv_page_500_is_the_last_page() {
    let (server, client) = setup_mock_client().await;

    Mock::given(method("GET"))
        .and(path("/3/trending/tv/week"))
        .and(query_param("page", "500"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "page": 500,
            "results": [{ "id": 1396, "name": "Breaking Bad" }],
            "total_pages": 1000,
            "total_results": 20_000,
        })))
        .mount(&server)
        .await;

    let page = client
        .trending_tv_shows(cameo::TimeWindow::Week, Some(501))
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
async fn trending_tv_page_falls_back_to_the_requested_page() {
    let (server, client) = setup_mock_client().await;

    Mock::given(method("GET"))
        .and(path("/3/trending/tv/week"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "total_pages": 5 })))
        .mount(&server)
        .await;

    let page = client
        .trending_tv_shows(cameo::TimeWindow::Week, Some(2))
        .await
        .unwrap();

    assert_eq!(page.page, 2);
    assert_eq!(page.next_page(), Some(3));
}

/// The discover builder's page 500 of a longer result set is the last page.
#[tokio::test]
async fn discover_tv_page_500_is_the_last_page() {
    let (server, client) = setup_mock_client().await;

    Mock::given(method("GET"))
        .and(path("/3/discover/tv"))
        .and(query_param("page", "500"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "page": 500,
            "results": [{ "id": 1396, "name": "Breaking Bad" }],
            "total_pages": 1000,
            "total_results": 20_000,
        })))
        .mount(&server)
        .await;

    let page = client.discover_tv().page(500).execute().await.unwrap();

    assert_eq!(page.page, 500);
    assert!(!page.has_next);
    assert_eq!(page.next, None);
    assert_eq!(page.total_pages, 500);
}

#[tokio::test]
async fn tv_top_rated_list_deserializes_response() {
    let (server, client) = setup_mock_client().await;

    Mock::given(method("GET"))
        .and(path("/3/tv/top_rated"))
        .respond_with(ResponseTemplate::new(200).set_body_raw(
            include_str!("../fixtures/tv_top_rated_response.json"),
            "application/json",
        ))
        .mount(&server)
        .await;

    let page = client.top_rated_tv_shows(None).await.unwrap();

    assert_eq!(page.page, 1);
    assert_eq!(page.total_results, 100);
    assert_eq!(page.results.len(), 1);
    assert_eq!(page.results[0].provider_id, "tmdb:130392");
    assert_eq!(page.results[0].name, "The D'Amelio Show");
}
