//! SMS: send, send a batch, estimate, and check for blocked words. Also the result types that voice
//! messages share.

use serde::{Deserialize, Serialize};

use crate::Client;
use crate::error::Error;
use crate::money::Satang;
use crate::serde_util;
use crate::transport::Retry;
use crate::types::{
    CampaignState, Category, Channel, Encoding, MessageState, RouteType, SkipReason,
};

pub(crate) const PATH_SEND: &str = "sms/send";
pub(crate) const PATH_BATCH: &str = "sms/batch";
pub(crate) const PATH_ESTIMATE: &str = "sms/estimate";
pub(crate) const PATH_BLOCKED_WORDS: &str = "sms/blocked_words";
pub(crate) const PATH_CHECK_TEXT: &str = "sms/check_text";

/// SMS endpoints. Get it with [`Client::sms`].
#[derive(Debug, Clone, Copy)]
pub struct Sms<'a> {
    pub(crate) client: &'a Client,
}

impl Sms<'_> {
    /// Sends one text to one or more recipients (`sms/send`).
    ///
    /// The request is retried after a temporary error only when it has a
    /// [`client_ref`](SmsSend::client_ref).
    ///
    /// ```no_run
    /// use exasms::sms::SmsSend;
    ///
    /// # async fn run(client: exasms::Client) -> Result<(), exasms::Error> {
    /// let request = SmsSend::new(["0812345678"], "Your order 1234 has shipped.").client_ref("order-1234");
    /// let sent = client.sms().send(&request).await?;
    /// for message in &sent.messages {
    ///     println!("{} -> {}", message.to, message.uid);
    /// }
    /// # Ok(())
    /// # }
    /// ```
    pub async fn send(&self, request: &SmsSend) -> Result<SendResult, Error> {
        let retry = Retry::with_client_ref(request.options.client_ref.as_deref());
        self.client
            .transport()
            .post(PATH_SEND, request, retry)
            .await
    }

    /// Sends a different text to each recipient in one request (`sms/batch`),
    /// up to 1,000 messages, charged once.
    ///
    /// ```no_run
    /// use exasms::sms::SmsBatch;
    ///
    /// # async fn run(client: exasms::Client) -> Result<(), exasms::Error> {
    /// let request = SmsBatch::new()
    ///     .message("+66812345678", "Parcel TH123 has shipped.")
    ///     .message("0898765432", "Parcel TH124 has shipped.")
    ///     .client_ref("shipping-2026-01-01");
    /// let sent = client.sms().batch(&request).await?;
    /// # Ok(())
    /// # }
    /// ```
    pub async fn batch(&self, request: &SmsBatch) -> Result<SendResult, Error> {
        let retry = Retry::with_client_ref(request.options.client_ref.as_deref());
        self.client
            .transport()
            .post(PATH_BATCH, request, retry)
            .await
    }

    /// The parts, price, and credit check of an [`SmsSend`] without sending
    /// it (`sms/estimate`). Nothing is charged or saved.
    ///
    /// ```no_run
    /// use exasms::sms::SmsSend;
    ///
    /// # async fn run(client: exasms::Client) -> Result<(), exasms::Error> {
    /// let request = SmsSend::new(["0812345678"], "สวัสดีครับ").client_ref("hello-1");
    /// let estimate = client.sms().estimate(&request).await?;
    /// if estimate.is_enough {
    ///     client.sms().send(&request).await?;
    /// }
    /// # Ok(())
    /// # }
    /// ```
    pub async fn estimate(&self, request: &SmsSend) -> Result<Estimate, Error> {
        let wire = EstimateWire {
            txt_body: Some(&request.body),
            jsa_to: Some(&request.to),
            jsa_message: None,
            txt_country: request.options.country.as_deref(),
            txt_sender_domestic: request.options.sender_domestic.as_deref(),
            txt_sender_international: request.options.sender_international.as_deref(),
            txt_category: request.options.category.as_ref(),
        };
        self.client
            .transport()
            .post(PATH_ESTIMATE, &wire, Retry::Safe)
            .await
    }

    /// The parts, price, and credit check of an [`SmsBatch`] without sending
    /// it (`sms/estimate`). Nothing is charged or saved.
    pub async fn estimate_batch(&self, request: &SmsBatch) -> Result<Estimate, Error> {
        let wire = EstimateWire {
            txt_body: None,
            jsa_to: None,
            jsa_message: Some(&request.messages),
            txt_country: request.options.country.as_deref(),
            txt_sender_domestic: request.options.sender_domestic.as_deref(),
            txt_sender_international: request.options.sender_international.as_deref(),
            txt_category: request.options.category.as_ref(),
        };
        self.client
            .transport()
            .post(PATH_ESTIMATE, &wire, Retry::Safe)
            .await
    }

    /// Whether a finished text is free of the words that SMS to Thai numbers
    /// may not have, and which ones it has (`sms/check_text`). Nothing is
    /// sent, charged, or saved. Sending such a text to a Thai number fails with
    /// [`ErrorCode::ContentBlocked`](crate::ErrorCode::ContentBlocked).
    ///
    /// A text that passes can still be refused, for example when it is written
    /// with look-alike letters, so keep checking the status of what you send.
    ///
    /// ```no_run
    /// # async fn run(client: exasms::Client) -> Result<(), exasms::Error> {
    /// let check = client.sms().check_text("Your order 1234 has shipped.").await?;
    /// if !check.is_passed {
    ///     println!("Change these words first: {}", check.blocked_words.join(", "));
    /// }
    /// # Ok(())
    /// # }
    /// ```
    pub async fn check_text(&self, text: &str) -> Result<TextCheck, Error> {
        let request = TextCheckRequest { txt_body: text };
        self.client
            .transport()
            .post(PATH_CHECK_TEXT, &request, Retry::Safe)
            .await
    }

    /// Every word that SMS to Thai numbers may not have right now
    /// (`sms/blocked_words`).
    ///
    /// The list changes: when you keep a copy, read it again about once an
    /// hour. To check a text, use [`Sms::check_text`], which also finds words
    /// that are spaced out or split by symbols.
    ///
    /// ```no_run
    /// # async fn run(client: exasms::Client) -> Result<(), exasms::Error> {
    /// let words = client.sms().blocked_words().await?;
    /// println!("{} blocked words", words.len());
    /// # Ok(())
    /// # }
    /// ```
    pub async fn blocked_words(&self) -> Result<Vec<String>, Error> {
        let list: BlockedWordList = self
            .client
            .transport()
            .post(PATH_BLOCKED_WORDS, &BlockedWordsRequest {}, Retry::Safe)
            .await?;
        Ok(list.words)
    }
}

#[derive(Serialize)]
pub(crate) struct BlockedWordsRequest {}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct BlockedWordList {
    #[serde(rename = "jsa_word", deserialize_with = "serde_util::list")]
    pub(crate) words: Vec<String>,
}

#[derive(Serialize)]
pub(crate) struct TextCheckRequest<'a> {
    pub(crate) txt_body: &'a str,
}

/// The answer of [`Sms::check_text`].
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
#[non_exhaustive]
pub struct TextCheck {
    /// `is_passed`: no blocked word was found.
    pub is_passed: bool,
    /// `jsa_blocked_word`: the blocked words found, each once; empty when the
    /// text passed.
    #[serde(rename = "jsa_blocked_word", deserialize_with = "serde_util::list")]
    pub blocked_words: Vec<String>,
}

/// Settings that [`SmsSend`] and [`SmsBatch`] share.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub(crate) struct SmsOptions {
    #[serde(rename = "txt_country", skip_serializing_if = "Option::is_none")]
    pub(crate) country: Option<String>,
    #[serde(
        rename = "txt_sender_domestic",
        skip_serializing_if = "Option::is_none"
    )]
    pub(crate) sender_domestic: Option<String>,
    #[serde(
        rename = "txt_sender_international",
        skip_serializing_if = "Option::is_none"
    )]
    pub(crate) sender_international: Option<String>,
    #[serde(rename = "txt_category", skip_serializing_if = "Option::is_none")]
    pub(crate) category: Option<Category>,
    #[serde(rename = "int_schedule_stamp", skip_serializing_if = "Option::is_none")]
    pub(crate) schedule_at: Option<i64>,
    #[serde(rename = "txt_client_ref", skip_serializing_if = "Option::is_none")]
    pub(crate) client_ref: Option<String>,
}

macro_rules! sms_options {
    ($name:ident) => {
        impl $name {
            /// The country (ISO 3166-1 alpha-2, for example `TH`) of numbers
            /// written without `+`. Without it, the organization's country is
            /// used.
            pub fn country(mut self, country: impl Into<String>) -> $name {
                self.options.country = Some(country.into());
                self
            }

            /// The approved sender name for Thai numbers. Without it, the
            /// organization's default is used.
            pub fn sender_domestic(mut self, name: impl Into<String>) -> $name {
                self.options.sender_domestic = Some(name.into());
                self
            }

            /// The approved sender name for numbers outside Thailand. Without
            /// it, the organization's default is used.
            pub fn sender_international(mut self, name: impl Into<String>) -> $name {
                self.options.sender_international = Some(name.into());
                self
            }

            /// Transactional (the default) or promotional content.
            pub fn category(mut self, category: crate::types::Category) -> $name {
                self.options.category = Some(category);
                self
            }

            /// Send at this Unix time (seconds, UTC) instead of now. The
            /// credit is taken now; cancel with
            /// [`Campaigns::cancel`](crate::campaign::Campaigns::cancel)
            /// before that time.
            pub fn schedule_at(mut self, unix_seconds: i64) -> $name {
                self.options.schedule_at = Some(unix_seconds);
                self
            }

            /// Your unique reference for this request, for example an order
            /// number (at most 100 characters). Sending the same reference
            /// again with the same key returns the first result with
            /// `is_replay: true` instead of sending and charging again, which
            /// also lets this crate retry the request safely.
            pub fn client_ref(mut self, client_ref: impl Into<String>) -> $name {
                self.options.client_ref = Some(client_ref.into());
                self
            }
        }
    };
}

/// One text to one or more recipients, for [`Sms::send`] and [`Sms::estimate`].
///
/// Numbers may be E.164 (`+66812345678`) or national (`0812345678`), with
/// spaces or dashes. One request takes up to 1,000 numbers by default.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SmsSend {
    #[serde(rename = "jsa_to")]
    to: Vec<String>,
    #[serde(rename = "txt_body")]
    body: String,
    #[serde(flatten)]
    options: SmsOptions,
}

impl SmsSend {
    /// A text to the given numbers.
    pub fn new<I, S>(to: I, body: impl Into<String>) -> SmsSend
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        SmsSend {
            to: to.into_iter().map(Into::into).collect(),
            body: body.into(),
            options: SmsOptions::default(),
        }
    }

    /// Adds a recipient.
    pub fn to(mut self, number: impl Into<String>) -> SmsSend {
        self.to.push(number.into());
        self
    }
}

sms_options!(SmsSend);

/// One message of an [`SmsBatch`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct BatchMessage {
    pub(crate) txt_to: String,
    pub(crate) txt_body: String,
}

/// A different text for each recipient, for [`Sms::batch`] and
/// [`Sms::estimate_batch`].
///
/// One request takes up to 1,000 messages and one message per number. The
/// text is sent as given, without placeholders. In the result, `index` is the
/// position of the message in this batch, starting at 0.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct SmsBatch {
    #[serde(rename = "jsa_message")]
    messages: Vec<BatchMessage>,
    #[serde(flatten)]
    options: SmsOptions,
}

impl SmsBatch {
    /// An empty batch.
    pub fn new() -> SmsBatch {
        SmsBatch::default()
    }

    /// Adds a message.
    pub fn message(mut self, to: impl Into<String>, body: impl Into<String>) -> SmsBatch {
        self.messages.push(BatchMessage {
            txt_to: to.into(),
            txt_body: body.into(),
        });
        self
    }

    /// Adds messages from `(to, body)` pairs.
    pub fn messages<I, T, B>(mut self, messages: I) -> SmsBatch
    where
        I: IntoIterator<Item = (T, B)>,
        T: Into<String>,
        B: Into<String>,
    {
        self.messages
            .extend(messages.into_iter().map(|(to, body)| BatchMessage {
                txt_to: to.into(),
                txt_body: body.into(),
            }));
        self
    }

    /// How many messages the batch has.
    pub fn len(&self) -> usize {
        self.messages.len()
    }

    /// Whether the batch has no messages.
    pub fn is_empty(&self) -> bool {
        self.messages.is_empty()
    }
}

sms_options!(SmsBatch);

/// The `sms/estimate` body: the fields of `sms/send` or `sms/batch` that
/// affect the price.
#[derive(Serialize)]
pub(crate) struct EstimateWire<'a> {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) txt_body: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) jsa_to: Option<&'a [String]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) jsa_message: Option<&'a [BatchMessage]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) txt_country: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) txt_sender_domestic: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) txt_sender_international: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) txt_category: Option<&'a Category>,
}

/// The result of sending SMS or voice messages. One request is one campaign.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
#[non_exhaustive]
pub struct SendResult {
    /// `txt_campaign_uid`: use it to check the status or cancel.
    #[serde(rename = "txt_campaign_uid")]
    pub campaign_uid: String,
    /// `txt_channel`.
    #[serde(rename = "txt_channel")]
    pub channel: Channel,
    /// `txt_campaign_state`.
    #[serde(rename = "txt_campaign_state")]
    pub campaign_state: CampaignState,
    /// `int_schedule_stamp`: the scheduled Unix time, or `None` to send now.
    #[serde(rename = "int_schedule_stamp", with = "serde_util::stamp")]
    pub schedule_stamp: Option<i64>,
    /// `int_recipient`: how many recipients were accepted.
    #[serde(rename = "int_recipient")]
    pub recipient: i64,
    /// `int_part`: SMS parts in total (0 for voice).
    #[serde(rename = "int_part")]
    pub part: i64,
    /// `int_cost`: what was taken from the credit (voice: the amount held).
    #[serde(rename = "int_cost")]
    pub cost: Satang,
    /// `txt_client_ref`: the reference you sent.
    #[serde(rename = "txt_client_ref", with = "serde_util::text")]
    pub client_ref: Option<String>,
    /// `is_replay`: this is the result of an earlier request with the same
    /// `client_ref`; nothing was sent or charged again, and `skipped` is
    /// empty.
    #[serde(rename = "is_replay")]
    pub is_replay: bool,
    /// `is_test`: sent with a test key; nothing reaches a phone or uses credit.
    #[serde(rename = "is_test")]
    pub is_test: bool,
    /// `jsa_message`: one entry per recipient.
    #[serde(rename = "jsa_message", deserialize_with = "serde_util::list")]
    pub messages: Vec<SentMessage>,
    /// `jsa_skipped`: recipients that were not sent to and not charged.
    #[serde(rename = "jsa_skipped", deserialize_with = "serde_util::list")]
    pub skipped: Vec<Skipped>,
}

/// One message created by a send request.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
#[non_exhaustive]
pub struct SentMessage {
    /// `txt_uid`: keep it to match status and callbacks.
    #[serde(rename = "txt_uid")]
    pub uid: String,
    /// `txt_to`: the recipient in E.164.
    #[serde(rename = "txt_to")]
    pub to: String,
    /// `txt_sender`: the sender name, or the caller number of a voice message.
    #[serde(rename = "txt_sender")]
    pub sender: String,
    /// `txt_route_type`.
    #[serde(rename = "txt_route_type")]
    pub route_type: RouteType,
    /// `int_part`: SMS parts (0 for voice).
    #[serde(rename = "int_part")]
    pub part: i64,
    /// `int_cost`.
    #[serde(rename = "int_cost")]
    pub cost: Satang,
    /// `int_minute_hold`: voice only, the minutes held.
    #[serde(rename = "int_minute_hold")]
    pub minute_hold: i64,
    /// `txt_state`.
    #[serde(rename = "txt_state")]
    pub state: MessageState,
    /// `int_index`: `sms/batch` only, the position in the batch (from 0).
    #[serde(rename = "int_index", skip_serializing_if = "Option::is_none")]
    pub index: Option<i64>,
}

/// A recipient that was not sent to and not charged.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
#[non_exhaustive]
pub struct Skipped {
    /// `txt_to`: the number as you sent it, or in E.164 when it could be read.
    #[serde(rename = "txt_to")]
    pub to: String,
    /// `txt_reason`.
    #[serde(rename = "txt_reason")]
    pub reason: SkipReason,
    /// `int_index`: `sms/batch` only, the position in the batch (from 0).
    #[serde(rename = "int_index", skip_serializing_if = "Option::is_none")]
    pub index: Option<i64>,
}

/// The price of a request that was not sent.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
#[non_exhaustive]
pub struct Estimate {
    /// `txt_channel`.
    #[serde(rename = "txt_channel")]
    pub channel: Channel,
    /// `int_recipient`: recipients that would be sent to.
    #[serde(rename = "int_recipient")]
    pub recipient: i64,
    /// `int_part`: SMS parts in total.
    #[serde(rename = "int_part")]
    pub part: i64,
    /// `int_minute_hold`: voice only, the minutes that would be held.
    #[serde(rename = "int_minute_hold")]
    pub minute_hold: i64,
    /// `int_cost`: what would be taken from the credit.
    #[serde(rename = "int_cost")]
    pub cost: Satang,
    /// `int_balance`: the credit now.
    #[serde(rename = "int_balance")]
    pub balance: Satang,
    /// `is_enough`: whether the credit covers `cost`.
    #[serde(rename = "is_enough")]
    pub is_enough: bool,
    /// `jsa_route`: totals per route type, with the sender name that would be used.
    #[serde(rename = "jsa_route", deserialize_with = "serde_util::list")]
    pub routes: Vec<RouteEstimate>,
    /// `jsa_message`: one entry per recipient.
    #[serde(rename = "jsa_message", deserialize_with = "serde_util::list")]
    pub messages: Vec<MessageEstimate>,
    /// `jsa_skipped`: recipients that would be skipped.
    #[serde(rename = "jsa_skipped", deserialize_with = "serde_util::list")]
    pub skipped: Vec<Skipped>,
}

/// The totals of one route type in an [`Estimate`].
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
#[non_exhaustive]
pub struct RouteEstimate {
    /// `txt_route_type`.
    #[serde(rename = "txt_route_type")]
    pub route_type: RouteType,
    /// `txt_sender`: the sender name that would be used.
    #[serde(rename = "txt_sender")]
    pub sender: String,
    /// `int_recipient`.
    #[serde(rename = "int_recipient")]
    pub recipient: i64,
    /// `int_part`.
    #[serde(rename = "int_part")]
    pub part: i64,
    /// `int_cost`.
    #[serde(rename = "int_cost")]
    pub cost: Satang,
}

/// One recipient in an [`Estimate`].
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
#[non_exhaustive]
pub struct MessageEstimate {
    /// `int_index`: `sms/batch` form only, the position in the batch (from 0).
    #[serde(rename = "int_index", skip_serializing_if = "Option::is_none")]
    pub index: Option<i64>,
    /// `txt_to`: the recipient in E.164.
    #[serde(rename = "txt_to")]
    pub to: String,
    /// `txt_route_type`.
    #[serde(rename = "txt_route_type")]
    pub route_type: RouteType,
    /// `txt_encoding`: how the text would be encoded.
    #[serde(rename = "txt_encoding")]
    pub encoding: Encoding,
    /// `int_char`: characters in the text.
    #[serde(rename = "int_char")]
    pub chars: i64,
    /// `int_part`: SMS parts.
    #[serde(rename = "int_part")]
    pub part: i64,
    /// `int_minute_hold`: voice only, the minutes that would be held.
    #[serde(rename = "int_minute_hold")]
    pub minute_hold: i64,
    /// `int_price`: per part, or per minute for voice.
    #[serde(rename = "int_price")]
    pub price: Satang,
    /// `int_cost`.
    #[serde(rename = "int_cost")]
    pub cost: Satang,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn send_request_uses_the_wire_names() {
        let request = SmsSend::new(["0812345678"], "hi")
            .to("+6591234567")
            .country("TH")
            .client_ref("order-1");
        let json = serde_json::to_value(&request).unwrap();
        assert_eq!(
            json,
            serde_json::json!({"jsa_to": ["0812345678", "+6591234567"], "txt_body": "hi", "txt_country": "TH", "txt_client_ref": "order-1"})
        );
    }

    #[test]
    fn batch_request_uses_the_wire_names() {
        let request = SmsBatch::new()
            .message("0812345678", "a")
            .messages([("0898765432", "b")])
            .category(Category::Promotional);
        assert_eq!(request.len(), 2);
        let json = serde_json::to_value(&request).unwrap();
        assert_eq!(
            json,
            serde_json::json!({
                "jsa_message": [{"txt_to": "0812345678", "txt_body": "a"}, {"txt_to": "0898765432", "txt_body": "b"}],
                "txt_category": "promotional"
            })
        );
    }

    #[test]
    fn reads_a_send_result() {
        let result: SendResult = serde_json::from_value(serde_json::json!({
            "txt_campaign_uid": "CMP", "txt_channel": "sms", "txt_campaign_state": "sending", "int_schedule_stamp": 0,
            "int_recipient": 1, "int_part": 1, "int_cost": 35, "txt_client_ref": "", "is_replay": false, "is_test": true,
            "jsa_message": [{"txt_uid": "MSG", "txt_to": "+66812345678", "txt_sender": "ExaShop", "txt_route_type": "sms_domestic",
                "int_part": 1, "int_cost": 35, "int_minute_hold": 0, "txt_state": "queued"}],
            "jsa_skipped": [{"txt_to": "123", "txt_reason": "invalid"}],
            "a_field_from_the_future": 1
        }))
        .unwrap();
        assert_eq!(result.campaign_state, CampaignState::Sending);
        assert_eq!(result.schedule_stamp, None);
        assert_eq!(result.client_ref, None);
        assert_eq!(result.cost, Satang(35));
        assert_eq!(result.messages[0].state, MessageState::Queued);
        assert_eq!(result.messages[0].index, None);
        assert_eq!(result.skipped[0].reason, SkipReason::Invalid);
    }
}
