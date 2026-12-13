use std::{fmt, sync::Arc, time::Duration};

use crate::unified::MatchKind;

/// The unified error type returned by provider trait implementations.
///
/// Per ADR 0001, provider traits return this single concrete type (rather than a
/// per-provider associated error) so they are `dyn`-compatible. Each provider
/// maps its native error (`TmdbError`, `AniListError`) into `ProviderError` via
/// `From`.
///
/// # Matching on variants
///
/// ```
/// use cameo::ProviderError;
///
/// fn handle(err: ProviderError) {
///     match err {
///         ProviderError::NotFound => eprintln!("not found"),
///         ProviderError::RateLimited { retry_after } => {
///             eprintln!("rate limited; retry after {retry_after:?}");
///         }
///         ProviderError::Api { status, message } => eprintln!("HTTP {status}: {message}"),
///         other => eprintln!("{other}"),
///     }
/// }
/// ```
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ProviderError {
    /// The requested resource was not found.
    #[error("resource not found")]
    NotFound,

    /// The id names a record of the other kind than the lookup asked for: a
    /// movie lookup found a TV show, or a TV-show lookup found a movie.
    ///
    /// Distinct from [`NotFound`](Self::NotFound): the record exists, so a
    /// caller holding a stale kind can re-key it to `actual` rather than
    /// treat it as gone. Raised by providers whose movies and series share
    /// one id space (AniList).
    #[error("the id names a {}, not the requested kind", match_kind_name(*.actual))]
    WrongKind {
        /// The kind the record actually is.
        actual: MatchKind,
    },

    /// The provider does not support this operation.
    #[error("operation not supported by this provider")]
    Unsupported,

    /// The provider rate-limited the request.
    #[error("rate limited{}", .retry_after.map(|d| format!(" (retry after {}s)", d.as_secs())).unwrap_or_default())]
    RateLimited {
        /// The server-requested wait before retrying, if provided.
        retry_after: Option<Duration>,
    },

    /// Authentication failed (bad or missing credentials).
    #[error("authentication failed: {0}")]
    Auth(String),

    /// The provider returned an error status.
    #[error("API error (HTTP {status}): {message}")]
    Api {
        /// HTTP status code.
        status: u16,
        /// Human-readable message.
        message: String,
    },

    /// A transport-level failure (connection, DNS, TLS, timeout).
    #[error("transport error: {0}")]
    Transport(String),

    /// A response body could not be deserialized.
    #[error("deserialization error: {0}")]
    Deserialization(String),

    /// The caller supplied invalid input or configuration.
    #[error("invalid input: {0}")]
    InvalidInput(String),

    /// Any other provider error.
    #[error("provider error: {0}")]
    Other(String),
}

impl ProviderError {
    /// Classify an HTTP error `status`: `401`/`403` is [`Auth`](Self::Auth)
    /// carrying `message`, `404` is [`NotFound`](Self::NotFound), `429` is
    /// [`RateLimited`](Self::RateLimited) carrying `retry_after`, and any
    /// other status is [`Api`](Self::Api).
    pub(crate) fn from_http_status(
        status: u16,
        message: String,
        retry_after: Option<Duration>,
    ) -> Self {
        match status {
            401 | 403 => ProviderError::Auth(message),
            404 => ProviderError::NotFound,
            429 => ProviderError::RateLimited { retry_after },
            _ => ProviderError::Api { status, message },
        }
    }
}

/// The lowercase name of `kind` used in error messages (`movie`, `TV show`).
pub(crate) fn match_kind_name(kind: MatchKind) -> &'static str {
    match kind {
        MatchKind::Movie => "movie",
        MatchKind::TvShow => "TV show",
    }
}

/// The shared, type-erased source of a [`TransportError`] or [`DecodeError`].
type Source = Arc<dyn std::error::Error + Send + Sync + 'static>;

/// A transport failure: no usable HTTP response was received.
///
/// Carried by `TmdbError::Http`, `AniListError::Http` and `TvdbError::Http`. It classifies the
/// failure the way a retry layer needs ([`is_connect`](Self::is_connect),
/// [`is_timeout`](Self::is_timeout)) and describes it in its `Display` output.
///
/// The HTTP client's own error type is not part of cameo's public API, so a
/// major upgrade of that client is not a cameo breaking change. Where the
/// original error can be kept without its request URL, it is the
/// [`source`](std::error::Error::source) (downcast it to inspect it); a TMDB
/// failure raised inside the generated client has no source, because that
/// original cannot be separated from a URL that carries a v3 `api_key`.
/// Neither the description nor the source ever holds the request URL's
/// `api_key` query value.
#[derive(Debug, Clone)]
pub struct TransportError {
    kind: TransportKind,
    message: String,
    source: Option<Source>,
}

/// The class of a [`TransportError`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(
    not(any(feature = "tmdb", feature = "anilist", feature = "tvdb")),
    allow(dead_code)
)]
pub(crate) enum TransportKind {
    /// Connection-level: DNS, refused or reset connection, TLS handshake.
    Connect,
    /// A connect or total-request timeout elapsed.
    Timeout,
    /// Anything else: malformed HTTP, redirect exhaustion, a body cut short,
    /// a connection closed before any response.
    Other,
}

impl TransportError {
    /// A transport error of `kind` described by `message`, with no source.
    ///
    /// The caller redacts `message`: it is printed as given.
    #[cfg_attr(not(feature = "tmdb"), allow(dead_code))]
    pub(crate) fn new(kind: TransportKind, message: String) -> Self {
        Self {
            kind,
            message,
            source: None,
        }
    }

    /// A transport error wrapping `err`, classified from it and described by
    /// `describe`. The request URL is stripped from `err` before `describe`
    /// sees it and before it is kept as the [`source`](std::error::Error::source).
    #[cfg_attr(
        not(any(feature = "tmdb", feature = "anilist", feature = "tvdb")),
        allow(dead_code)
    )]
    pub(crate) fn from_reqwest(
        err: reqwest::Error,
        describe: impl FnOnce(&reqwest::Error) -> String,
    ) -> Self {
        let kind = if err.is_timeout() {
            TransportKind::Timeout
        } else if err.is_connect() {
            TransportKind::Connect
        } else {
            TransportKind::Other
        };
        let err = err.without_url();
        Self {
            kind,
            message: describe(&err),
            source: Some(Arc::new(err)),
        }
    }

    /// Whether the connection could not be established (DNS, refused or reset
    /// connection, TLS handshake). Transient: worth retrying.
    pub fn is_connect(&self) -> bool {
        self.kind == TransportKind::Connect
    }

    /// Whether a connect or total-request timeout elapsed. Transient: worth
    /// retrying.
    pub fn is_timeout(&self) -> bool {
        self.kind == TransportKind::Timeout
    }
}

impl fmt::Display for TransportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for TransportError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        self.source
            .as_deref()
            .map(|e| e as &(dyn std::error::Error + 'static))
    }
}

/// A body or stored value that could not be decoded from (or encoded to) its
/// JSON form.
///
/// Carried by `TmdbError::Deserialization`, `AniListError::Deserialization`,
/// `TvdbError::Deserialization` and `CacheError::Serialization`. The JSON library's own error type is not
/// part of cameo's public API, so a major upgrade of that library is not a
/// cameo breaking change. Where a JSON parser error produced it, that error is
/// the [`source`](std::error::Error::source) (downcast it to inspect it); a
/// decode failure the generated TMDB client reports carries only its message.
#[derive(Debug, Clone)]
pub struct DecodeError {
    message: String,
    source: Option<Source>,
}

impl DecodeError {
    /// A decode error described by `message`, with no source.
    #[cfg_attr(not(feature = "tmdb"), allow(dead_code))]
    pub(crate) fn new(message: String) -> Self {
        Self {
            message,
            source: None,
        }
    }

    /// A decode error wrapping a JSON parser error, which becomes its
    /// [`source`](std::error::Error::source).
    #[cfg_attr(
        not(any(feature = "anilist", feature = "tvdb", feature = "cache")),
        allow(dead_code)
    )]
    pub(crate) fn json(err: serde_json::Error) -> Self {
        Self {
            message: err.to_string(),
            source: Some(Arc::new(err)),
        }
    }
}

impl fmt::Display for DecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for DecodeError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        self.source
            .as_deref()
            .map(|e| e as &(dyn std::error::Error + 'static))
    }
}

#[cfg(test)]
mod tests;
