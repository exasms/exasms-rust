//! Messages: status and history.

use serde::{Deserialize, Serialize};

use crate::Client;
use crate::error::Error;
use crate::money::Satang;
use crate::serde_util;
use crate::transport::Retry;
use crate::types::{Category, Channel, MessageState, RouteType, Source};

pub(crate) const PATH_STATUS: &str = "message/status";
pub(crate) const PATH_LIST: &str = "message/list";

/// The longest time range of [`ListQuery`]: 31 days.
pub const LIST_RANGE_MAX_SEC: i64 = 31 * 24 * 3600;

/// Message endpoints. Get it with [`Client::messages`].
#[derive(Debug, Clone, Copy)]
pub struct Messages<'a> {
    pub(crate) client: &'a Client,
}

impl Messages<'_> {
    /// Messages by uid, or the messages of a campaign, with their timeline
    /// (`message/status`).
    ///
    /// ```no_run
    /// use exasms::message::StatusQuery;
    ///
    /// # async fn run(client: exasms::Client, campaign_uid: String) -> Result<(), exasms::Error> {
    /// let page = client.messages().status(&StatusQuery::campaign(&campaign_uid)).await?;
    /// for message in &page.messages {
    ///     println!("{} {}", message.to, message.state);
    /// }
    /// # Ok(())
    /// # }
    /// ```
    pub async fn status(&self, query: &StatusQuery) -> Result<StatusPage, Error> {
        self.client
            .transport()
            .post(PATH_STATUS, query, Retry::Safe)
            .await
    }

    /// One page of every message of the organization in a time range,
    /// including messages sent from the portal, newest first
    /// (`message/list`).
    ///
    /// Fails with [`Error::Config`] before sending when the range is empty or
    /// longer than 31 days.
    pub async fn list(&self, query: &ListQuery) -> Result<MessagePage, Error> {
        query.check()?;
        self.client
            .transport()
            .post(PATH_LIST, query, Retry::Safe)
            .await
    }

    /// Every page of [`Messages::list`], one at a time, from the query's page.
    ///
    /// ```no_run
    /// use exasms::message::ListQuery;
    /// use exasms::types::MessageState;
    ///
    /// # async fn run(client: exasms::Client, from: i64, to: i64) -> Result<(), exasms::Error> {
    /// let mut pages = client.messages().pages(ListQuery::new(from, to).state(MessageState::Failed));
    /// while let Some(page) = pages.next().await? {
    ///     for message in &page.messages {
    ///         println!("{} {}", message.uid, message.error);
    ///     }
    /// }
    /// # Ok(())
    /// # }
    /// ```
    pub fn pages(&self, query: ListQuery) -> Pager {
        let next = query.page.unwrap_or(1).max(1);
        Pager {
            client: self.client.clone(),
            query,
            next: Some(next),
        }
    }
}

/// Which messages [`Messages::status`] returns.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct StatusQuery {
    #[serde(rename = "jsa_message_uid", skip_serializing_if = "Option::is_none")]
    message_uids: Option<Vec<String>>,
    #[serde(rename = "txt_campaign_uid", skip_serializing_if = "Option::is_none")]
    campaign_uid: Option<String>,
    #[serde(rename = "int_page", skip_serializing_if = "Option::is_none")]
    page: Option<i64>,
}

impl StatusQuery {
    /// These messages (uids from [`SentMessage::uid`](crate::sms::SentMessage::uid)).
    pub fn messages<I, S>(uids: I) -> StatusQuery
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        StatusQuery {
            message_uids: Some(uids.into_iter().map(Into::into).collect()),
            campaign_uid: None,
            page: None,
        }
    }

    /// The messages of a campaign.
    pub fn campaign(campaign_uid: impl Into<String>) -> StatusQuery {
        StatusQuery {
            message_uids: None,
            campaign_uid: Some(campaign_uid.into()),
            page: None,
        }
    }

    /// The page, from 1.
    pub fn page(mut self, page: i64) -> StatusQuery {
        self.page = Some(page);
        self
    }
}

/// Which messages [`Messages::list`] returns.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ListQuery {
    #[serde(rename = "int_from_stamp")]
    from: i64,
    #[serde(rename = "int_to_stamp")]
    to: i64,
    #[serde(rename = "txt_channel", skip_serializing_if = "Option::is_none")]
    channel: Option<Channel>,
    #[serde(rename = "txt_state", skip_serializing_if = "Option::is_none")]
    state: Option<MessageState>,
    #[serde(rename = "txt_source", skip_serializing_if = "Option::is_none")]
    source: Option<Source>,
    #[serde(rename = "int_page", skip_serializing_if = "Option::is_none")]
    page: Option<i64>,
}

impl ListQuery {
    /// Messages created from `from` up to, but not including, `to` (Unix
    /// seconds). The range may be at most 31 days.
    pub fn new(from: i64, to: i64) -> ListQuery {
        ListQuery {
            from,
            to,
            channel: None,
            state: None,
            source: None,
            page: None,
        }
    }

    /// Only this channel.
    pub fn channel(mut self, channel: Channel) -> ListQuery {
        self.channel = Some(channel);
        self
    }

    /// Only this state.
    pub fn state(mut self, state: MessageState) -> ListQuery {
        self.state = Some(state);
        self
    }

    /// Only messages sent from here.
    pub fn source(mut self, source: Source) -> ListQuery {
        self.source = Some(source);
        self
    }

    /// The page, from 1.
    pub fn page(mut self, page: i64) -> ListQuery {
        self.page = Some(page);
        self
    }

    fn check(&self) -> Result<(), Error> {
        if self.to <= self.from || self.to - self.from > LIST_RANGE_MAX_SEC {
            return Err(Error::Config(
                "the time range of message/list must be after `from` and at most 31 days long"
                    .into(),
            ));
        }
        Ok(())
    }
}

/// Goes through the pages of [`Messages::list`]. Get it with [`Messages::pages`].
#[derive(Debug, Clone)]
pub struct Pager {
    client: Client,
    query: ListQuery,
    next: Option<i64>,
}

impl Pager {
    /// The next page, or `None` after the last one.
    pub async fn next(&mut self) -> Result<Option<MessagePage>, Error> {
        let Some(page) = self.next else {
            return Ok(None);
        };
        let query = self.query.clone().page(page);
        let result = self.client.messages().list(&query).await?;
        self.next = if result.is_more { Some(page + 1) } else { None };
        Ok(Some(result))
    }
}

/// A page of [`Messages::status`].
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
#[non_exhaustive]
pub struct StatusPage {
    /// `jsa_message`, each with its timeline in `events`.
    #[serde(rename = "jsa_message", deserialize_with = "serde_util::list")]
    pub messages: Vec<Message>,
    /// `int_page`.
    #[serde(rename = "int_page")]
    pub page: i64,
    /// `is_more`: there is a next page.
    #[serde(rename = "is_more")]
    pub is_more: bool,
}

/// A page of [`Messages::list`].
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
#[non_exhaustive]
pub struct MessagePage {
    /// `jsa_message`, newest first.
    #[serde(rename = "jsa_message", deserialize_with = "serde_util::list")]
    pub messages: Vec<Message>,
    /// `int_page`.
    #[serde(rename = "int_page")]
    pub page: i64,
    /// `int_page_size`: messages per page.
    #[serde(rename = "int_page_size")]
    pub page_size: i64,
    /// `is_more`: there is a next page.
    #[serde(rename = "is_more")]
    pub is_more: bool,
}

/// One message: one recipient of a campaign.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
#[non_exhaustive]
pub struct Message {
    /// `txt_uid`.
    #[serde(rename = "txt_uid")]
    pub uid: String,
    /// `int_stamp`: when it was created (Unix seconds).
    #[serde(rename = "int_stamp")]
    pub stamp: i64,
    /// `txt_campaign_uid`.
    #[serde(rename = "txt_campaign_uid")]
    pub campaign_uid: String,
    /// `txt_channel`.
    #[serde(rename = "txt_channel")]
    pub channel: Channel,
    /// `txt_to`: the recipient in E.164.
    #[serde(rename = "txt_to")]
    pub to: String,
    /// `txt_country`: the recipient's country (ISO 3166-1 alpha-2).
    #[serde(rename = "txt_country")]
    pub country: String,
    /// `txt_sender`: the sender name, or the caller number of a voice message.
    #[serde(rename = "txt_sender")]
    pub sender: String,
    /// `txt_body`: the text sent to this recipient.
    #[serde(rename = "txt_body")]
    pub body: String,
    /// `txt_voice_code`: voice only.
    #[serde(rename = "txt_voice_code", with = "serde_util::text")]
    pub voice_code: Option<String>,
    /// `txt_voice_language`: voice only.
    #[serde(rename = "txt_voice_language", with = "serde_util::text")]
    pub voice_language: Option<String>,
    /// `txt_source`.
    #[serde(rename = "txt_source")]
    pub source: Source,
    /// `txt_category`.
    #[serde(rename = "txt_category")]
    pub category: Category,
    /// `txt_route_type`.
    #[serde(rename = "txt_route_type")]
    pub route_type: RouteType,
    /// `int_part`: SMS parts (0 for voice).
    #[serde(rename = "int_part")]
    pub part: i64,
    /// `int_price`: per part, or per minute for voice.
    #[serde(rename = "int_price")]
    pub price: Satang,
    /// `int_cost`: the charge (voice: the amount held until the call result is known).
    #[serde(rename = "int_cost")]
    pub cost: Satang,
    /// `txt_state`.
    #[serde(rename = "txt_state")]
    pub state: MessageState,
    /// `int_state_stamp`: when the state last changed.
    #[serde(rename = "int_state_stamp", with = "serde_util::stamp")]
    pub state_stamp: Option<i64>,
    /// `int_schedule_stamp`: the scheduled time.
    #[serde(rename = "int_schedule_stamp", with = "serde_util::stamp")]
    pub schedule_stamp: Option<i64>,
    /// `int_sent_stamp`: when the provider took it.
    #[serde(rename = "int_sent_stamp", with = "serde_util::stamp")]
    pub sent_stamp: Option<i64>,
    /// `int_done_stamp`: when the final result came.
    #[serde(rename = "int_done_stamp", with = "serde_util::stamp")]
    pub done_stamp: Option<i64>,
    /// `int_duration_sec`: voice only, seconds of talk after the call was answered.
    #[serde(rename = "int_duration_sec")]
    pub duration_sec: i64,
    /// `int_minute_hold`: voice only, the minutes held when it was sent.
    #[serde(rename = "int_minute_hold")]
    pub minute_hold: i64,
    /// `int_minute_billed`: voice only, the minutes charged.
    #[serde(rename = "int_minute_billed")]
    pub minute_billed: i64,
    /// `txt_error`: why it was not delivered, or empty.
    #[serde(rename = "txt_error")]
    pub error: String,
    /// `is_test`: sent with a test key.
    #[serde(rename = "is_test")]
    pub is_test: bool,
    /// `jsa_event`: the timeline, oldest first. Only from [`Messages::status`].
    #[serde(rename = "jsa_event", skip_serializing_if = "Option::is_none")]
    pub events: Option<Vec<MessageEvent>>,
}

/// One step in the timeline of a message.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
#[non_exhaustive]
pub struct MessageEvent {
    /// `int_stamp`: Unix seconds.
    #[serde(rename = "int_stamp")]
    pub stamp: i64,
    /// `txt_state`.
    #[serde(rename = "txt_state")]
    pub state: MessageState,
    /// `txt_error`: why, when it failed.
    #[serde(rename = "txt_error")]
    pub error: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn list_range_is_checked_before_sending() {
        assert!(ListQuery::new(100, 100).check().is_err());
        assert!(
            ListQuery::new(100, 100 + LIST_RANGE_MAX_SEC)
                .check()
                .is_ok()
        );
        assert!(
            ListQuery::new(100, 101 + LIST_RANGE_MAX_SEC)
                .check()
                .is_err()
        );
    }

    #[test]
    fn queries_use_the_wire_names() {
        let json = serde_json::to_value(StatusQuery::campaign("CMP").page(2)).unwrap();
        assert_eq!(
            json,
            serde_json::json!({"txt_campaign_uid": "CMP", "int_page": 2})
        );
        let json = serde_json::to_value(
            ListQuery::new(1, 2)
                .state(MessageState::Failed)
                .channel(Channel::Voice),
        )
        .unwrap();
        assert_eq!(
            json,
            serde_json::json!({"int_from_stamp": 1, "int_to_stamp": 2, "txt_channel": "voice", "txt_state": "failed"})
        );
    }
}
