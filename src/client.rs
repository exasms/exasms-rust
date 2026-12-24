//! The client and its settings.

use std::fmt;
use std::sync::Arc;
use std::time::Duration;

use reqwest::header::HeaderValue;

use crate::error::Error;
use crate::transport::Transport;

const LIVE_PREFIX: &str = "exk_live_";
const TEST_PREFIX: &str = "exk_test_";

/// A client of the ExaSMS public API.
///
/// Create one and reuse it: a `Client` is cheap to clone and can be shared
/// between tasks. It needs a Tokio runtime.
///
/// ```no_run
/// # async fn run() -> Result<(), exasms::Error> {
/// let client = exasms::Client::from_env()?;
/// let balance = client.credit().balance().await?;
/// println!("{} THB", balance.balance);
/// # Ok(())
/// # }
/// ```
#[derive(Clone)]
pub struct Client {
    transport: Arc<Transport>,
    is_test: bool,
}

impl Client {
    /// A client with the default settings.
    ///
    /// Fails with [`Error::Config`] when the key does not start with
    /// `exk_live_` or `exk_test_`.
    pub fn new(api_key: impl Into<String>) -> Result<Client, Error> {
        Client::builder(api_key).build()
    }

    /// A client with the key in the `EXASMS_API_KEY` environment variable,
    /// and the base URL in `EXASMS_BASE_URL` when it is set.
    pub fn from_env() -> Result<Client, Error> {
        let key = std::env::var("EXASMS_API_KEY").map_err(|_| {
            Error::Config("the EXASMS_API_KEY environment variable is not set".into())
        })?;
        let mut builder = Client::builder(key);
        if let Ok(url) = std::env::var("EXASMS_BASE_URL") {
            if !url.trim().is_empty() {
                builder = builder.base_url(url);
            }
        }
        builder.build()
    }

    /// A builder to change the settings.
    ///
    /// ```no_run
    /// use std::time::Duration;
    ///
    /// # fn run() -> Result<(), exasms::Error> {
    /// let client = exasms::Client::builder("exk_live_xxxxxxxx")
    ///     .timeout(Duration::from_secs(10))
    ///     .max_retries(3)
    ///     .user_agent("my-shop/2.1")
    ///     .build()?;
    /// # Ok(())
    /// # }
    /// ```
    pub fn builder(api_key: impl Into<String>) -> ClientBuilder {
        ClientBuilder::new(api_key.into())
    }

    /// Whether the key is a test key (`exk_test_`): nothing it sends reaches a
    /// phone or uses credit.
    pub fn is_test(&self) -> bool {
        self.is_test
    }

    /// The base URL, ending with `/`.
    pub fn base_url(&self) -> &str {
        &self.transport.base_url
    }

    /// SMS: send, send a batch, estimate, and check for blocked words.
    pub fn sms(&self) -> crate::sms::Sms<'_> {
        crate::sms::Sms { client: self }
    }

    /// Voice messages: send, estimate, and list the voices.
    pub fn voice(&self) -> crate::voice::Voices<'_> {
        crate::voice::Voices { client: self }
    }

    /// Messages: status and history.
    pub fn messages(&self) -> crate::message::Messages<'_> {
        crate::message::Messages { client: self }
    }

    /// Campaigns: cancel a scheduled one.
    pub fn campaigns(&self) -> crate::campaign::Campaigns<'_> {
        crate::campaign::Campaigns { client: self }
    }

    /// Credit: balance and rates.
    pub fn credit(&self) -> crate::credit::Credit<'_> {
        crate::credit::Credit { client: self }
    }

    /// Sender names the organization may use.
    pub fn senders(&self) -> crate::sender::Senders<'_> {
        crate::sender::Senders { client: self }
    }

    pub(crate) fn transport(&self) -> &Transport {
        &self.transport
    }
}

impl fmt::Debug for Client {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Client")
            .field(
                "api_key",
                &if self.is_test {
                    "exk_test_…"
                } else {
                    "exk_live_…"
                },
            )
            .field("base_url", &self.transport.base_url)
            .finish()
    }
}

/// Settings of a [`Client`]. Start with [`Client::builder`].
pub struct ClientBuilder {
    api_key: String,
    base_url: String,
    timeout: Duration,
    max_retries: u32,
    retry_delay: Duration,
    user_agent: Option<String>,
    http: Option<reqwest::Client>,
}

impl ClientBuilder {
    fn new(api_key: String) -> ClientBuilder {
        ClientBuilder {
            api_key,
            base_url: crate::DEFAULT_BASE_URL.to_string(),
            timeout: Duration::from_secs(30),
            max_retries: 2,
            retry_delay: Duration::from_millis(500),
            user_agent: None,
            http: None,
        }
    }

    /// The base URL of the API. The default is [`crate::DEFAULT_BASE_URL`];
    /// `https://app.exasms.com/api/v1/` works too.
    pub fn base_url(mut self, url: impl Into<String>) -> ClientBuilder {
        self.base_url = url.into();
        self
    }

    /// How long one attempt may take, from sending to reading the whole
    /// answer. The default is 30 seconds.
    pub fn timeout(mut self, timeout: Duration) -> ClientBuilder {
        self.timeout = timeout;
        self
    }

    /// How many times a failed call is sent again. The default is 2; `0`
    /// turns retries off.
    ///
    /// Only an error that may be temporary is retried: a network error, a
    /// timeout, an HTTP 5xx or 429, `RateLimitExceeded`, or
    /// `SystemMaintenance`. A request that sends messages is retried only when
    /// it has a `client_ref`, because then the API answers a repeat with the
    /// first result instead of sending again. Cancelling a campaign is never
    /// retried.
    pub fn max_retries(mut self, max_retries: u32) -> ClientBuilder {
        self.max_retries = max_retries;
        self
    }

    /// The wait before the first retry; it doubles for each later one, up to
    /// 8 seconds. The default is 500 milliseconds.
    pub fn retry_delay(mut self, delay: Duration) -> ClientBuilder {
        self.retry_delay = delay;
        self
    }

    /// Your application's name and version, sent after
    /// `exasms-rust/<version>` in the `User-Agent` header.
    pub fn user_agent(mut self, user_agent: impl Into<String>) -> ClientBuilder {
        self.user_agent = Some(user_agent.into());
        self
    }

    /// Your own `reqwest::Client`, for example with a proxy. The client must
    /// not follow redirects. [`ClientBuilder::timeout`] still applies to each
    /// attempt.
    pub fn http_client(mut self, http: reqwest::Client) -> ClientBuilder {
        self.http = Some(http);
        self
    }

    /// The client.
    ///
    /// Fails with [`Error::Config`] when the key does not start with
    /// `exk_live_` or `exk_test_`, or the base URL is not `http(s)://`.
    pub fn build(self) -> Result<Client, Error> {
        let key = self.api_key.trim();
        let is_test = key.starts_with(TEST_PREFIX);
        let prefix_ok = is_test || key.starts_with(LIVE_PREFIX);
        if !prefix_ok
            || key.len() <= LIVE_PREFIX.len()
            || !key.bytes().all(|b| b.is_ascii_graphic())
        {
            return Err(Error::Config(
                "the API key must start with exk_live_ or exk_test_".into(),
            ));
        }
        let mut authorization = HeaderValue::from_str(&format!("Bearer {key}")).map_err(|_| {
            Error::Config("the API key must start with exk_live_ or exk_test_".into())
        })?;
        authorization.set_sensitive(true);

        let mut base_url = self.base_url.trim().to_string();
        if !(base_url.starts_with("https://") || base_url.starts_with("http://")) {
            return Err(Error::Config(
                "the base URL must start with https://".into(),
            ));
        }
        if !base_url.ends_with('/') {
            base_url.push('/');
        }

        let mut user_agent = format!("exasms-rust/{}", env!("CARGO_PKG_VERSION"));
        if let Some(extra) = self
            .user_agent
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            user_agent.push(' ');
            user_agent.push_str(extra);
        }
        let user_agent = HeaderValue::from_str(&user_agent).map_err(|_| {
            Error::Config("the user agent has characters a header cannot hold".into())
        })?;

        let http = match self.http {
            Some(http) => http,
            None => reqwest::Client::builder()
                .connect_timeout(Duration::from_secs(10))
                .redirect(reqwest::redirect::Policy::none())
                .build()
                .map_err(|_| Error::Config("the HTTP client could not be created".into()))?,
        };

        Ok(Client {
            transport: Arc::new(Transport {
                http,
                base_url,
                authorization,
                user_agent,
                timeout: self.timeout,
                max_retries: self.max_retries,
                retry_delay: self.retry_delay,
            }),
            is_test,
        })
    }
}

impl fmt::Debug for ClientBuilder {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ClientBuilder")
            .field("base_url", &self.base_url)
            .field("timeout", &self.timeout)
            .field("max_retries", &self.max_retries)
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checks_the_key() {
        assert!(Client::new("exk_live_abc123").is_ok());
        assert!(Client::new("exk_test_abc123").unwrap().is_test());
        assert!(!Client::new(" exk_live_abc123 ").unwrap().is_test());
        for bad in ["", "exk_live_", "sk_live_abc", "exk_live_a b", "exk_live_ก"] {
            assert!(matches!(Client::new(bad), Err(Error::Config(_))), "{bad:?}");
        }
    }

    #[test]
    fn debug_hides_the_key() {
        let client = Client::new("exk_live_secret123").unwrap();
        let text = format!("{client:?} {:?}", Client::builder("exk_live_secret123"));
        assert!(!text.contains("secret123"), "{text}");
        assert!(text.contains("exk_live_…"));
    }

    #[test]
    fn base_url_ends_with_a_slash() {
        let client = Client::builder("exk_live_abc")
            .base_url("https://app.exasms.com/api/v1")
            .build()
            .unwrap();
        assert_eq!(client.base_url(), "https://app.exasms.com/api/v1/");
        assert_eq!(
            Client::new("exk_live_abc").unwrap().base_url(),
            crate::DEFAULT_BASE_URL
        );
        assert!(
            Client::builder("exk_live_abc")
                .base_url("ftp://x")
                .build()
                .is_err()
        );
    }
}
