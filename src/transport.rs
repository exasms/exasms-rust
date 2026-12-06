//! Sends one API call: POST JSON, read the envelope, retry when it is safe.

use std::time::Duration;

use reqwest::header::{ACCEPT, AUTHORIZATION, CONTENT_TYPE, HeaderValue, USER_AGENT};
use serde::{Deserialize, Serialize, de::DeserializeOwned};

use crate::error::{ApiError, DecodeError, Error, ErrorCode, TransportError, TransportKind};

/// The longest wait between two attempts.
const RETRY_DELAY_MAX: Duration = Duration::from_secs(8);

/// Whether a call may be sent again after an error that may be temporary.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Retry {
    /// Sending it again cannot do anything twice: it reads, estimates, or sends
    /// with a `client_ref`.
    Safe,
    /// It may have done something already (sent messages without a
    /// `client_ref`, cancelled a campaign), so an error goes back to the caller.
    Never,
}

impl Retry {
    /// `Safe` when a request that sends messages has a `client_ref`.
    pub(crate) fn with_client_ref(client_ref: Option<&str>) -> Retry {
        if client_ref.is_some_and(|r| !r.trim().is_empty()) {
            Retry::Safe
        } else {
            Retry::Never
        }
    }
}

pub(crate) struct Transport {
    pub(crate) http: reqwest::Client,
    /// Ends with `/`.
    pub(crate) base_url: String,
    pub(crate) authorization: HeaderValue,
    pub(crate) user_agent: HeaderValue,
    pub(crate) timeout: Duration,
    pub(crate) max_retries: u32,
    pub(crate) retry_delay: Duration,
}

impl Transport {
    /// POSTs `body` to `<base url><path>` and returns `jso_data`.
    pub(crate) async fn post<Req, Res>(
        &self,
        path: &str,
        body: &Req,
        retry: Retry,
    ) -> Result<Res, Error>
    where
        Req: Serialize + ?Sized,
        Res: DeserializeOwned,
    {
        let bytes = serde_json::to_vec(body)
            .map_err(|_| Error::Config("the request could not be written as JSON".into()))?;
        let url = format!("{}{}", self.base_url, path);
        let mut attempt = 0;
        loop {
            match self.once(&url, &bytes).await {
                Err(e)
                    if retry == Retry::Safe && attempt < self.max_retries && e.is_retryable() =>
                {
                    tokio::time::sleep(self.delay(attempt)).await;
                    attempt += 1;
                }
                result => return result,
            }
        }
    }

    fn delay(&self, attempt: u32) -> Duration {
        self.retry_delay
            .saturating_mul(1 << attempt.min(16))
            .min(RETRY_DELAY_MAX)
    }

    async fn once<Res: DeserializeOwned>(&self, url: &str, bytes: &[u8]) -> Result<Res, Error> {
        let response = self
            .http
            .post(url)
            .timeout(self.timeout)
            .header(AUTHORIZATION, self.authorization.clone())
            .header(CONTENT_TYPE, HeaderValue::from_static("application/json"))
            .header(ACCEPT, HeaderValue::from_static("application/json"))
            .header(USER_AGENT, self.user_agent.clone())
            .body(bytes.to_vec())
            .send()
            .await
            .map_err(transport_error)?;
        let status = response.status().as_u16();
        if status != 200 {
            return Err(Error::Transport(TransportError::new(
                TransportKind::Status(status),
                None,
            )));
        }
        let body = response.bytes().await.map_err(transport_error)?;
        decode(&body)
    }
}

fn transport_error(e: reqwest::Error) -> Error {
    let kind = if e.is_timeout() {
        TransportKind::Timeout
    } else if e.is_connect() {
        TransportKind::Connect
    } else {
        TransportKind::Other
    };
    Error::Transport(TransportError::new(kind, Some(Box::new(e.without_url()))))
}

/// The response envelope: `int_status` `1` with `jso_data`, or `0` with the error.
#[derive(Deserialize)]
struct Envelope {
    int_status: i64,
    #[serde(default)]
    jso_data: Option<serde_json::Value>,
    #[serde(default)]
    int_error_code: Option<i64>,
    #[serde(default)]
    txt_error_name: Option<String>,
    #[serde(default)]
    txt_message: Option<String>,
}

/// Reads an envelope and returns its data, or the API error.
pub(crate) fn decode<Res: DeserializeOwned>(body: &[u8]) -> Result<Res, Error> {
    let envelope: Envelope = serde_json::from_slice(body)
        .map_err(|e| Error::Decode(DecodeError::from_json("The answer", &e)))?;
    if envelope.int_status == 1 {
        let data = envelope.jso_data.unwrap_or(serde_json::Value::Null);
        return serde_json::from_value(data)
            .map_err(|e| Error::Decode(DecodeError::from_json("The data of the answer", &e)));
    }
    let code = ErrorCode::from_code(
        envelope
            .int_error_code
            .unwrap_or(ErrorCode::UnknownError.code()),
    );
    Err(Error::Api(ApiError {
        code,
        name: envelope
            .txt_error_name
            .or_else(|| code.name().map(str::to_string))
            .unwrap_or_default(),
        message: envelope.txt_message.unwrap_or_default(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Deserialize, PartialEq)]
    struct Data {
        int_balance: i64,
    }

    #[test]
    fn reads_data_and_errors() {
        let data: Data = decode(br#"{"int_status":1,"jso_data":{"int_balance":150000}}"#).unwrap();
        assert_eq!(
            data,
            Data {
                int_balance: 150_000
            }
        );

        let e = decode::<Data>(
            br#"{"int_status":0,"int_error_code":902,"txt_error_name":"InsufficientCredit","txt_message":"Top up first."}"#,
        )
        .unwrap_err();
        let Error::Api(api) = e else { panic!("{e:?}") };
        assert_eq!(api.code, ErrorCode::InsufficientCredit);
        assert_eq!(api.name, "InsufficientCredit");
        assert_eq!(api.message, "Top up first.");

        let e = decode::<Data>(br#"{"int_status":0}"#).unwrap_err();
        assert_eq!(e.code(), Some(ErrorCode::UnknownError));
        assert!(matches!(decode::<Data>(b"<html>"), Err(Error::Decode(_))));
        assert!(matches!(
            decode::<Data>(br#"{"int_status":1,"jso_data":{}}"#),
            Err(Error::Decode(_))
        ));
    }

    #[test]
    fn retry_needs_a_client_ref() {
        assert_eq!(Retry::with_client_ref(Some("order-1")), Retry::Safe);
        assert_eq!(Retry::with_client_ref(Some("  ")), Retry::Never);
        assert_eq!(Retry::with_client_ref(None), Retry::Never);
    }
}
