//! Provider extension traits.
//!
//! Per ADR 0001 these are the extension seam: object-safe and `Send` (via
//! `#[async_trait]`), returning the unified [`ProviderError`](crate::ProviderError),
//! taking [`MediaId`](crate::MediaId) parameters, and yielding the
//! provider-agnostic [`Page`](crate::Page). Concrete providers
//! (`TmdbClient`, `AniListClient`, and out-of-crate providers) implement them,
//! so `Arc<dyn SearchProvider>` and friends are constructible.
//!
//! # Contract for every capability method
//!
//! The built-in providers keep to these rules, and an out-of-crate provider
//! should too, so callers can treat every provider alike:
//!
//! - **Ids** — a `MediaId` minted by another provider, or one whose native
//!   part this provider cannot parse or represent, fails with
//!   [`InvalidInput`](crate::ProviderError::InvalidInput) before anything is
//!   sent. A well-formed id naming no record fails with
//!   [`NotFound`](crate::ProviderError::NotFound). Where movies and series
//!   share one id space (AniList), an id naming a record of the other kind
//!   fails with [`WrongKind`](crate::ProviderError::WrongKind) instead.
//! - **Pages** — `page: None` asks for the first page. How an out-of-range
//!   page number is handled is the provider's own (TMDB clamps it to
//!   `1..=500`; AniList sends it unchanged).
//! - **Errors** — every other failure is the provider's own error mapped into
//!   `ProviderError`: authentication to `Auth`, rate limiting to
//!   `RateLimited`, transport failures to `Transport`, and undecodable bodies
//!   to `Deserialization`.
//!
//! The built-in clients also have inherent methods with the same names that
//! take native ids and return their own error type. Method-call syntax picks
//! the inherent method, so call the trait form fully qualified, e.g.
//! `DetailProvider::movie_details(&client, &id)`; the "Inherent methods and
//! the capability traits" section of `TmdbClient` and `AniListClient` has the
//! details.

use async_trait::async_trait;

use super::{
    external_ids::{ExternalId, ExternalIds, ExternalMatch, ExternalSource},
    media_id::MediaId,
    models::{
        UnifiedCredits, UnifiedEpisode, UnifiedMovie, UnifiedMovieDetails, UnifiedPerson,
        UnifiedPersonDetails, UnifiedSearchResult, UnifiedSeasonDetails, UnifiedTvShow,
        UnifiedTvShowDetails, UnifiedWatchProviders,
    },
};
use crate::core::{error::ProviderError, pagination::Page};

/// A capability a provider may support. Used by the facade to distinguish
/// "no provider configured" from "no configured provider supports this".
///
/// Serializes as a `snake_case` string (e.g. `"watch_availability"`).
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Capability {
    /// Search for movies, TV shows, and people.
    Search,
    /// Fetch details for a single item.
    Details,
    /// Discover trending / popular / top-rated content.
    Discovery,
    /// Fetch recommendations and similar content.
    Recommendations,
    /// Fetch season and episode details.
    Seasons,
    /// Fetch streaming availability.
    WatchAvailability,
    /// Map titles to and from third-party ids (IMDb, TVDB, MyAnimeList, …).
    ExternalIds,
    /// Fetch the cast and crew of a title.
    Credits,
}

/// The base trait every provider implements: its identity and capabilities.
///
/// A supertrait of the capability traits, so `dyn SearchProvider` (etc.) can be
/// interrogated for its provider id and supported capabilities.
pub trait Provider: Send + Sync {
    /// The provider's short identifier (e.g. `"tmdb"`, `"anilist"`). Must match
    /// the [`MediaId::provider`](crate::unified::MediaId::provider) tag the
    /// provider mints, so the facade can route id-origin lookups.
    fn id(&self) -> &str;

    /// The capabilities this provider supports.
    fn capabilities(&self) -> &[Capability];

    /// Whether this provider supports `capability`.
    fn supports(&self, capability: Capability) -> bool {
        self.capabilities().contains(&capability)
    }
}

/// Provider that can search for movies, TV shows, and people.
#[async_trait]
pub trait SearchProvider: Provider {
    /// Search for movies by title.
    async fn search_movies(
        &self,
        query: &str,
        page: Option<u32>,
    ) -> Result<Page<UnifiedMovie>, ProviderError>;

    /// Search for TV shows by name.
    async fn search_tv_shows(
        &self,
        query: &str,
        page: Option<u32>,
    ) -> Result<Page<UnifiedTvShow>, ProviderError>;

    /// Search for people by name.
    async fn search_people(
        &self,
        query: &str,
        page: Option<u32>,
    ) -> Result<Page<UnifiedPerson>, ProviderError>;

    /// Multi-search across movies, TV shows, and people.
    async fn search_multi(
        &self,
        query: &str,
        page: Option<u32>,
    ) -> Result<Page<UnifiedSearchResult>, ProviderError>;
}

/// Provider that can fetch detailed information about individual items.
#[async_trait]
pub trait DetailProvider: Provider {
    /// Get detailed information about a movie by [`MediaId`].
    async fn movie_details(&self, id: &MediaId) -> Result<UnifiedMovieDetails, ProviderError>;

    /// Get detailed information about a TV show by [`MediaId`].
    async fn tv_show_details(&self, id: &MediaId) -> Result<UnifiedTvShowDetails, ProviderError>;

    /// Get detailed information about a person by [`MediaId`].
    async fn person_details(&self, id: &MediaId) -> Result<UnifiedPersonDetails, ProviderError>;
}

/// Provider that can discover trending and popular content.
#[async_trait]
pub trait DiscoveryProvider: Provider {
    /// Get trending movies.
    ///
    /// `time_window` (day/week) is a TMDB concept; providers without the notion
    /// (e.g. AniList) document that they ignore it.
    async fn trending_movies(
        &self,
        time_window: crate::core::config::TimeWindow,
        page: Option<u32>,
    ) -> Result<Page<UnifiedMovie>, ProviderError>;

    /// Get trending TV shows.
    async fn trending_tv_shows(
        &self,
        time_window: crate::core::config::TimeWindow,
        page: Option<u32>,
    ) -> Result<Page<UnifiedTvShow>, ProviderError>;

    /// Get popular movies.
    async fn popular_movies(&self, page: Option<u32>) -> Result<Page<UnifiedMovie>, ProviderError>;

    /// Get top-rated movies.
    async fn top_rated_movies(
        &self,
        page: Option<u32>,
    ) -> Result<Page<UnifiedMovie>, ProviderError>;

    /// Get popular TV shows.
    async fn popular_tv_shows(
        &self,
        page: Option<u32>,
    ) -> Result<Page<UnifiedTvShow>, ProviderError>;

    /// Get top-rated TV shows.
    async fn top_rated_tv_shows(
        &self,
        page: Option<u32>,
    ) -> Result<Page<UnifiedTvShow>, ProviderError>;
}

/// Provider that can fetch recommendations and similar content.
#[async_trait]
pub trait RecommendationProvider: Provider {
    /// Get movie recommendations based on a movie.
    async fn movie_recommendations(
        &self,
        id: &MediaId,
        page: Option<u32>,
    ) -> Result<Page<UnifiedMovie>, ProviderError>;

    /// Get TV show recommendations based on a TV show.
    async fn tv_recommendations(
        &self,
        id: &MediaId,
        page: Option<u32>,
    ) -> Result<Page<UnifiedTvShow>, ProviderError>;

    /// Get movies similar to a given movie.
    async fn similar_movies(
        &self,
        id: &MediaId,
        page: Option<u32>,
    ) -> Result<Page<UnifiedMovie>, ProviderError>;

    /// Get TV shows similar to a given TV show.
    async fn similar_tv_shows(
        &self,
        id: &MediaId,
        page: Option<u32>,
    ) -> Result<Page<UnifiedTvShow>, ProviderError>;
}

/// Provider that can fetch season and episode details.
#[async_trait]
pub trait SeasonProvider: Provider {
    /// Get details for a specific season of a TV show.
    async fn season_details(
        &self,
        show_id: &MediaId,
        season_number: u32,
    ) -> Result<UnifiedSeasonDetails, ProviderError>;

    /// Get details for a specific episode of a TV show.
    async fn episode_details(
        &self,
        show_id: &MediaId,
        season_number: u32,
        episode_number: u32,
    ) -> Result<UnifiedEpisode, ProviderError>;
}

/// Provider that can fetch streaming availability.
#[async_trait]
pub trait WatchAvailabilityProvider: Provider {
    /// Get streaming providers for a movie.
    async fn movie_watch_providers(
        &self,
        id: &MediaId,
    ) -> Result<UnifiedWatchProviders, ProviderError>;

    /// Get streaming providers for a TV show.
    async fn tv_watch_providers(
        &self,
        id: &MediaId,
    ) -> Result<UnifiedWatchProviders, ProviderError>;
}

/// Provider that maps titles to and from third-party database ids (IMDb,
/// TheTVDB, MyAnimeList, Wikidata).
///
/// Like [`DetailProvider`], the per-title lookups are split into movie and TV
/// variants because a bare [`MediaId`] does not say which kind it names (TMDB
/// movie and TV ids overlap).
#[async_trait]
pub trait ExternalIdProvider: Provider {
    /// The sources [`find_by_external_id`](Self::find_by_external_id) accepts.
    ///
    /// The facade only sends a lookup to providers listing its source.
    fn external_sources(&self) -> &[ExternalSource];

    /// Get the external ids of a movie by [`MediaId`].
    async fn movie_external_ids(&self, id: &MediaId) -> Result<ExternalIds, ProviderError>;

    /// Get the external ids of a TV show by [`MediaId`].
    async fn tv_external_ids(&self, id: &MediaId) -> Result<ExternalIds, ProviderError>;

    /// Find this provider's titles matching a third-party id.
    ///
    /// Returns an empty `Vec` when nothing matches, and
    /// [`ProviderError::Unsupported`] when `id.source` is not one of
    /// [`external_sources`](Self::external_sources).
    async fn find_by_external_id(
        &self,
        id: &ExternalId,
    ) -> Result<Vec<ExternalMatch>, ProviderError>;
}

/// Provider that can fetch the cast and crew of a title.
///
/// Like [`DetailProvider`], the lookup is split into movie and TV variants
/// because a bare [`MediaId`] does not say which kind it names (TMDB movie and
/// TV ids overlap).
#[async_trait]
pub trait CreditsProvider: Provider {
    /// Get the cast and crew of a movie by [`MediaId`].
    async fn movie_credits(&self, id: &MediaId) -> Result<UnifiedCredits, ProviderError>;

    /// Get the cast and crew of a TV show by [`MediaId`].
    async fn tv_show_credits(&self, id: &MediaId) -> Result<UnifiedCredits, ProviderError>;
}

/// A provider that supports search, detail, and discovery operations.
pub trait MediaProvider: SearchProvider + DetailProvider + DiscoveryProvider {}

/// Blanket implementation: anything that implements all three traits is a `MediaProvider`.
impl<T> MediaProvider for T where T: SearchProvider + DetailProvider + DiscoveryProvider {}
