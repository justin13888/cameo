use serde::{Deserialize, Serialize};

use super::{date::PartialDate, external_ids::ExternalIds, genre::Genre, media_id::MediaId};

/// The release status of a movie.
mod movie;
/// People, their gender, and the cast and crew credited on a title.
mod person;
/// The release status and format of a TV series.
mod series;

pub use movie::MovieStatus;
pub use person::{
    Gender, UnifiedCastCredit, UnifiedCredits, UnifiedCrewCredit, UnifiedPerson,
    UnifiedPersonDetails,
};
pub use series::{SeriesStatus, SeriesType, UnifiedEpisodeAiring};

/// A collection (franchise) a movie belongs to.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Collection {
    /// Provider collection id, if known.
    pub id: Option<u64>,
    /// Collection name.
    pub name: String,
    /// Full poster image URL.
    pub poster_url: Option<String>,
    /// Full backdrop image URL.
    pub backdrop_url: Option<String>,
}

/// A production company / studio.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Company {
    /// Provider company id, if known.
    pub id: Option<u64>,
    /// Company name.
    pub name: String,
    /// Full logo image URL.
    pub logo_url: Option<String>,
    /// ISO 3166-1 country of origin.
    pub origin_country: Option<String>,
}

/// A TV network that airs a show.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Network {
    /// Provider network id, if known.
    pub id: Option<u64>,
    /// Network name.
    pub name: String,
    /// Full logo image URL.
    pub logo_url: Option<String>,
    /// ISO 3166-1 country of origin.
    pub origin_country: Option<String>,
}

/// A credited creator of a TV show.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Creator {
    /// Provider person id, if known.
    pub id: Option<u64>,
    /// Creator name.
    pub name: String,
    /// Full profile image URL.
    pub profile_url: Option<String>,
}

/// The kind of an [`AlternativeTitle`] — which variant of a work's title it is.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TitleKind {
    /// An official English-language title.
    English,
    /// A romanization (Latin-script transliteration) of the native title,
    /// e.g. AniList's romaji title.
    Romanized,
    /// The title in its original script (e.g. Japanese kanji/kana).
    Native,
    /// A synonym, abbreviation, or other alias reported by the provider.
    Synonym,
    /// Any other title variant that fits none of the kinds above.
    Other,
}

/// One variant of a movie or show title (English, romanized, native, synonym, ...).
///
/// The headline `title`/`name` and `original_title`/`original_name` fields on
/// [`UnifiedMovie`] / [`UnifiedTvShow`] keep their single-value semantics;
/// `alternative_titles` lists *every* variant the provider reports so none is
/// discarded (e.g. AniList's romaji title when an English title also exists).
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct AlternativeTitle {
    /// The title text.
    pub title: String,
    /// Which variant of the title this is.
    pub kind: TitleKind,
    /// Language of the title (ISO 639-1, e.g. `"en"`), when known.
    pub language: Option<String>,
}

/// A title's certification (content rating) in one country, such as `PG-13`
/// in the US or `TV-MA` for a US TV series.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Certification {
    /// ISO 3166-1 alpha-2 code of the country the rating applies in, e.g.
    /// `"US"`.
    pub country: String,
    /// The rating that country's rating board assigned, e.g. `"R"`.
    pub rating: String,
}

/// A movie in the unified model.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UnifiedMovie {
    /// Provider-qualified media id (e.g. `tmdb:550`).
    pub provider_id: MediaId,
    /// Movie title.
    pub title: String,
    /// Original title in the original language.
    pub original_title: Option<String>,
    /// Every title variant the provider reports (English, romanized, native,
    /// synonyms); order is provider-defined. Empty when the provider exposes none
    /// beyond `title`/`original_title` (e.g. TMDB).
    pub alternative_titles: Vec<AlternativeTitle>,
    /// Plot overview / synopsis.
    pub overview: Option<String>,
    /// Release date (may be partial, e.g. year-only from some providers).
    pub release_date: Option<PartialDate>,
    /// Full poster image URL (resolved from provider).
    pub poster_url: Option<String>,
    /// Full backdrop image URL (resolved from provider).
    pub backdrop_url: Option<String>,
    /// Genres.
    pub genres: Vec<Genre>,
    /// Popularity score.
    pub popularity: Option<f64>,
    /// Average vote score.
    pub vote_average: Option<f64>,
    /// Total vote count, if the provider reports one.
    pub vote_count: Option<u64>,
    /// Original language (ISO 639-1), or `None` when unknown.
    pub original_language: Option<String>,
    /// Whether this is adult content, if the provider reports it.
    pub adult: Option<bool>,
    /// Runtime in minutes, if the provider reports it in summary results.
    ///
    /// Same semantics as [`UnifiedMovieDetails::runtime`]; detail conversions
    /// fill both with the same value. TMDB list endpoints do not return a
    /// runtime, so TMDB summaries leave this `None`.
    pub runtime: Option<u32>,
    /// Release status (e.g. TMDB `"Released"` and AniList `"FINISHED"` both
    /// map to [`MovieStatus::Released`]), if present in summary results.
    ///
    /// Same semantics as [`UnifiedMovieDetails::status`]; detail conversions
    /// fill both with the same value. TMDB list endpoints do not return a
    /// status, so TMDB summaries leave this `None`.
    pub status: Option<MovieStatus>,
}

/// Detailed movie information in the unified model.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UnifiedMovieDetails {
    /// Base movie info.
    pub movie: UnifiedMovie,
    /// Tagline.
    pub tagline: Option<String>,
    /// Runtime in minutes.
    pub runtime: Option<u32>,
    /// Production budget in USD.
    pub budget: Option<u64>,
    /// Box office revenue in USD.
    pub revenue: Option<u64>,
    /// Release status; an unrecognized provider value is kept in
    /// [`MovieStatus::Other`].
    pub status: Option<MovieStatus>,
    /// Homepage URL.
    pub homepage: Option<String>,
    /// IMDB ID (e.g. `"tt0137523"`).
    pub imdb_id: Option<String>,
    /// Production companies.
    pub production_companies: Vec<Company>,
    /// Production countries.
    pub production_countries: Vec<String>,
    /// Spoken languages.
    pub spoken_languages: Vec<String>,
    /// Whether the movie has a video entry, if the provider reports it.
    ///
    /// `None` means unknown: the provider did not report the flag (the key was
    /// absent or `null`) or has no such concept.
    pub video: Option<bool>,
    /// The collection (franchise) this movie belongs to, if any.
    pub belongs_to_collection: Option<Collection>,
    /// Certifications (content ratings), at most one per country.
    ///
    /// Empty unless the provider returned them with the details. TMDB returns
    /// them only when the `release_dates` append is requested (see
    /// `TmdbClient::movie_details_with_append`).
    pub certifications: Vec<Certification>,
    /// Every external id the details response carries. `movie_external_ids`
    /// fetches the ids alone.
    #[serde(default)]
    pub external_ids: ExternalIds,
}

/// A TV show in the unified model.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UnifiedTvShow {
    /// Provider-qualified media id (e.g. `tmdb:1396`).
    pub provider_id: MediaId,
    /// Show name.
    pub name: String,
    /// Original name in the original language.
    pub original_name: Option<String>,
    /// Every title variant the provider reports (English, romanized, native,
    /// synonyms); order is provider-defined. Empty when the provider exposes none
    /// beyond `name`/`original_name` (e.g. TMDB).
    pub alternative_titles: Vec<AlternativeTitle>,
    /// Plot overview / synopsis.
    pub overview: Option<String>,
    /// First air date (may be partial, e.g. year-only from some providers).
    pub first_air_date: Option<PartialDate>,
    /// Full poster image URL.
    pub poster_url: Option<String>,
    /// Full backdrop image URL.
    pub backdrop_url: Option<String>,
    /// Genres.
    pub genres: Vec<Genre>,
    /// Popularity score.
    pub popularity: Option<f64>,
    /// Average vote score.
    pub vote_average: Option<f64>,
    /// Total vote count, if the provider reports one.
    pub vote_count: Option<u64>,
    /// Original language (ISO 639-1), or `None` when unknown.
    pub original_language: Option<String>,
    /// Origin countries.
    pub origin_country: Vec<String>,
    /// Whether this is adult content, if the provider reports it.
    pub adult: Option<bool>,
    /// Number of episodes, if the provider reports it in summary results.
    ///
    /// Same semantics as [`UnifiedTvShowDetails::number_of_episodes`]; detail
    /// conversions fill both with the same value. TMDB list endpoints do not
    /// return an episode count, so TMDB summaries leave this `None`.
    pub number_of_episodes: Option<u32>,
    /// Typical run time of one episode in minutes, if the provider reports it.
    ///
    /// A single value, unlike [`UnifiedTvShowDetails::episode_run_time`] which
    /// lists every run time the provider reports; detail conversions fill this
    /// with the **first** entry of that list. TMDB list endpoints do not return
    /// run times, so TMDB summaries leave this `None`.
    pub episode_run_time: Option<u32>,
    /// Release status (e.g. TMDB `"Ended"` and AniList `"FINISHED"` both map
    /// to [`SeriesStatus::Ended`]), if present in summary results.
    ///
    /// Same semantics as [`UnifiedTvShowDetails::status`]; detail conversions
    /// fill both with the same value. TMDB list endpoints do not return a
    /// status, so TMDB summaries leave this `None`.
    pub status: Option<SeriesStatus>,
}

/// Detailed TV show information in the unified model.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UnifiedTvShowDetails {
    /// Base TV show info.
    pub show: UnifiedTvShow,
    /// Tagline.
    pub tagline: Option<String>,
    /// Number of seasons, if the provider reports one.
    pub number_of_seasons: Option<u32>,
    /// Number of episodes, if the provider reports one.
    pub number_of_episodes: Option<u32>,
    /// Whether the show is still in production, if known.
    ///
    /// `None` means unknown: the provider did not report the flag (the key was
    /// absent or `null`) or reported no status to derive it from.
    pub in_production: Option<bool>,
    /// Release status; an unrecognized provider value is kept in
    /// [`SeriesStatus::Other`].
    pub status: Option<SeriesStatus>,
    /// Homepage URL.
    pub homepage: Option<String>,
    /// Networks that air the show.
    pub networks: Vec<Network>,
    /// Production companies.
    pub production_companies: Vec<Company>,
    /// Last air date (may be partial, e.g. year-only from some providers).
    pub last_air_date: Option<PartialDate>,
    /// Show classification (e.g. [`SeriesType::Scripted`]); an unrecognized
    /// provider value is kept in [`SeriesType::Other`]. AniList has no such
    /// classification and leaves this `None`.
    pub type_: Option<SeriesType>,
    /// Provider media format (e.g. AniList's "TV", "OVA", "MOVIE").
    pub media_format: Option<String>,
    /// Creators of the show.
    pub created_by: Vec<Creator>,
    /// Episode run times in minutes.
    pub episode_run_time: Vec<u32>,
    /// Spoken languages (English names).
    pub spoken_languages: Vec<String>,
    /// Production countries (ISO 3166-1 names).
    pub production_countries: Vec<String>,
    /// The show's seasons.
    pub seasons: Vec<UnifiedSeason>,
    /// Certifications (content ratings), at most one per country.
    ///
    /// Empty unless the provider returned them with the details. TMDB returns
    /// them only when the `content_ratings` append is requested (see
    /// `TmdbClient::tv_show_details_with_append`).
    pub certifications: Vec<Certification>,
    /// The next episode to air, if scheduled (TMDB and AniList only).
    pub next_episode_to_air: Option<UnifiedEpisodeAiring>,
    /// The last episode that aired (TMDB only).
    pub last_episode_to_air: Option<UnifiedEpisodeAiring>,
    /// Every external id the details response carries. `tv_external_ids`
    /// fetches the ids alone.
    #[serde(default)]
    pub external_ids: ExternalIds,
}

/// Summary information about a single season of a TV show.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UnifiedSeason {
    /// Season number.
    pub season_number: u32,
    /// Season name.
    pub name: Option<String>,
    /// Overview / synopsis.
    pub overview: Option<String>,
    /// Air date (may be partial, e.g. year-only from some providers).
    pub air_date: Option<PartialDate>,
    /// Number of episodes in the season, if known.
    pub episode_count: Option<u32>,
    /// Full poster image URL.
    pub poster_url: Option<String>,
}

/// A search result that can be a movie, TV show, or person.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum UnifiedSearchResult {
    /// Movie result.
    Movie(UnifiedMovie),
    /// TV show result.
    TvShow(UnifiedTvShow),
    /// Person result.
    Person(UnifiedPerson),
}

/// Detailed season information for a TV show.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UnifiedSeasonDetails {
    /// Provider-qualified show id (e.g. `tmdb:1396`).
    pub show_id: MediaId,
    /// Season number.
    pub season_number: u32,
    /// Season name.
    pub name: Option<String>,
    /// Overview / synopsis.
    pub overview: Option<String>,
    /// Air date (may be partial, e.g. year-only from some providers).
    pub air_date: Option<PartialDate>,
    /// Full poster image URL.
    pub poster_url: Option<String>,
    /// Episodes in this season.
    pub episodes: Vec<UnifiedEpisode>,
}

/// A single episode in a TV show season.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UnifiedEpisode {
    /// Episode number within the season.
    pub episode_number: u32,
    /// Episode name.
    pub name: Option<String>,
    /// Episode overview.
    pub overview: Option<String>,
    /// Air date (may be partial, e.g. year-only from some providers).
    pub air_date: Option<PartialDate>,
    /// Runtime in minutes.
    pub runtime: Option<u32>,
    /// Full still image URL.
    pub still_url: Option<String>,
    /// Average vote score.
    pub vote_average: Option<f64>,
}

/// Streaming availability for a movie or TV show.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UnifiedWatchProviders {
    /// Provider-qualified media id (e.g. `tmdb:550`).
    pub provider_id: MediaId,
    /// Per-country watch provider entries, keyed by ISO 3166-1 alpha-2 country code.
    pub results: std::collections::HashMap<String, UnifiedWatchProviderEntry>,
}

/// Streaming services available in a specific country.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct UnifiedWatchProviderEntry {
    /// Services offering flat-rate / subscription streaming.
    pub flatrate: Vec<UnifiedStreamingService>,
    /// Services offering rental.
    pub rent: Vec<UnifiedStreamingService>,
    /// Services offering purchase.
    pub buy: Vec<UnifiedStreamingService>,
}

/// A single streaming service.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UnifiedStreamingService {
    /// Service name (e.g. "Netflix").
    pub name: String,
    /// Full logo image URL.
    pub logo_url: Option<String>,
}
