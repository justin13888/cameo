use cameo::{
    AlternativeTitle, DetailProvider, MatchKind, MediaId, ProviderError, TitleKind,
    providers::anilist::{AniListClient, AniListConfig, AniListError},
    unified::Genre,
};
use serde_json::json;
use wiremock::{Mock, MockServer, ResponseTemplate, matchers::method};

async fn mock_client(body: serde_json::Value) -> (MockServer, AniListClient) {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(200).set_body_json(body))
        .mount(&server)
        .await;
    let client = AniListClient::new(AniListConfig::new_with_base_url(server.uri())).unwrap();
    (server, client)
}

async fn mock_client_str(body: &'static str) -> (MockServer, AniListClient) {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(200).set_body_raw(body, "application/json"))
        .mount(&server)
        .await;
    let client = AniListClient::new(AniListConfig::new_with_base_url(server.uri())).unwrap();
    (server, client)
}

// ── movie_details ─────────────────────────────────────────────────────────────

#[tokio::test]
async fn movie_details_returns_correct_fields() {
    let (_server, client) = mock_client_str(include_str!(
        "../fixtures/anilist_media_details_response.json"
    ))
    .await;

    let result = client.movie_details(1535).await.unwrap();

    // Provider ID and title
    assert_eq!(result.movie.provider_id, "anilist:1535");
    assert_eq!(result.movie.title, "Your Name.");
    assert_eq!(result.video, None);
    // Overview / description
    assert!(
        result
            .movie
            .overview
            .as_deref()
            .unwrap_or("")
            .contains("strangers")
    );
    // Release date
    assert_eq!(
        result.movie.release_date.map(|d| d.to_string()).as_deref(),
        Some("2016-08-26")
    );
    // Poster URL from coverImage.extraLarge
    assert_eq!(
        result.movie.poster_url.as_deref(),
        Some("https://s4.anilist.co/file/anilistcdn/media/anime/cover/large/bx1535.jpg")
    );
    // vote_average (86 / 10)
    assert_eq!(result.movie.vote_average, Some(8.6));
    // Runtime
    assert_eq!(result.runtime, Some(106));
    // Production companies
    assert_eq!(
        result
            .production_companies
            .iter()
            .map(|c| c.name.as_str())
            .collect::<Vec<_>>(),
        vec!["CoMix Wave Films"]
    );
    // Adult flag
    assert_eq!(result.movie.adult, Some(false));
    // Original language from countryOfOrigin "JP"
    assert_eq!(result.movie.original_language.as_deref(), Some("ja"));
    // Genres: Drama, Romance, Supernatural
    assert!(result.movie.genres.contains(&Genre::Drama));
    assert!(result.movie.genres.contains(&Genre::Romance));
    assert!(result.movie.genres.contains(&Genre::Supernatural));
    // Every title variant is kept: English and romaji share the same text but
    // are distinct kinds, the native title carries the origin language, and
    // synonyms follow.
    assert_eq!(result.movie.original_title.as_deref(), Some("君の名は。"));
    assert_eq!(
        result.movie.alternative_titles,
        vec![
            AlternativeTitle::new("Your Name.", TitleKind::English).with_language("en"),
            AlternativeTitle::new("Your Name.", TitleKind::Romanized),
            AlternativeTitle::new("君の名は。", TitleKind::Native).with_language("ja"),
            AlternativeTitle::new("Kimi no Na wa.", TitleKind::Synonym),
        ]
    );
}

#[tokio::test]
async fn movie_details_score_converted_to_ten_scale() {
    let body = json!({
        "data": {
            "Media": {
                "id": 1,
                "title": { "romaji": "Test", "english": "Test", "native": "Test" },
                "description": null,
                "startDate": { "year": 2020, "month": 1, "day": 1 },
                "endDate": null,
                "coverImage": { "large": null, "extraLarge": null },
                "bannerImage": null,
                "genres": [],
                "popularity": 0,
                "averageScore": 85,
                "episodes": 1,
                "duration": 90,
                "status": "FINISHED",
                "format": "MOVIE",
                "countryOfOrigin": "JP",
                "isAdult": false,
                "season": null,
                "seasonYear": null,
                "studios": { "nodes": [] }
            }
        }
    });
    let (_server, client) = mock_client(body).await;

    let result = client.movie_details(1).await.unwrap();

    assert_eq!(result.movie.vote_average, Some(8.5));
}

#[tokio::test]
async fn movie_details_graphql_error_propagates() {
    let body = json!({ "errors": [{ "message": "Not Found.", "status": 404 }] });
    let (_server, client) = mock_client(body).await;

    let err = client.movie_details(9999).await.unwrap_err();

    assert!(matches!(err, AniListError::NotFound));
}

// ── tv_show_details ───────────────────────────────────────────────────────────

#[tokio::test]
async fn tv_show_details_returns_correct_fields() {
    let body = json!({
        "data": {
            "Media": {
                "id": 16498,
                "title": { "romaji": "Shingeki no Kyojin", "english": "Attack on Titan", "native": "進撃の巨人" },
                "synonyms": ["AoT", "SnK", ""],
                "description": "Humanity fights giants.",
                "startDate": { "year": 2013, "month": 4, "day": 7 },
                "endDate": { "year": 2013, "month": 9, "day": 29 },
                "coverImage": { "large": "https://example.com/cover.jpg", "extraLarge": "https://example.com/cover_xl.jpg" },
                "bannerImage": null,
                "genres": ["Action", "Drama"],
                "popularity": 500000,
                "averageScore": 84,
                "episodes": 25,
                "duration": 24,
                "status": "FINISHED",
                "format": "TV",
                "countryOfOrigin": "JP",
                "isAdult": false,
                "season": "SPRING",
                "seasonYear": 2013,
                "studios": { "nodes": [{ "name": "Wit Studio" }] }
            }
        }
    });
    let (_server, client) = mock_client(body).await;

    let result = client.tv_show_details(16498).await.unwrap();

    assert_eq!(result.show.provider_id, "anilist:16498");
    assert_eq!(result.show.name, "Attack on Titan");
    assert_eq!(result.show.vote_average, Some(8.4));
    // The extra-large cover is preferred over the large one.
    assert_eq!(
        result.show.poster_url.as_deref(),
        Some("https://example.com/cover_xl.jpg")
    );
    // Romaji is kept alongside the English headline name; empty synonyms are
    // skipped.
    assert_eq!(
        result.show.alternative_titles,
        vec![
            AlternativeTitle::new("Attack on Titan", TitleKind::English).with_language("en"),
            AlternativeTitle::new("Shingeki no Kyojin", TitleKind::Romanized),
            AlternativeTitle::new("進撃の巨人", TitleKind::Native).with_language("ja"),
            AlternativeTitle::new("AoT", TitleKind::Synonym),
            AlternativeTitle::new("SnK", TitleKind::Synonym),
        ]
    );
    assert_eq!(result.in_production, Some(false));
}

/// Minimal AniList TV details body with the given `status`.
fn tv_details_body_with_status(status: serde_json::Value) -> serde_json::Value {
    json!({
        "data": {
            "Media": {
                "id": 16498,
                "title": { "romaji": "Shingeki no Kyojin" },
                "status": status,
                "format": "TV"
            }
        }
    })
}

#[tokio::test]
async fn tv_show_details_releasing_is_in_production() {
    let (_server, client) = mock_client(tv_details_body_with_status(json!("RELEASING"))).await;

    let result = client.tv_show_details(16498).await.unwrap();

    assert_eq!(result.in_production, Some(true));
    assert_eq!(result.status, Some(cameo::SeriesStatus::ReturningSeries));
    assert_eq!(result.show.status, result.status);
}

#[tokio::test]
async fn tv_show_details_maps_every_anilist_status() {
    for (raw, expected) in [
        ("FINISHED", cameo::SeriesStatus::Ended),
        ("NOT_YET_RELEASED", cameo::SeriesStatus::Planned),
        ("CANCELLED", cameo::SeriesStatus::Cancelled),
        ("HIATUS", cameo::SeriesStatus::Hiatus),
        // An unknown value is kept verbatim rather than dropped.
        (
            "SOME_NEW_STATUS",
            cameo::SeriesStatus::Other("SOME_NEW_STATUS".to_string()),
        ),
    ] {
        let (_server, client) = mock_client(tv_details_body_with_status(json!(raw))).await;
        let result = client.tv_show_details(16498).await.unwrap();
        assert_eq!(result.status, Some(expected), "status {raw}");
    }
}

#[tokio::test]
async fn tv_show_details_unknown_status_leaves_in_production_unknown() {
    let (_server, client) = mock_client(tv_details_body_with_status(json!(null))).await;

    let result = client.tv_show_details(16498).await.unwrap();

    assert_eq!(result.in_production, None);
    assert_eq!(result.status, None);
}

#[tokio::test]
async fn tv_show_details_graphql_error_propagates() {
    let body = json!({ "errors": [{ "message": "Not Found.", "status": 404 }] });
    let (_server, client) = mock_client(body).await;

    let err = client.tv_show_details(9999).await.unwrap_err();

    assert!(matches!(err, AniListError::NotFound));
}

// ── person_details ────────────────────────────────────────────────────────────

#[tokio::test]
async fn person_details_returns_correct_fields() {
    let (_server, client) = mock_client_str(include_str!(
        "../fixtures/anilist_staff_details_response.json"
    ))
    .await;

    let result = client.person_details(95061).await.unwrap();

    assert_eq!(result.person.provider_id, "anilist:staff:95061");
    assert_eq!(result.person.name, "Yuki Kaji");
    assert_eq!(
        result.birthday.map(|d| d.to_string()).as_deref(),
        Some("1986-09-03")
    );
}

#[tokio::test]
async fn person_details_graphql_error_propagates() {
    let body = json!({ "errors": [{ "message": "Not Found.", "status": 404 }] });
    let (_server, client) = mock_client(body).await;

    let err = client.person_details(9999).await.unwrap_err();

    assert!(matches!(err, AniListError::NotFound));
}

// ── Kind check ────────────────────────────────────────────────────────────────

fn media_body(format: Option<&str>) -> serde_json::Value {
    json!({ "data": { "Media": { "id": 7, "title": { "romaji": "Title" }, "format": format } } })
}

#[tokio::test]
async fn movie_details_of_a_series_is_wrong_kind() {
    for format in ["TV", "TV_SHORT", "ONA", "OVA", "SPECIAL"] {
        let (_server, client) = mock_client(media_body(Some(format))).await;
        let err = client.movie_details(7).await.unwrap_err();
        assert!(
            matches!(
                err,
                AniListError::WrongKind {
                    actual: MatchKind::TvShow
                }
            ),
            "{format}: {err:?}"
        );
    }
}

#[tokio::test]
async fn tv_show_details_of_a_movie_is_wrong_kind() {
    let (server, client) = mock_client(media_body(Some("MOVIE"))).await;
    let err = client.tv_show_details(7).await.unwrap_err();
    assert!(
        matches!(
            err,
            AniListError::WrongKind {
                actual: MatchKind::Movie
            }
        ),
        "{err:?}"
    );
    // The kind comes from the one details request: nothing is re-fetched.
    assert_eq!(server.received_requests().await.unwrap().len(), 1);
}

#[tokio::test]
async fn trait_details_of_the_other_kind_are_wrong_kind_not_not_found() {
    let id = MediaId::anilist(7);
    let (_server, client) = mock_client(media_body(Some("MOVIE"))).await;
    let err = DetailProvider::tv_show_details(&client, &id)
        .await
        .unwrap_err();
    assert_eq!(
        err,
        ProviderError::WrongKind {
            actual: MatchKind::Movie
        }
    );

    let (_server, client) = mock_client(media_body(Some("TV"))).await;
    let err = DetailProvider::movie_details(&client, &id)
        .await
        .unwrap_err();
    assert_eq!(
        err,
        ProviderError::WrongKind {
            actual: MatchKind::TvShow
        }
    );
}

#[tokio::test]
async fn details_of_an_unclassified_format_are_returned_as_either_kind() {
    for format in [None, Some("MUSIC"), Some("SOME_NEW_FORMAT")] {
        let (_server, client) = mock_client(media_body(format)).await;
        client.movie_details(7).await.expect("movie details");
        client.tv_show_details(7).await.expect("TV show details");
    }
}

// ── Live tests (require real AniList network access) ──────────────────────────
//
// Kept to one test to stay well within AniList's rate limit.

#[cfg(feature = "live-tests")]
#[tokio::test]
async fn live_details_smoke() {
    let c = AniListClient::new(AniListConfig::new()).unwrap();
    let delay = tokio::time::Duration::from_millis(750);

    // movie_details: AniList ID 21519 = "Your Name."
    let movie = c.movie_details(21519).await.unwrap();
    assert_eq!(movie.movie.provider_id, "anilist:21519");
    assert!(movie.external_ids.mal.is_some());
    assert!(!movie.movie.title.is_empty());
    assert!(movie.movie.vote_average.is_some());

    tokio::time::sleep(delay).await;

    // tv_show_details: AniList ID 16498 = Attack on Titan
    let tv = c.tv_show_details(16498).await.unwrap();
    assert_eq!(tv.show.provider_id, "anilist:16498");
    assert!(tv.external_ids.mal.is_some());
    assert!(!tv.show.name.is_empty());

    tokio::time::sleep(delay).await;

    // A series' id names no movie: it is reported as the wrong kind.
    let err = c.movie_details(16498).await.unwrap_err();
    assert!(
        matches!(
            err,
            AniListError::WrongKind {
                actual: MatchKind::TvShow
            }
        ),
        "{err:?}"
    );

    tokio::time::sleep(delay).await;

    // person_details: AniList staff ID 95061 = Yuki Kaji
    let person = c.person_details(95061).await.unwrap();
    assert_eq!(person.person.provider_id, "anilist:staff:95061");
    assert!(!person.person.name.is_empty());
}
