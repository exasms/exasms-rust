//! Verifying and reading the callbacks ExaSMS sends to your server.
//!
//! When a message sent with an API key changes state, ExaSMS `POST`s JSON to
//! the callback URL of that key, signed with the key's callback secret
//! (`whsec_…`). Check the signature against the **raw body** before you trust
//! anything in it:
//!
//! ```
//! use exasms::webhook::{self, Event};
//!
//! fn handle(secret: &str, signature_header: &str, body: &[u8]) -> u16 {
//!     match webhook::verify_event(secret, signature_header, body) {
//!         Ok(Event::MessageStatus(event)) => {
//!             // Skip event.delivery_uid if you have seen it (retries repeat it), then
//!             // update your record of event.message.uid or event.message.client_ref.
//!             204
//!         }
//!         Ok(_) => 204,
//!         Err(_) => 400,
//!     }
//! }
//! ```
//!
//! Answer with HTTP 2xx within 10 seconds. Otherwise ExaSMS tries again later
//! (from 30 seconds, doubling up to 6 hours, at most 8 times) with the same
//! `delivery_uid`. Callbacks can arrive out of order: compare
//! `message.stamp` and `message.state` with what you have.
//!
//! This module does not need the `client` feature.

use std::fmt;
use std::time::{SystemTime, UNIX_EPOCH};

use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize};
use sha2::Sha256;

use crate::error::DecodeError;
use crate::money::Satang;
use crate::serde_util;
use crate::types::{Channel, MessageState, RouteType};

/// The header with the signature: `t=<unix seconds>,v1=<hex>`.
pub const SIGNATURE_HEADER: &str = "X-ExaSMS-Signature";
/// The header with the event name: `message.status` or `test`.
pub const EVENT_HEADER: &str = "X-ExaSMS-Event";
/// The header with the delivery uid; the same on every retry of one callback.
pub const DELIVERY_HEADER: &str = "X-ExaSMS-Delivery";
/// How far, in seconds, the signature time may be from now.
pub const TOLERANCE_SEC: i64 = 300;
/// `txt_event` of a message state change.
pub const EVENT_MESSAGE_STATUS: &str = "message.status";
/// `txt_event` of a test sent from the portal.
pub const EVENT_TEST: &str = "test";

/// Why a signature was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum VerifyError {
    /// The secret is empty, for example an environment variable that is not set.
    NoSecret,
    /// The header is not `t=<unix seconds>,v1=<hex>`.
    Malformed,
    /// The signature does not match the body and the secret.
    Mismatch,
    /// The signature time is more than the tolerance away from now.
    Expired,
}

impl fmt::Display for VerifyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            VerifyError::NoSecret => "exasms: the callback secret is empty",
            VerifyError::Malformed => {
                "exasms: the callback signature header is not t=<time>,v1=<hex>"
            }
            VerifyError::Mismatch => "exasms: the callback signature does not match",
            VerifyError::Expired => "exasms: the callback signature is too old or from the future",
        })
    }
}

impl std::error::Error for VerifyError {}

/// Why [`verify_event`] refused a callback.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum WebhookError {
    /// The signature is not valid.
    Signature(VerifyError),
    /// The signature is valid but the body is not a callback.
    Body(DecodeError),
}

impl fmt::Display for WebhookError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            WebhookError::Signature(e) => e.fmt(f),
            WebhookError::Body(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for WebhookError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            WebhookError::Signature(e) => Some(e),
            WebhookError::Body(e) => Some(e),
        }
    }
}

/// Checks the signature header against the raw body, with the time now and
/// [`TOLERANCE_SEC`].
pub fn verify(secret: &str, signature: &str, body: &[u8]) -> Result<(), VerifyError> {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    verify_at(secret, signature, body, now, TOLERANCE_SEC)
}

/// Checks the signature header against the raw body at the given time (Unix
/// seconds) and tolerance (seconds). Use it in tests.
///
/// The signature is the HMAC-SHA256 of `"<t>.<body>"` with the whole secret,
/// `whsec_` included, as the key. The comparison takes the same time whatever
/// the signature is.
///
/// ```
/// use exasms::webhook;
///
/// let body = br#"{"txt_event":"test"}"#;
/// let header = "t=1767225600,v1=0000";
/// assert!(webhook::verify_at("whsec_xxxxxxxx", header, body, 1767225600, 300).is_err());
/// ```
pub fn verify_at(
    secret: &str,
    signature: &str,
    body: &[u8],
    now: i64,
    tolerance: i64,
) -> Result<(), VerifyError> {
    if secret.is_empty() {
        return Err(VerifyError::NoSecret);
    }
    let mut stamp = None;
    let mut v1 = None;
    for part in signature.split(',') {
        match part.trim().split_once('=') {
            Some(("t", value)) => stamp = value.trim().parse::<i64>().ok(),
            Some(("v1", value)) => v1 = Some(value.trim()),
            _ => {}
        }
    }
    let (Some(stamp), Some(v1)) = (stamp, v1) else {
        return Err(VerifyError::Malformed);
    };
    let expected = decode_hex(v1).ok_or(VerifyError::Malformed)?;
    if stamp.abs_diff(now) > tolerance.unsigned_abs() {
        return Err(VerifyError::Expired);
    }
    mac(secret, stamp, body)
        .verify_slice(&expected)
        .map_err(|_| VerifyError::Mismatch)
}

/// The signature header ExaSMS would send for `body` at `stamp`. Use it to
/// test your callback handler.
///
/// ```
/// use exasms::webhook;
///
/// let body = br#"{"txt_event":"test","txt_delivery_uid":"D1","int_stamp":1767225600,"txt_message":"hi"}"#;
/// let header = webhook::sign("whsec_xxxxxxxx", 1767225600, body);
/// assert!(webhook::verify_at("whsec_xxxxxxxx", &header, body, 1767225600, 300).is_ok());
/// ```
pub fn sign(secret: &str, stamp: i64, body: &[u8]) -> String {
    let bytes = mac(secret, stamp, body).finalize().into_bytes();
    let hex: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    format!("t={stamp},v1={hex}")
}

fn mac(secret: &str, stamp: i64, body: &[u8]) -> Hmac<Sha256> {
    let mut mac = <Hmac<Sha256> as Mac>::new_from_slice(secret.as_bytes())
        .expect("HMAC takes a key of any length");
    mac.update(stamp.to_string().as_bytes());
    mac.update(b".");
    mac.update(body);
    mac
}

fn decode_hex(text: &str) -> Option<Vec<u8>> {
    if text.is_empty() || text.len() % 2 != 0 {
        return None;
    }
    (0..text.len())
        .step_by(2)
        .map(|i| {
            text.get(i..i + 2)
                .and_then(|pair| u8::from_str_radix(pair, 16).ok())
        })
        .collect()
}

/// Reads a callback body **without** checking the signature. Use
/// [`verify_event`] for callbacks from the network; this is for tests.
pub fn parse(body: &[u8]) -> Result<Event, DecodeError> {
    let value: serde_json::Value = serde_json::from_slice(body)
        .map_err(|e| DecodeError::from_json("The callback body", &e))?;
    let event = value
        .get("txt_event")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_string();
    let read = |e: serde_json::Error| DecodeError::from_json("The callback body", &e);
    Ok(match event.as_str() {
        EVENT_MESSAGE_STATUS => Event::MessageStatus(serde_json::from_value(value).map_err(read)?),
        EVENT_TEST => Event::Test(serde_json::from_value(value).map_err(read)?),
        _ => {
            let delivery_uid = value
                .get("txt_delivery_uid")
                .and_then(|v| v.as_str())
                .unwrap_or_default()
                .to_string();
            let stamp = value
                .get("int_stamp")
                .and_then(|v| v.as_i64())
                .unwrap_or_default();
            Event::Unknown(UnknownEvent {
                event,
                delivery_uid,
                stamp,
                body: value,
            })
        }
    })
}

/// Checks the signature with [`verify`], then reads the body with [`parse`].
pub fn verify_event(secret: &str, signature: &str, body: &[u8]) -> Result<Event, WebhookError> {
    verify(secret, signature, body).map_err(WebhookError::Signature)?;
    parse(body).map_err(WebhookError::Body)
}

/// A callback.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum Event {
    /// A message changed state (`message.status`).
    MessageStatus(MessageStatusEvent),
    /// A test sent from the portal (`test`).
    Test(TestEvent),
    /// An event this version of the crate does not know.
    Unknown(UnknownEvent),
}

impl Event {
    /// The delivery uid: the same on every retry of one callback, so you can
    /// skip a callback you have handled.
    pub fn delivery_uid(&self) -> &str {
        match self {
            Event::MessageStatus(e) => &e.delivery_uid,
            Event::Test(e) => &e.delivery_uid,
            Event::Unknown(e) => &e.delivery_uid,
        }
    }
}

/// A message changed state.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
#[non_exhaustive]
pub struct MessageStatusEvent {
    /// `txt_delivery_uid`.
    #[serde(rename = "txt_delivery_uid")]
    pub delivery_uid: String,
    /// `int_stamp`: when this callback was sent (Unix seconds).
    #[serde(rename = "int_stamp")]
    pub stamp: i64,
    /// `jso_message`.
    #[serde(rename = "jso_message")]
    pub message: CallbackMessage,
}

/// The message in a callback. It has no phone number and no text: match it
/// with `uid` or `client_ref`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
#[non_exhaustive]
pub struct CallbackMessage {
    /// `txt_uid`.
    #[serde(rename = "txt_uid")]
    pub uid: String,
    /// `txt_campaign_uid`.
    #[serde(rename = "txt_campaign_uid")]
    pub campaign_uid: String,
    /// `txt_client_ref`: the reference of the request that sent it.
    #[serde(rename = "txt_client_ref", with = "serde_util::text")]
    pub client_ref: Option<String>,
    /// `txt_channel`.
    #[serde(rename = "txt_channel")]
    pub channel: Channel,
    /// `txt_route_type`.
    #[serde(rename = "txt_route_type")]
    pub route_type: RouteType,
    /// `txt_state`: the new state.
    #[serde(rename = "txt_state")]
    pub state: MessageState,
    /// `txt_error`: why, when it failed.
    #[serde(rename = "txt_error")]
    pub error: String,
    /// `int_part`.
    #[serde(rename = "int_part")]
    pub part: i64,
    /// `int_cost`.
    #[serde(rename = "int_cost")]
    pub cost: Satang,
    /// `int_stamp`: when the message was created.
    #[serde(rename = "int_stamp")]
    pub stamp: i64,
    /// `int_sent_stamp`.
    #[serde(rename = "int_sent_stamp", with = "serde_util::stamp")]
    pub sent_stamp: Option<i64>,
    /// `int_done_stamp`.
    #[serde(rename = "int_done_stamp", with = "serde_util::stamp")]
    pub done_stamp: Option<i64>,
    /// `int_duration_sec`: voice only.
    #[serde(rename = "int_duration_sec")]
    pub duration_sec: i64,
    /// `int_minute_billed`: voice only.
    #[serde(rename = "int_minute_billed")]
    pub minute_billed: i64,
}

/// A test sent from the portal.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
#[non_exhaustive]
pub struct TestEvent {
    /// `txt_delivery_uid`.
    #[serde(rename = "txt_delivery_uid")]
    pub delivery_uid: String,
    /// `int_stamp`.
    #[serde(rename = "int_stamp")]
    pub stamp: i64,
    /// `txt_message`.
    #[serde(rename = "txt_message")]
    pub message: String,
}

/// An event this version of the crate does not know.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct UnknownEvent {
    /// `txt_event`.
    pub event: String,
    /// `txt_delivery_uid`.
    pub delivery_uid: String,
    /// `int_stamp`.
    pub stamp: i64,
    /// The whole body.
    pub body: serde_json::Value,
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECRET: &str = "whsec_test0123456789";
    const BODY: &[u8] = br#"{"txt_event":"message.status","txt_delivery_uid":"01JX0000000000000000000CBK","int_stamp":1767225600,"jso_message":{"txt_uid":"01JX0000000000000000000MSG","txt_campaign_uid":"01JX0000000000000000000CMP","txt_client_ref":"order-1234","txt_channel":"sms","txt_route_type":"sms_domestic","txt_state":"delivered","txt_error":"","int_part":1,"int_cost":35,"int_stamp":1767225590,"int_sent_stamp":1767225591,"int_done_stamp":1767225599,"int_duration_sec":0,"int_minute_billed":0}}"#;
    /// Made by `exasms_api::callback::sign(SECRET, 1767225600, BODY)` on the server.
    const SERVER_SIGNATURE: &str =
        "t=1767225600,v1=457f60185894debfa84076e099a8fe9f75397e0d136e305124e19918628f1d6e";

    #[test]
    fn matches_the_server() {
        assert_eq!(sign(SECRET, 1_767_225_600, BODY), SERVER_SIGNATURE);
        assert_eq!(
            verify_at(SECRET, SERVER_SIGNATURE, BODY, 1_767_225_600, TOLERANCE_SEC),
            Ok(())
        );
    }

    #[test]
    fn refuses_what_does_not_match() {
        let now = 1_767_225_600;
        let header = sign(SECRET, now, BODY);
        assert_eq!(verify_at(SECRET, &header, BODY, now + 300, 300), Ok(()));
        assert_eq!(
            verify_at(SECRET, &header, BODY, now + 301, 300),
            Err(VerifyError::Expired)
        );
        assert_eq!(
            verify_at(SECRET, &header, BODY, now - 301, 300),
            Err(VerifyError::Expired)
        );
        assert_eq!(
            verify_at("whsec_other", &header, BODY, now, 300),
            Err(VerifyError::Mismatch)
        );
        assert_eq!(
            verify_at("", &header, BODY, now, 300),
            Err(VerifyError::NoSecret)
        );
        let mut changed = BODY.to_vec();
        changed[30] ^= 1;
        assert_eq!(
            verify_at(SECRET, &header, &changed, now, 300),
            Err(VerifyError::Mismatch)
        );
        for bad in [
            "",
            "t=1",
            "v1=00",
            "t=x,v1=00",
            "t=1767225600,v1=0",
            "t=1767225600,v1=zz",
            "t=1767225600,v1=ก๐",
        ] {
            assert_eq!(
                verify_at(SECRET, bad, BODY, now, 300),
                Err(VerifyError::Malformed),
                "{bad:?}"
            );
        }
        // The order of the parts and spaces do not matter.
        let (t, v1) = header.split_once(',').unwrap();
        assert_eq!(
            verify_at(SECRET, &format!("{v1}, {t}"), BODY, now, 300),
            Ok(())
        );
    }

    #[test]
    fn reads_every_event() {
        let Event::MessageStatus(event) = parse(BODY).unwrap() else {
            panic!()
        };
        assert_eq!(event.delivery_uid, "01JX0000000000000000000CBK");
        assert_eq!(event.message.state, MessageState::Delivered);
        assert_eq!(event.message.client_ref.as_deref(), Some("order-1234"));
        assert_eq!(event.message.cost, Satang(35));
        assert_eq!(event.message.done_stamp, Some(1_767_225_599));

        let test = br#"{"txt_event":"test","txt_delivery_uid":"D1","int_stamp":5,"txt_message":"This is a test callback from ExaSMS."}"#;
        let Event::Test(event) = parse(test).unwrap() else {
            panic!()
        };
        assert_eq!(event.delivery_uid, "D1");

        let future = br#"{"txt_event":"campaign.done","txt_delivery_uid":"D2","int_stamp":6}"#;
        let event = parse(future).unwrap();
        assert_eq!(event.delivery_uid(), "D2");
        assert!(
            matches!(event, Event::Unknown(UnknownEvent { ref event, .. }) if event == "campaign.done")
        );

        assert!(parse(b"not json").is_err());
    }

    #[test]
    fn verify_event_checks_first() {
        let header = sign(SECRET, 1, BODY);
        assert!(matches!(
            verify_event(SECRET, &header, BODY),
            Err(WebhookError::Signature(VerifyError::Expired))
        ));
    }
}
