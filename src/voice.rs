//! Voice messages: a call that reads the text to the recipient.

use serde::{Deserialize, Serialize};

use crate::Client;
use crate::error::Error;
use crate::serde_util;
use crate::sms::{Estimate, SendResult};
use crate::transport::Retry;

pub(crate) const PATH_SEND: &str = "voice/send";
pub(crate) const PATH_ESTIMATE: &str = "voice/estimate";
pub(crate) const PATH_VOICES: &str = "voice/voices";

/// Voice message endpoints. Get it with [`Client::voice`].
#[derive(Debug, Clone, Copy)]
pub struct Voices<'a> {
    pub(crate) client: &'a Client,
}

impl Voices<'_> {
    /// Calls the recipients and reads the text (`voice/send`).
    ///
    /// Minutes are charged per started minute after the call is answered. The
    /// most minutes a message may use (`minute_hold`) are held from the credit
    /// when it is sent, the call ends at that time, and what was not used goes
    /// back to the credit when the result is known. The request is retried
    /// after a temporary error only when it has a
    /// [`client_ref`](VoiceSend::client_ref).
    ///
    /// ```no_run
    /// use exasms::voice::VoiceSend;
    ///
    /// # async fn run(client: exasms::Client) -> Result<(), exasms::Error> {
    /// let request = VoiceSend::with_language(["0812345678"], "รหัสของคุณคือ 1 2 3 4", "th-TH").client_ref("call-1234");
    /// let sent = client.voice().send(&request).await?;
    /// # Ok(())
    /// # }
    /// ```
    pub async fn send(&self, request: &VoiceSend) -> Result<SendResult, Error> {
        let retry = Retry::with_client_ref(request.client_ref.as_deref());
        self.client
            .transport()
            .post(PATH_SEND, request, retry)
            .await
    }

    /// The minutes held, price, and credit check of a [`VoiceSend`] without
    /// sending it (`voice/estimate`). Nothing is charged or saved.
    pub async fn estimate(&self, request: &VoiceSend) -> Result<Estimate, Error> {
        self.client
            .transport()
            .post(PATH_ESTIMATE, request, Retry::Safe)
            .await
    }

    /// The voices that can be used (`voice/voices`), of one language (for
    /// example `th-TH`) or of all.
    ///
    /// ```no_run
    /// # async fn run(client: exasms::Client) -> Result<(), exasms::Error> {
    /// for voice in client.voice().voices(Some("th-TH")).await? {
    ///     println!("{} {} {}", voice.code, voice.language, voice.name);
    /// }
    /// # Ok(())
    /// # }
    /// ```
    pub async fn voices(&self, language: Option<&str>) -> Result<Vec<Voice>, Error> {
        let request = VoiceListRequest {
            txt_language: language,
        };
        let list: VoiceList = self
            .client
            .transport()
            .post(PATH_VOICES, &request, Retry::Safe)
            .await?;
        Ok(list.jsa_voice)
    }
}

/// A voice message, for [`Voices::send`] and [`Voices::estimate`].
///
/// Choose the voice by language or by voice code; the API needs one of the two.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct VoiceSend {
    #[serde(rename = "txt_voice_code", skip_serializing_if = "Option::is_none")]
    voice_code: Option<String>,
    #[serde(rename = "txt_voice_language", skip_serializing_if = "Option::is_none")]
    voice_language: Option<String>,
    #[serde(rename = "txt_body")]
    body: String,
    #[serde(rename = "jsa_to")]
    to: Vec<String>,
    #[serde(rename = "txt_country", skip_serializing_if = "Option::is_none")]
    country: Option<String>,
    #[serde(rename = "txt_caller", skip_serializing_if = "Option::is_none")]
    caller: Option<String>,
    #[serde(rename = "int_schedule_stamp", skip_serializing_if = "Option::is_none")]
    schedule_at: Option<i64>,
    #[serde(rename = "txt_client_ref", skip_serializing_if = "Option::is_none")]
    client_ref: Option<String>,
}

impl VoiceSend {
    fn new<I, S>(to: I, body: impl Into<String>) -> VoiceSend
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        VoiceSend {
            voice_code: None,
            voice_language: None,
            body: body.into(),
            to: to.into_iter().map(Into::into).collect(),
            country: None,
            caller: None,
            schedule_at: None,
            client_ref: None,
        }
    }

    /// A voice message in a language from [`Voices::voices`] (`Voice::language`,
    /// for example `th-TH`).
    pub fn with_language<I, S>(
        to: I,
        body: impl Into<String>,
        language: impl Into<String>,
    ) -> VoiceSend
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        VoiceSend {
            voice_language: Some(language.into()),
            ..VoiceSend::new(to, body)
        }
    }

    /// A voice message with a voice from [`Voices::voices`] (`Voice::code`).
    pub fn with_voice<I, S>(
        to: I,
        body: impl Into<String>,
        voice_code: impl Into<String>,
    ) -> VoiceSend
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        VoiceSend {
            voice_code: Some(voice_code.into()),
            ..VoiceSend::new(to, body)
        }
    }

    /// Adds a recipient.
    pub fn to(mut self, number: impl Into<String>) -> VoiceSend {
        self.to.push(number.into());
        self
    }

    /// The country (ISO 3166-1 alpha-2) of numbers written without `+`.
    /// Without it, the organization's country is used.
    pub fn country(mut self, country: impl Into<String>) -> VoiceSend {
        self.country = Some(country.into());
        self
    }

    /// The approved caller number. Without it, the organization's default is used.
    pub fn caller(mut self, caller: impl Into<String>) -> VoiceSend {
        self.caller = Some(caller.into());
        self
    }

    /// Call at this Unix time (seconds, UTC) instead of now.
    pub fn schedule_at(mut self, unix_seconds: i64) -> VoiceSend {
        self.schedule_at = Some(unix_seconds);
        self
    }

    /// Your unique reference for this request (at most 100 characters). See
    /// [`SmsSend::client_ref`](crate::sms::SmsSend::client_ref).
    pub fn client_ref(mut self, client_ref: impl Into<String>) -> VoiceSend {
        self.client_ref = Some(client_ref.into());
        self
    }
}

#[derive(Serialize)]
pub(crate) struct VoiceListRequest<'a> {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) txt_language: Option<&'a str>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct VoiceList {
    #[serde(deserialize_with = "serde_util::list")]
    pub(crate) jsa_voice: Vec<Voice>,
}

/// A voice that can read a voice message.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
#[non_exhaustive]
pub struct Voice {
    /// `txt_code`: for [`VoiceSend::with_voice`].
    #[serde(rename = "txt_code")]
    pub code: String,
    /// `txt_language`: for [`VoiceSend::with_language`], for example `th-TH`.
    #[serde(rename = "txt_language")]
    pub language: String,
    /// `txt_name`: a name to show.
    #[serde(rename = "txt_name")]
    pub name: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn needs_a_language_or_a_voice() {
        let json = serde_json::to_value(
            VoiceSend::with_language(["0812345678"], "hi", "th-TH").caller("021234567"),
        )
        .unwrap();
        assert_eq!(
            json,
            serde_json::json!({"txt_voice_language": "th-TH", "txt_body": "hi", "jsa_to": ["0812345678"], "txt_caller": "021234567"})
        );
        let json = serde_json::to_value(VoiceSend::with_voice(["0812345678"], "hi", "v1")).unwrap();
        assert_eq!(json["txt_voice_code"], "v1");
        assert!(json.get("txt_voice_language").is_none());
    }
}
