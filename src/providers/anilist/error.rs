use std::time::Duration;

use serde::Deserialize;

use crate::{
    core::error::{DecodeError, ProviderError, TransportError, match_kind_name},
    providers::{http::is_retryable_status, retry::Retryable},
    unified::MatchKind,
};

/// A source location within a GraphQL query where an error occurred.
#[non_exhaustive]
#[derive(Debug, Clone, Deserialize)]
pub struct AniListErrorLocation {
    /// 1-indexed line within the query document.
    pub line: i64,
    /// 1-indexed column within the query document.
    pub column: i64,
}

/// A GraphQL error object returned by the AniList API.
///
/// Models the full error shape so callers can inspect the machine-readable
/// `status` (used to derive [`AniListError::NotFound`]) instead of parsing the
/// human-readable `message`, which is fragile against rewording or localization.
#[non_exhaustive]
#[derive(Debug, Clone, Deserialize)]
pub struct AniListGqlError {
    /// Human-readable error message.
    pub message: String,
    /// Machine-readable status code (mirrors the HTTP status; `404` for
    /// not-found, `429` for rate limiting, etc.).
    ///
    /// When AniList omits it on a non-2xx response, the client fills it in
    /// from the HTTP status.
    #[serde(default)]
    pub status: Option<i64>,
    /// Query locations the error refers to.
    #[serde(default)]
    pub locations: Vec<AniListErrorLocation>,
    /// Response path the error refers to (field names / list indices).
    #[serde(default)]
    pub path: Vec<serde_json::Value>,
    /// Implementation-specific error extensions.
    #[serde(default)]
    pub extensions: Option<serde_json::Value>,
}

/// Error type for the AniList provider.
#[non_exhaustive]
#[derive(Debug, thiserror::Error)]
pub enum AniListError {
    /// HTTP transport error (connection, DNS, TLS) — no response was received.
    ///
    /// The [`TransportError`] never holds the request URL, matching the TMDB
    /// provider's redaction policy. The original HTTP-client error, stripped
    /// of that URL, is its [`source`](std::error::Error::source).
    #[error("HTTP transport error: {0}")]
    Http(#[source] TransportError),

    /// The server returned an error HTTP status with no usable GraphQL body
    /// (e.g. a 5xx HTML page). Carries the `Retry-After` delay when present.
    #[error("AniList HTTP error {status}: {message}")]
    Status {
        /// HTTP response status code.
        status: u16,
        /// The `Retry-After` delay, if the response supplied one.
        retry_after: Option<Duration>,
        /// A short description (a truncated body, or a generic message).
        message: String,
    },

    /// One or more GraphQL errors were returned with no usable `data` — the
    /// root field the query needed (e.g. `Media` or `Page`) was null or
    /// missing. Errors without a `status` inherit a non-2xx HTTP status.
    ///
    /// Carries the `Retry-After` delay so a retry layer can honor rate limits
    /// signaled via GraphQL errors (AniList returns `429` this way).
    #[error("GraphQL errors: {}", .errors.iter().map(|e| e.message.as_str()).collect::<Vec<_>>().join("; "))]
    GraphQL {
        /// The structured GraphQL error objects.
        errors: Vec<AniListGqlError>,
        /// The `Retry-After` delay, if the response supplied one.
        retry_after: Option<Duration>,
    },

    /// The response body could not be parsed as a GraphQL envelope.
    ///
    /// The JSON parser's error is the [`DecodeError`]'s
    /// [`source`](std::error::Error::source).
    #[error("deserialization error: {0}")]
    Deserialization(#[source] DecodeError),

    /// A successful response contained no `data` field.
    #[error("no data returned from AniList")]
    NoData,

    /// The requested resource was not found (a GraphQL error with `status` 404).
    #[error("not found")]
    NotFound,

    /// The id names an anime of the other kind than the method asked for:
    /// `movie_details` on a TV series, `tv_show_details` on a movie, or a
    /// provider-trait method naming one kind on an id of the other (see
    /// [Ids](super::client::AniListClient#ids)). The record exists, so this
    /// is distinct from [`NotFound`](Self::NotFound); a caller holding a stale
    /// kind can re-key the id to `actual`. Not retryable.
    #[error("the AniList id names a {}, not the requested kind", match_kind_name(*.actual))]
    WrongKind {
        /// The kind AniList's `format` places the anime in.
        actual: MatchKind,
    },

    /// A response reported a page number or total that does not fit the
    /// `u32` a [`Page`](crate::core::pagination::Page) carries (negative).
    ///
    /// The value is reported rather than wrapped, so a malformed page is
    /// never passed off as a real one. Not retryable.
    #[error("AniList reported an out-of-range `{field}`: {value}")]
    PageOutOfRange {
        /// The `pageInfo` field: `currentPage`, `lastPage`, or `total`.
        field: &'static str,
        /// The value AniList reported.
        value: i64,
    },

    /// Invalid configuration (rejected at construction time).
    #[error("invalid configuration: {0}")]
    InvalidConfig(String),

    /// A caller-supplied argument AniList cannot represent, such as an id
    /// above `i32::MAX` (the width of GraphQL's `Int`). Nothing is sent. Not
    /// retryable.
    #[error("invalid input: {0}")]
    InvalidInput(String),
}

impl AniListError {
    /// Wrap a `reqwest` error as [`AniListError::Http`], stripping its request
    /// URL (consistent with `TmdbError`, whose v3 API key travels in the URL).
    pub(crate) fn from_reqwest(err: reqwest::Error) -> Self {
        AniListError::Http(TransportError::from_reqwest(err, ToString::to_string))
    }
}

impl Retryable for AniListError {
    /// Whether this failure is transient and worth retrying: a 429/5xx status
    /// (surfaced either as `Status` or as a GraphQL error), or a connect/timeout
    /// transport error.
    fn is_retryable(&self) -> bool {
        match self {
            AniListError::Status { status, .. } => is_retryable_status(*status),
            AniListError::GraphQL { errors, .. } => errors
                .iter()
                .filter_map(|e| e.status)
                .any(|s| u16::try_from(s).is_ok_and(is_retryable_status)),
            AniListError::Http(e) => e.is_timeout() || e.is_connect(),
            _ => false,
        }
    }

    /// The server-supplied `Retry-After` delay, if any.
    fn retry_after(&self) -> Option<Duration> {
        match self {
            AniListError::Status { retry_after, .. }
            | AniListError::GraphQL { retry_after, .. } => *retry_after,
            _ => None,
        }
    }
}

impl From<AniListError> for ProviderError {
    fn from(err: AniListError) -> Self {
        match err {
            AniListError::Http(e) => ProviderError::Transport(e.to_string()),
            AniListError::Deserialization(e) => ProviderError::Deserialization(e.to_string()),
            AniListError::InvalidConfig(s) | AniListError::InvalidInput(s) => {
                ProviderError::InvalidInput(s)
            }
            AniListError::NotFound => ProviderError::NotFound,
            AniListError::WrongKind { actual } => ProviderError::WrongKind { actual },
            AniListError::NoData => ProviderError::Other("no data returned".to_string()),
            e @ AniListError::PageOutOfRange { .. } => {
                ProviderError::Deserialization(e.to_string())
            }
            AniListError::Status {
                status,
                retry_after,
                message,
            } => ProviderError::from_http_status(status, message, retry_after),
            AniListError::GraphQL {
                ref errors,
                retry_after,
            } => {
                if errors.iter().any(|e| e.status == Some(429)) {
                    ProviderError::RateLimited { retry_after }
                } else if errors.iter().any(|e| e.status == Some(404)) {
                    ProviderError::NotFound
                } else if let Some(status) = most_severe_gql_status(errors) {
                    let message = errors
                        .iter()
                        .map(|e| e.message.as_str())
                        .collect::<Vec<_>>()
                        .join("; ");
                    // No error carries 404 or 429 here (both are handled
                    // above), so this yields `Auth` or `Api`.
                    ProviderError::from_http_status(status, message, retry_after)
                } else {
                    ProviderError::Other(err.to_string())
                }
            }
        }
    }
}

/// The most severe HTTP-error status among AniList GraphQL errors: the
/// highest `4xx`/`5xx` value (so `5xx` outranks `4xx`). Statuses outside that
/// range (e.g. the `200` AniList attaches to non-fatal errors) are ignored.
fn most_severe_gql_status(errors: &[AniListGqlError]) -> Option<u16> {
    errors
        .iter()
        .filter_map(|e| e.status)
        .filter_map(|s| u16::try_from(s).ok())
        .filter(|s| (400..=599).contains(s))
        .max()
}

#[cfg(test)]
mod tests;
