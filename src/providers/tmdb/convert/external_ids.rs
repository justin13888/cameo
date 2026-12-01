//! TMDB external-id bodies → [`ExternalIds`]: the `/external_ids` responses
//! and the `external_ids` blocks details responses embed.

use serde_json::Value;

use crate::{
    generated::tmdb::{Nullable, types},
    unified::{conversions::native_id, external_ids::ExternalIds},
};

/// A movie's ids, from the fields the `/external_ids` response and the details
/// `external_ids` block share.
///
/// The spec leaves the movie `wikidata_id` untyped; it is a string or null.
pub(crate) fn movie_ids(
    tmdb: Option<u64>,
    imdb: Nullable<String>,
    wikidata: Option<Value>,
) -> ExternalIds {
    let mut ids = ExternalIds::new();
    ids.tmdb = tmdb;
    ids.imdb = non_empty(imdb.into_option());
    ids.wikidata = non_empty(wikidata.and_then(|v| v.as_str().map(str::to_owned)));
    ids
}

/// A TV series' ids, from the fields the `/external_ids` response and the
/// details `external_ids` block share.
pub(crate) fn tv_series_ids(
    tmdb: Option<u64>,
    imdb: Nullable<String>,
    tvdb: Nullable<i64>,
    wikidata: Nullable<String>,
) -> ExternalIds {
    let mut ids = ExternalIds::new();
    ids.tmdb = tmdb;
    ids.imdb = non_empty(imdb.into_option());
    ids.tvdb = tvdb.into_option().and_then(native_id);
    ids.wikidata = non_empty(wikidata.into_option());
    ids
}

/// The ids a movie details response carries. The block is present only when
/// the `external_ids` append was requested; the IMDb id falls back to the
/// details' own `imdb_id`.
pub(super) fn movie_details_ids(
    id: Nullable<i64>,
    imdb_id: Nullable<String>,
    block: Nullable<types::MovieDetailsResponseExternalIds>,
) -> ExternalIds {
    let block = block.into_option().unwrap_or_default();
    let mut ids = movie_ids(
        id.into_option().and_then(native_id),
        block.imdb_id,
        block.wikidata_id,
    );
    ids.imdb = ids.imdb.or_else(|| non_empty(imdb_id.into_option()));
    ids
}

/// The ids a TV series details response carries. The block is present only
/// when the `external_ids` append was requested.
pub(super) fn tv_series_details_ids(
    id: Nullable<i64>,
    block: Nullable<types::TvSeriesDetailsResponseExternalIds>,
) -> ExternalIds {
    let block = block.into_option().unwrap_or_default();
    tv_series_ids(
        id.into_option().and_then(native_id),
        block.imdb_id,
        block.tvdb_id,
        block.wikidata_id,
    )
}

/// Treat an empty string (TMDB's placeholder for an unknown external id) as absent.
fn non_empty(value: Option<String>) -> Option<String> {
    value.filter(|s| !s.is_empty())
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    fn movie(body: Value) -> ExternalIds {
        let body: types::MovieDetailsResponse =
            serde_json::from_value(body).expect("movie deserializes");
        movie_details_ids(body.id, body.imdb_id, body.external_ids)
    }

    fn tv(body: Value) -> ExternalIds {
        let body: types::TvSeriesDetailsResponse =
            serde_json::from_value(body).expect("series deserializes");
        tv_series_details_ids(body.id, body.external_ids)
    }

    #[test]
    fn movie_block_fills_every_id() {
        assert_eq!(
            movie(json!({
                "id": 550,
                "imdb_id": "tt0000001",
                "external_ids": { "imdb_id": "tt0137523", "wikidata_id": "Q190050" }
            })),
            ExternalIds::new()
                .with_tmdb(550)
                .with_imdb("tt0137523")
                .with_wikidata("Q190050")
        );
    }

    #[test]
    fn movie_imdb_id_falls_back_to_the_details_field() {
        for block in [
            Value::Null,
            json!({}),
            json!({ "imdb_id": null, "wikidata_id": null }),
            json!({ "imdb_id": "", "wikidata_id": "" }),
            json!({ "wikidata_id": 7 }),
        ] {
            assert_eq!(
                movie(json!({ "id": 550, "imdb_id": "tt0137523", "external_ids": block })),
                ExternalIds::new().with_tmdb(550).with_imdb("tt0137523"),
            );
        }
        assert_eq!(
            movie(json!({ "id": 550, "imdb_id": "" })),
            ExternalIds::new().with_tmdb(550)
        );
    }

    #[test]
    fn series_block_fills_every_id() {
        assert_eq!(
            tv(json!({
                "id": 1396,
                "external_ids": {
                    "imdb_id": "tt0903747", "tvdb_id": 81189, "wikidata_id": "Q1079"
                }
            })),
            ExternalIds::new()
                .with_tmdb(1396)
                .with_imdb("tt0903747")
                .with_tvdb(81189)
                .with_wikidata("Q1079")
        );
    }

    #[test]
    fn unknown_series_ids_are_none() {
        for block in [
            Value::Null,
            json!({ "imdb_id": "", "tvdb_id": 0, "wikidata_id": "" }),
            json!({ "imdb_id": null, "tvdb_id": -1, "wikidata_id": null }),
        ] {
            assert_eq!(
                tv(json!({ "id": 1396, "external_ids": block })),
                ExternalIds::new().with_tmdb(1396)
            );
        }
    }

    #[test]
    fn an_invalid_tmdb_id_is_none() {
        assert_eq!(movie(json!({ "id": 0 })), ExternalIds::new());
        assert_eq!(tv(json!({ "id": -1 })), ExternalIds::new());
    }
}
