//! Serde-deserializable types mirroring the AniList GraphQL schema.

use serde::Deserialize;

use super::error::AniListGqlError;

/// Deserialize a GraphQL `[String]` list, dropping `null` entries.
///
/// AniList's schema allows null items in string lists such as `synonyms`; one
/// null must not fail the whole response.
fn strings_skipping_nulls<'de, D>(deserializer: D) -> Result<Option<Vec<String>>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let items: Option<Vec<Option<String>>> = Option::deserialize(deserializer)?;
    Ok(items.map(|v| v.into_iter().flatten().collect()))
}

// ── GraphQL envelope ──────────────────────────────────────────────────────────

/// Top-level GraphQL response wrapper.
#[derive(Debug, Deserialize)]
pub(crate) struct GraphQlResponse<T> {
    pub data: Option<T>,
    pub errors: Option<Vec<AniListGqlError>>,
}

// ── Pagination ────────────────────────────────────────────────────────────────

/// AniList pagination info returned by `Page.pageInfo`.
#[derive(Debug, Deserialize)]
pub struct PageInfo {
    /// Total items across all pages.
    pub total: Option<i32>,
    /// Current page number (1-indexed).
    #[serde(rename = "currentPage")]
    pub current_page: Option<i32>,
    /// Last available page number.
    #[serde(rename = "lastPage")]
    pub last_page: Option<i32>,
    /// Whether there is a next page.
    ///
    /// `#[serde(default)]` so a response that omits the field deserializes
    /// (defaulting to `false`) rather than failing the whole page.
    #[serde(rename = "hasNextPage", default)]
    pub has_next_page: bool,
}

// ── Media types ───────────────────────────────────────────────────────────────

/// Localized title for an AniList media entry.
#[derive(Debug, Deserialize)]
pub struct AniListTitle {
    /// Title romanized (transliterated from Japanese).
    pub romaji: Option<String>,
    /// Official English title.
    pub english: Option<String>,
    /// Title in the original script (e.g. Japanese kanji).
    pub native: Option<String>,
}

/// AniList fuzzy date (partial; fields may be absent).
#[derive(Debug, Deserialize)]
pub struct AniListDate {
    pub year: Option<i32>,
    pub month: Option<i32>,
    pub day: Option<i32>,
}

/// Cover image URLs for a media entry.
#[derive(Debug, Deserialize)]
pub struct AniListCoverImage {
    /// Large cover image URL.
    pub large: Option<String>,
    /// Extra-large cover image URL (highest quality).
    #[serde(rename = "extraLarge")]
    pub extra_large: Option<String>,
}

/// An AniList studio.
#[derive(Debug, Deserialize)]
pub struct AniListStudio {
    pub name: Option<String>,
}

/// A list of studios with their nodes.
#[derive(Debug, Deserialize)]
pub struct AniListStudios {
    pub nodes: Vec<AniListStudio>,
}

/// An airing-schedule entry: an episode number and when it airs.
#[derive(Debug, Deserialize)]
pub struct AniListAiringSchedule {
    pub episode: Option<i32>,
    /// Air time in Unix seconds.
    #[serde(rename = "airingAt")]
    pub airing_at: Option<i64>,
}

/// Core AniList media entry (anime) — used in list/search results.
#[derive(Debug, Deserialize)]
pub struct AniListMedia {
    pub id: i32,
    pub title: Option<AniListTitle>,
    /// Alternative titles / aliases (abbreviations, other-language titles).
    #[serde(default, deserialize_with = "strings_skipping_nulls")]
    pub synonyms: Option<Vec<String>>,
    /// Synopsis (HTML stripped if `asHtml: false` in query).
    pub description: Option<String>,
    #[serde(rename = "startDate")]
    pub start_date: Option<AniListDate>,
    #[serde(rename = "coverImage")]
    pub cover_image: Option<AniListCoverImage>,
    #[serde(rename = "bannerImage")]
    pub banner_image: Option<String>,
    pub genres: Option<Vec<String>>,
    pub popularity: Option<i32>,
    /// Score from 0–100.
    #[serde(rename = "averageScore")]
    pub average_score: Option<i32>,
    /// Total episode count (absent for ongoing or unannounced runs).
    pub episodes: Option<i32>,
    /// Typical episode length in minutes (the full runtime for a movie).
    pub duration: Option<i32>,
    /// Release status: `FINISHED`, `RELEASING`, `NOT_YET_RELEASED`,
    /// `CANCELLED`, `HIATUS`.
    pub status: Option<String>,
    /// Media format: `TV`, `TV_SHORT`, `MOVIE`, `OVA`, `ONA`, `SPECIAL`, etc.
    pub format: Option<String>,
    /// ISO 3166-1 alpha-2 country of origin.
    #[serde(rename = "countryOfOrigin")]
    pub country_of_origin: Option<String>,
    #[serde(rename = "isAdult")]
    pub is_adult: Option<bool>,
}

/// Extended AniList media entry — used in detail queries (includes studios, etc.).
#[derive(Debug, Deserialize)]
pub struct AniListMediaDetail {
    pub id: i32,
    pub title: Option<AniListTitle>,
    /// Alternative titles / aliases (abbreviations, other-language titles).
    #[serde(default, deserialize_with = "strings_skipping_nulls")]
    pub synonyms: Option<Vec<String>>,
    pub description: Option<String>,
    #[serde(rename = "startDate")]
    pub start_date: Option<AniListDate>,
    #[serde(rename = "endDate")]
    pub end_date: Option<AniListDate>,
    #[serde(rename = "coverImage")]
    pub cover_image: Option<AniListCoverImage>,
    #[serde(rename = "bannerImage")]
    pub banner_image: Option<String>,
    pub genres: Option<Vec<String>>,
    pub popularity: Option<i32>,
    #[serde(rename = "averageScore")]
    pub average_score: Option<i32>,
    pub episodes: Option<i32>,
    pub duration: Option<i32>,
    pub status: Option<String>,
    pub format: Option<String>,
    #[serde(rename = "countryOfOrigin")]
    pub country_of_origin: Option<String>,
    #[serde(rename = "isAdult")]
    pub is_adult: Option<bool>,
    /// Main production studios.
    pub studios: Option<AniListStudios>,
    /// The next scheduled episode; `null` when none is scheduled.
    #[serde(rename = "nextAiringEpisode")]
    pub next_airing_episode: Option<AniListAiringSchedule>,
    /// The MyAnimeList id; `null` when AniList knows none.
    #[serde(rename = "idMal")]
    pub id_mal: Option<i32>,
}

// ── Page response wrappers ────────────────────────────────────────────────────

/// `data` object for media list queries.
#[derive(Debug, Deserialize)]
pub(crate) struct MediaPageResponse {
    /// `Page` may be null in AniList error responses (e.g. rate-limited).
    #[serde(rename = "Page")]
    pub page: Option<MediaPageData>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct MediaPageData {
    #[serde(rename = "pageInfo")]
    pub page_info: PageInfo,
    #[serde(default)]
    pub media: Vec<AniListMedia>,
}

/// `data` object for single-media detail queries.
#[derive(Debug, Deserialize)]
pub(crate) struct MediaDetailResponse {
    #[serde(rename = "Media")]
    pub media: Option<AniListMediaDetail>,
}

/// The ids and format of a media entry, used by the external-id queries
/// (only [`MEDIA_EXTERNAL_IDS`](super::query::MEDIA_EXTERNAL_IDS) selects
/// `idMal`).
#[derive(Debug, Deserialize)]
pub(crate) struct AniListMediaIds {
    pub id: i32,
    #[serde(rename = "idMal", default)]
    pub id_mal: Option<i32>,
    #[serde(default)]
    pub format: Option<String>,
}

/// `data` object for the external-id queries.
#[derive(Debug, Deserialize)]
pub(crate) struct MediaIdsResponse {
    #[serde(rename = "Media")]
    pub media: Option<AniListMediaIds>,
}

/// `data` object for the media-recommendations query.
#[derive(Debug, Deserialize)]
pub(crate) struct MediaRecommendationsResponse {
    /// `null` when the media does not exist.
    #[serde(rename = "Media")]
    pub media: Option<MediaRecommendationsData>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct MediaRecommendationsData {
    /// The format of the media the recommendations are for.
    #[serde(default)]
    pub format: Option<String>,
    pub recommendations: Option<RecommendationConnection>,
}

/// A page of recommendations (`Media.recommendations`).
#[derive(Debug, Deserialize)]
pub(crate) struct RecommendationConnection {
    #[serde(rename = "pageInfo")]
    pub page_info: PageInfo,
    /// Nodes may themselves be `null` in the AniList schema.
    #[serde(default)]
    pub nodes: Vec<Option<RecommendationNode>>,
}

/// A single recommendation edge.
#[derive(Debug, Deserialize)]
pub(crate) struct RecommendationNode {
    /// The recommended media; `null` when it was deleted or is hidden.
    #[serde(rename = "mediaRecommendation")]
    pub media_recommendation: Option<AniListMedia>,
}

// ── Staff types ───────────────────────────────────────────────────────────────

/// Name object for an AniList staff member.
#[derive(Debug, Deserialize)]
pub struct AniListStaffName {
    pub full: Option<String>,
    pub native: Option<String>,
    #[serde(default)]
    pub alternative: Vec<String>,
}

/// Image object for a staff member.
#[derive(Debug, Deserialize)]
pub struct AniListStaffImage {
    pub large: Option<String>,
}

/// AniList staff member (real person — voice actor, director, etc.).
#[derive(Debug, Deserialize)]
pub struct AniListStaff {
    pub id: i32,
    pub name: Option<AniListStaffName>,
    pub image: Option<AniListStaffImage>,
    /// Primary occupations (e.g. `["Voice Actor", "Director"]`).
    #[serde(rename = "primaryOccupations")]
    pub primary_occupations: Option<Vec<String>>,
}

/// Extended staff info returned by detail queries.
#[derive(Debug, Deserialize)]
pub struct AniListStaffDetail {
    pub id: i32,
    pub name: Option<AniListStaffName>,
    pub image: Option<AniListStaffImage>,
    pub description: Option<String>,
    #[serde(rename = "primaryOccupations")]
    pub primary_occupations: Option<Vec<String>>,
    pub gender: Option<String>,
    #[serde(rename = "dateOfBirth")]
    pub date_of_birth: Option<AniListDate>,
    #[serde(rename = "dateOfDeath")]
    pub date_of_death: Option<AniListDate>,
    #[serde(rename = "homeTown")]
    pub home_town: Option<String>,
    #[serde(rename = "siteUrl")]
    pub site_url: Option<String>,
}

// ── Credits types ─────────────────────────────────────────────────────────────

/// `data` object for the media-credits query.
#[derive(Debug, Deserialize)]
pub(crate) struct MediaCreditsResponse {
    /// `null` when the media does not exist.
    #[serde(rename = "Media")]
    pub media: Option<MediaCreditsData>,
}

/// One page each of a media entry's characters and staff.
#[derive(Debug, Deserialize)]
pub(crate) struct MediaCreditsData {
    #[serde(default)]
    pub format: Option<String>,
    #[serde(default)]
    pub characters: Option<CharacterConnection>,
    #[serde(default)]
    pub staff: Option<StaffConnection>,
}

/// The `hasNextPage`-only page info the credits query selects.
#[derive(Debug, Deserialize)]
pub(crate) struct ConnectionPageInfo {
    #[serde(rename = "hasNextPage", default)]
    pub has_next_page: bool,
}

/// A page of `Media.characters`.
#[derive(Debug, Deserialize)]
pub(crate) struct CharacterConnection {
    #[serde(rename = "pageInfo")]
    pub page_info: Option<ConnectionPageInfo>,
    /// Edges may themselves be `null` in the AniList schema.
    #[serde(default)]
    pub edges: Vec<Option<CharacterEdge>>,
}

/// A character credited on a media entry, with its voice actors.
#[derive(Debug, Deserialize)]
pub(crate) struct CharacterEdge {
    pub node: Option<AniListCharacter>,
    #[serde(rename = "voiceActors", default)]
    pub voice_actors: Option<Vec<Option<AniListCreditStaff>>>,
}

/// The character selection of the credits query.
#[derive(Debug, Deserialize)]
pub(crate) struct AniListCharacter {
    pub name: Option<AniListCharacterName>,
}

/// A character's name.
#[derive(Debug, Deserialize)]
pub(crate) struct AniListCharacterName {
    pub full: Option<String>,
}

/// A page of `Media.staff`.
#[derive(Debug, Deserialize)]
pub(crate) struct StaffConnection {
    #[serde(rename = "pageInfo")]
    pub page_info: Option<ConnectionPageInfo>,
    /// Edges may themselves be `null` in the AniList schema.
    #[serde(default)]
    pub edges: Vec<Option<StaffEdge>>,
}

/// A staff member credited on a media entry, with their role.
#[derive(Debug, Deserialize)]
pub(crate) struct StaffEdge {
    /// The staff member's role on this media (e.g. `"Director"`).
    pub role: Option<String>,
    pub node: Option<AniListCreditStaff>,
}

/// The staff selection of the credits query (voice actors and crew).
#[derive(Debug, Deserialize)]
pub(crate) struct AniListCreditStaff {
    pub id: i32,
    pub name: Option<AniListStaffName>,
    pub image: Option<AniListStaffImage>,
}

/// `data` object for staff list queries.
#[derive(Debug, Deserialize)]
pub(crate) struct StaffPageResponse {
    /// `Page` may be null in AniList error responses (e.g. rate-limited).
    #[serde(rename = "Page")]
    pub page: Option<StaffPageData>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct StaffPageData {
    #[serde(rename = "pageInfo")]
    pub page_info: PageInfo,
    #[serde(default)]
    pub staff: Vec<AniListStaff>,
}

/// `data` object for single-staff detail queries.
#[derive(Debug, Deserialize)]
pub(crate) struct StaffDetailResponse {
    #[serde(rename = "Staff")]
    pub staff: Option<AniListStaffDetail>,
}
