# Implementing a provider

cameo's facade is a capability registry: a provider is any type that implements
one or more capability traits and is registered with `CameoClient::builder()`.
**Adding a provider requires no changes to cameo** — everything below uses only
the public API. See [ADR 0001](adr/0001-provider-abstraction.md) for the design
rationale; a complete, compiling example lives in
`tests/integration/registry_test.rs` (`StubProvider`).

## 1. Identity and capabilities

Every provider implements [`Provider`], which gives it a stable string id and
declares which capabilities it supports:

```rust
use cameo::{Capability, Provider};

struct OmdbProvider { /* http client, config, … */ }

impl Provider for OmdbProvider {
    fn id(&self) -> &str { "omdb" }
    fn capabilities(&self) -> &[Capability] {
        &[Capability::Search, Capability::Details]
    }
}
```

The id is how callers select the provider (`search_movies_with("omdb", …)`) and
how ids minted by this provider route back to it (`MediaId::new("omdb", …)`).

## 2. The two-layer pattern

Mirror the built-in providers: keep an inherent low-level client that speaks the
upstream API and returns **stable, hand-owned types** (or unified models), then
adapt it to the capability traits. The trait impls should be thin — convert to
unified models and map errors. `TmdbClient`'s inherent methods
(`src/providers/tmdb/client/`) and its trait impls
(`src/providers/tmdb/provider.rs`) are the reference.

When an inherent method and a trait method share a name (`TmdbClient`'s
`movie_details(u64)` and `DetailProvider::movie_details(&MediaId)`, for
example; each provider's inherent methods take its own native id type, `u64`
on both `TmdbClient` and `AniListClient`, narrowed to the upstream wire width
with a checked conversion), method-call syntax picks the inherent one. Callers reach the trait
form fully qualified: `DetailProvider::movie_details(&client, &id)`.

## 3. Config contract

Take configuration as a `Config` struct with a `new(...)` constructor and
`with_*` setters. Either reject invalid values with a clear error when the
client is constructed (as `TmdbClient::new` does for the credential, rate limit,
language, region, and URLs, and `AniListClient::new` does for `per_page`, the
base URL, and the rate limit). A setter may also clamp a value into range (as
`AniListConfig::with_per_page` clamps `per_page` to 1..=50), but public fields
can be set directly, so validate at construction as well. Name constructors
`new*` or `from_*` and keep `with_*` for chained setters. Never require callers
to build a `#[non_exhaustive]` struct literal.

## 4. Implement the capability traits

Each capability is one `#[async_trait]` trait. Implement every required method
of the ones you declared. Because they use `#[async_trait]`, reuse cameo's
re-export so you need no extra dependency:

```rust
use cameo::async_trait::async_trait;
use cameo::{Page, ProviderError, SearchProvider, UnifiedMovie, UnifiedPerson,
    UnifiedSearchResult, UnifiedTvShow};

#[async_trait]
impl SearchProvider for OmdbProvider {
    async fn search_movies(&self, query: &str, page: Option<u32>)
        -> Result<Page<UnifiedMovie>, ProviderError> {
        // 1. call your low-level client
        // 2. convert results to UnifiedMovie (use the new()/with_* builders)
        // 3. map any error to ProviderError
        Ok(Page::with_has_next(1, Vec::new(), false, 0, 0))
    }
    async fn search_tv_shows(&self, query: &str, page: Option<u32>)
        -> Result<Page<UnifiedTvShow>, ProviderError> {
        Ok(Page::with_has_next(1, Vec::new(), false, 0, 0))
    }
    async fn search_people(&self, query: &str, page: Option<u32>)
        -> Result<Page<UnifiedPerson>, ProviderError> {
        Ok(Page::with_has_next(1, Vec::new(), false, 0, 0))
    }
    async fn search_multi(&self, query: &str, page: Option<u32>)
        -> Result<Page<UnifiedSearchResult>, ProviderError> {
        Ok(Page::with_has_next(1, Vec::new(), false, 0, 0))
    }
}
```

The compiled version of this sample is `StubProvider` in
`tests/integration/registry_test.rs`.

Build the unified values with the model builders (`UnifiedMovie::new(id, title)
.with_*(…)`) — the models are `#[non_exhaustive]`, so struct literals won't
compile outside cameo. Mint ids with `MediaId::new(self.id(), NativeId::…)`.

## 5. Error mapping

Return [`ProviderError`]: map not-found to `NotFound`, auth failures to `Auth`,
rate limits to `RateLimited { retry_after }`, unsupported operations to
`Unsupported`, and anything else to the appropriate variant. The facade
wraps these in `CameoClientError::Provider` for callers.

The built-in providers also keep to two input rules, which callers of the
traits rely on:

- A `MediaId` minted by another provider, or one whose native part you cannot
  parse, fails with `InvalidInput` before anything is sent.
- `page: None` means the first page. Clamp or pass through an out-of-range
  page as your upstream API needs (TMDB clamps to `1..=500`; AniList sends the
  page unchanged), and document which.

## 6. Register with the facade

Register one `Arc` per capability trait you implement — no facade edits:

```rust
let client = CameoClient::builder()
    .register_search_provider(Arc::new(OmdbProvider::new(config)))
    .with_priority(["omdb", "tmdb"]) // optional default order
    .build()?;

let results = client.search_movies("Dune", None).await?;      // default priority
let omdb = client.search_movies_with("omdb", "Dune", None).await?; // explicit
```

Detail/season/recommendation/watch/credits/external-id calls route by the
origin of the `MediaId` you pass, so ids your provider minted come back to it
automatically (register a cast-and-crew source with
`register_credits_provider`). `find_by_external_id` instead fans out to every
`ExternalIdProvider` whose `external_sources()` lists the id's source
(register yours with `register_external_id_provider`) and merges the matches in
priority order. A capability no configured provider supports yields
`CameoClientError::Unsupported`.

[`Provider`]: https://docs.rs/cameo/latest/cameo/trait.Provider.html
[`ProviderError`]: https://docs.rs/cameo/latest/cameo/enum.ProviderError.html
