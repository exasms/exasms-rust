//! Official Rust client for the [ExaSMS](https://app.exasms.com/developers/) public API.
//!
//! Send SMS and voice messages, check delivery status, credit balance, and
//! rates, and verify the callbacks ExaSMS sends to your server.
//!
//! ```no_run
//! # #[cfg(feature = "client")]
//! # async fn run() -> Result<(), exasms::Error> {
//! use exasms::{Client, sms::SmsSend};
//!
//! let client = Client::from_env()?; // EXASMS_API_KEY
//!
//! let balance = client.credit().balance().await?;
//! println!("Credit: {} THB", balance.balance);
//!
//! let request = SmsSend::new(["0812345678"], "Your order 1234 has shipped.").client_ref("order-1234");
//! let sent = client.sms().send(&request).await?;
//! println!("Campaign {} costs {} THB", sent.campaign_uid, sent.cost);
//! # Ok(())
//! # }
//! ```
//!
//! - Money is always [`Satang`] (an integer, `100` = 1 THB), never a float.
//! - Times are Unix seconds (UTC). A time that has not happened yet is `None`.
//! - A request that sends messages is retried only when it has a
//!   `client_ref`, so a message is never sent or charged twice. See
//!   [`ClientBuilder::max_retries`].
//! - Every enum of values from the server has an `Unknown` variant, and
//!   [`ErrorCode`] has `Other`, so a new value from ExaSMS does not break
//!   your program.
//! - [`webhook`] verifies and reads callbacks, and works without the
//!   `client` feature.
//!
//! The Thai usage guide is in
//! [docs/guide.md](https://github.com/exasms/exasms-rust/blob/main/docs/guide.md).
#![forbid(unsafe_code)]
#![warn(missing_docs)]
#![cfg_attr(docsrs, feature(doc_auto_cfg))]

#[cfg(all(
    feature = "client",
    not(any(feature = "rustls", feature = "native-tls"))
))]
compile_error!(
    "the `client` feature needs a TLS feature: enable `rustls` (the default) or `native-tls`"
);

pub mod error;
pub mod money;
mod serde_util;
pub mod types;
pub mod webhook;

#[cfg(feature = "client")]
pub mod campaign;
#[cfg(feature = "client")]
mod client;
#[cfg(feature = "client")]
pub mod credit;
#[cfg(feature = "client")]
pub mod message;
#[cfg(feature = "client")]
pub mod sender;
#[cfg(feature = "client")]
pub mod sms;
#[cfg(feature = "client")]
mod transport;
#[cfg(feature = "client")]
pub mod voice;

#[cfg(all(test, feature = "client"))]
mod contract;

#[cfg(feature = "client")]
pub use client::{Client, ClientBuilder};
pub use error::{ApiError, DecodeError, Error, ErrorCode, TransportError};
pub use money::Satang;

/// The base URL that [`Client`] uses unless you set another one.
pub const DEFAULT_BASE_URL: &str = "https://api.exasms.com/v1/";

/// The version of the ExaSMS API spec (`/api/v1/openapi.json`) this crate was built against.
pub const API_VERSION: &str = "1.2.0";
