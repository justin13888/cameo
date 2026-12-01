//! Unit tests for [`TvdbClient`]'s paging and body-truncation helpers, its
//! search types, config validation, and credential redaction.

use super::*;

#[test]
fn paged_reads_next_and_totals() {
    let links = Links {
        next: Some("https://next".into()),
        total_items: Some(1001),
        page_size: Some(500),
    };
    let page = paged(1, vec![1, 2], &links);
    assert!(page.has_next);
    assert_eq!(page.next_page(), Some(2));
    assert_eq!((page.total_pages, page.total_results), (3, 1001));

    let last = paged(3, vec![3], &Links::default());
    assert!(!last.has_next);
    assert_eq!((last.total_pages, last.total_results), (0, 0));

    let huge = Links {
        next: None,
        total_items: Some(u64::MAX),
        page_size: Some(1),
    };
    let page = paged(1, Vec::<u8>::new(), &huge);
    assert_eq!((page.total_pages, page.total_results), (u32::MAX, u32::MAX));

    // A zero page size cannot divide the total: the page count is unknown.
    let zero = Links {
        next: None,
        total_items: Some(10),
        page_size: Some(0),
    };
    let page = paged(1, Vec::<u8>::new(), &zero);
    assert_eq!((page.total_pages, page.total_results), (0, 10));
}

#[test]
fn truncate_body_names_empty_and_cuts_long_bodies() {
    assert_eq!(truncate_body("  "), "empty response body");
    assert_eq!(truncate_body(" x "), "x");
    assert_eq!(
        truncate_body(&"é".repeat(201)),
        format!("{}…", "é".repeat(200))
    );
}

#[test]
fn search_type_values_are_tvdbs() {
    assert_eq!(TvdbSearchType::Series.as_str(), "series");
    assert_eq!(TvdbSearchType::Movie.as_str(), "movie");
    assert_eq!(TvdbSearchType::Person.as_str(), "person");
    assert_eq!(TvdbSearchType::Company.as_str(), "company");
}

#[test]
fn new_rejects_invalid_config() {
    let err = TvdbClient::new(TvdbConfig::new("")).unwrap_err();
    assert!(matches!(err, TvdbError::InvalidConfig(_)), "{err:?}");
}

#[test]
fn debug_omits_credentials() {
    let client =
        TvdbClient::new(TvdbConfig::new("SECRETKEY").with_pin("SECRETPIN")).expect("valid config");
    let rendered = format!("{client:?}");
    assert!(!rendered.contains("SECRETKEY") && !rendered.contains("SECRETPIN"));
}

// ── Live ───────────────────────────────────────────────────────────────────

/// A client for the real API, or `None` (with a message on stderr) when
/// `TVDB_API_KEY` is unset or blank, so that a run without a key skips the
/// live tests. `TVDB_PIN` is needed only for user-supported keys.
#[cfg(feature = "live-tests")]
fn live_client() -> Option<TvdbClient> {
    let var = |name| std::env::var(name).ok().filter(|v| !v.trim().is_empty());
    let Some(key) = var("TVDB_API_KEY") else {
        eprintln!("skipped: TVDB_API_KEY is not set");
        return None;
    };
    let mut config = TvdbConfig::new(key);
    if let Some(pin) = var("TVDB_PIN") {
        config = config.with_pin(pin);
    }
    Some(TvdbClient::new(config).expect("valid config"))
}

/// `/movies/statuses` lists exactly the names `movie_status` was written for.
#[cfg(feature = "live-tests")]
#[tokio::test]
async fn live_movie_statuses_are_the_mapped_names() {
    use crate::providers::tvdb::response::TvdbStatus;

    let Some(client) = live_client() else { return };
    let envelope: Envelope<Vec<TvdbStatus>> =
        client.get("movies/statuses", &[]).await.expect("statuses");
    let mut names: Vec<_> = envelope
        .data
        .expect("data")
        .into_iter()
        .filter_map(|s| s.name)
        .collect();
    names.sort();
    assert_eq!(
        names,
        [
            "Announced",
            "Completed",
            "Filming / Post-Production",
            "Pre-Production",
            "Released",
        ]
    );
}

/// Login, search, series and episodes decode against the real API.
#[cfg(feature = "live-tests")]
#[tokio::test]
async fn live_smoke() {
    let Some(client) = live_client() else { return };
    let found = client
        .search("Breaking Bad", Some(TvdbSearchType::Series), None)
        .await
        .expect("search");
    assert!(!found.results.is_empty());

    // Breaking Bad
    let series = client.series_extended(81189).await.expect("series");
    assert_eq!(series.id, 81189);
    let episodes = client.series_episodes(81189, None).await.expect("episodes");
    assert!(!episodes.results.is_empty());
}

/// A movie found by search decodes against the real API.
#[cfg(feature = "live-tests")]
#[tokio::test]
async fn live_movie_extended() {
    use crate::unified::traits::SearchProvider;

    let Some(client) = live_client() else { return };
    let found = SearchProvider::search_movies(&client, "Fight Club", None)
        .await
        .expect("search");
    let crate::unified::media_id::NativeId::Num(id) = found.results[0].provider_id.native() else {
        panic!("numeric id");
    };
    let movie = client.movie_extended(*id).await.expect("movie");
    assert_eq!(movie.id, *id);
    assert!(movie.status.and_then(|s| s.name).is_some());
}
