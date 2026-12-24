# Changelog

All notable changes to the `exasms` crate are listed here. The crate follows [Semantic Versioning](https://semver.org/); while it is `0.x`, a breaking change raises the minor version.

## 0.3.0 — 2026-12-24

Not published yet. For ExaSMS API `v1` spec `1.4.0`.

- `ErrorCode::ContentBlocked` (906): the text to a Thai number has blocked words. Before, 0.2.0 reads it as `Other(906)`.
- `SkipReason::BlockedWord`: the same for one entry of `sms/batch`.

## 0.2.0 — 2026-12-24

For ExaSMS API `v1` spec `1.3.0`.

- `sms().check_text`: whether a finished text has words the network refuses in SMS to Thai numbers, and which ones.
- `sms().blocked_words`: the list of those words.
- `senders().is_set_by_system`: whether ExaSMS sets the sender name for Thai numbers, so requests must not name one.

## 0.1.4 — 2026-12-08

- docs.rs: build with `feature(doc_cfg)`, since nightly removed `doc_auto_cfg` (Rust 1.92). 0.1.3 has no documentation on docs.rs.

## 0.1.3 — 2026-12-08

First version on crates.io.

- README and guide: install with `cargo add exasms`, and link to docs.rs.

## 0.1.2 — 2026-12-06

Not published yet.

- Live tests: use the first approved sender name for Thai numbers when the organization has no default one. All live tests pass against the production API with a test key.

## 0.1.1 — 2026-12-06

Not published yet.

- Dependencies: require `serde` 1.0.229, `serde_json` 1.0.154, and `tokio` 1.54.1, the versions the tests run with. `hmac` stays at 0.12 and `sha2` at 0.10 to keep Rust 1.85 as the minimum.

## 0.1.0 — 2026-12-06

First version, for ExaSMS API `v1` spec `1.2.0` (not published yet).

- `Client` and `ClientBuilder`: API key check, base URL, timeout, retries, user agent, and your own `reqwest::Client`.
- Every `v1` endpoint: `sms().send`, `batch`, `estimate`, `estimate_batch`; `voice().send`, `estimate`, `voices`; `messages().status`, `list`, `pages`; `campaigns().cancel`; `credit().balance`, `rates`; `senders().list`.
- `Satang` for money, `Option<i64>` for times that have not happened, and enums with an `Unknown` value for every text value of the API.
- `Error` with `ErrorCode` for every API error code, and safe retries: a request that sends messages is retried only with a `client_ref`.
- `webhook`: `verify`, `verify_at`, `sign`, `parse`, and `verify_event` for callbacks, without the `client` feature.
- Contract tests against the API spec, tests against a mock API, live tests with a test key, and examples.
