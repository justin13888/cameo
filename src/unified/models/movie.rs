use serde::{Deserialize, Serialize};

/// The release status of a movie, unified across providers.
///
/// A status no variant covers is kept verbatim in [`MovieStatus::Other`].
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MovieStatus {
    /// Rumored, not confirmed (TMDB `"Rumored"`).
    Rumored,
    /// Announced but not yet in production or released (TMDB `"Planned"`,
    /// AniList `"NOT_YET_RELEASED"`, TheTVDB `"Announced"` and
    /// `"Pre-Production"`).
    Planned,
    /// In production, or still being released in parts (TMDB
    /// `"In Production"`, AniList `"RELEASING"`, TheTVDB
    /// `"Filming / Post-Production"`).
    InProduction,
    /// In post-production (TMDB `"Post Production"`).
    PostProduction,
    /// Released (TMDB `"Released"`, AniList `"FINISHED"`, TheTVDB `"Released"`).
    Released,
    /// Cancelled (TMDB `"Canceled"`, AniList `"CANCELLED"`).
    Cancelled,
    /// A status not covered by the known variants, as the provider reported it
    /// (e.g. AniList `"HIATUS"`, TheTVDB `"Completed"`).
    Other(String),
}

impl MovieStatus {
    /// Map a TMDB movie `status` string (case-insensitive).
    #[cfg(feature = "tmdb")]
    pub(crate) fn from_tmdb(value: &str) -> Self {
        match value.to_ascii_lowercase().as_str() {
            "rumored" => MovieStatus::Rumored,
            "planned" => MovieStatus::Planned,
            "in production" => MovieStatus::InProduction,
            "post production" => MovieStatus::PostProduction,
            "released" => MovieStatus::Released,
            "canceled" | "cancelled" => MovieStatus::Cancelled,
            _ => MovieStatus::Other(value.to_string()),
        }
    }

    /// Map an AniList `MediaStatus` value (case-insensitive).
    #[cfg(feature = "anilist")]
    pub(crate) fn from_anilist(value: &str) -> Self {
        match value.to_ascii_uppercase().as_str() {
            "NOT_YET_RELEASED" => MovieStatus::Planned,
            "RELEASING" => MovieStatus::InProduction,
            "FINISHED" => MovieStatus::Released,
            "CANCELLED" => MovieStatus::Cancelled,
            _ => MovieStatus::Other(value.to_string()),
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::MovieStatus;

    #[cfg(feature = "tmdb")]
    #[test]
    fn movie_status_from_tmdb_maps_every_known_value() {
        for (raw, expected) in [
            ("Rumored", MovieStatus::Rumored),
            ("Planned", MovieStatus::Planned),
            ("In Production", MovieStatus::InProduction),
            ("Post Production", MovieStatus::PostProduction),
            ("Released", MovieStatus::Released),
            ("Canceled", MovieStatus::Cancelled),
            ("Cancelled", MovieStatus::Cancelled),
            ("released", MovieStatus::Released),
        ] {
            assert_eq!(MovieStatus::from_tmdb(raw), expected, "{raw}");
        }
        assert_eq!(
            MovieStatus::from_tmdb("Ended"),
            MovieStatus::Other("Ended".to_string())
        );
    }

    #[cfg(feature = "anilist")]
    #[test]
    fn movie_status_from_anilist_maps_every_known_value() {
        for (raw, expected) in [
            ("NOT_YET_RELEASED", MovieStatus::Planned),
            ("RELEASING", MovieStatus::InProduction),
            ("FINISHED", MovieStatus::Released),
            ("CANCELLED", MovieStatus::Cancelled),
            ("finished", MovieStatus::Released),
        ] {
            assert_eq!(MovieStatus::from_anilist(raw), expected, "{raw}");
        }
        assert_eq!(
            MovieStatus::from_anilist("HIATUS"),
            MovieStatus::Other("HIATUS".to_string())
        );
    }

    // The SQLite cache persists this form: changing it needs a
    // `CACHE_SCHEMA_VERSION` bump.
    #[test]
    fn movie_status_serialized_form_is_pinned() {
        for (status, expected) in [
            (MovieStatus::Rumored, json!("Rumored")),
            (MovieStatus::Planned, json!("Planned")),
            (MovieStatus::InProduction, json!("InProduction")),
            (MovieStatus::PostProduction, json!("PostProduction")),
            (MovieStatus::Released, json!("Released")),
            (MovieStatus::Cancelled, json!("Cancelled")),
            (
                MovieStatus::Other("Lost".to_string()),
                json!({ "Other": "Lost" }),
            ),
        ] {
            let actual = serde_json::to_value(&status).expect("serializes");
            assert_eq!(actual, expected);
            let back: MovieStatus = serde_json::from_value(expected).expect("deserializes");
            assert_eq!(back, status);
        }
    }
}
