//! Errors.
//!
//! Decide what to do from [`ErrorCode`], never from the message text: the
//! text is an English explanation that ExaSMS may change.

use std::fmt;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// Everything that can go wrong in a call.
#[derive(Debug)]
#[non_exhaustive]
pub enum Error {
    /// The API answered with an error (`int_status` `0`).
    Api(ApiError),
    /// The request did not get an answer: no connection, a timeout, or an
    /// HTTP status other than 200.
    Transport(TransportError),
    /// The answer was not the JSON this crate expects.
    Decode(DecodeError),
    /// The client or a request is set up wrongly, for example an API key that
    /// does not start with `exk_live_` or `exk_test_`. Nothing was sent.
    Config(String),
}

impl Error {
    /// The API error code, when the API answered with an error.
    pub fn code(&self) -> Option<ErrorCode> {
        match self {
            Error::Api(e) => Some(e.code),
            _ => None,
        }
    }

    /// Whether the same request may succeed when sent again later: a network
    /// problem, a timeout, an HTTP 5xx or 429, `RateLimitExceeded`, or
    /// `SystemMaintenance`.
    ///
    /// Before you send a request that sends messages again, make sure it has
    /// a `client_ref`, or the recipients may get the message twice.
    pub fn is_retryable(&self) -> bool {
        match self {
            Error::Api(e) => e.code.is_retryable(),
            Error::Transport(e) => e.is_retryable(),
            Error::Decode(_) | Error::Config(_) => false,
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Api(e) => e.fmt(f),
            Error::Transport(e) => e.fmt(f),
            Error::Decode(e) => e.fmt(f),
            Error::Config(text) => write!(f, "exasms: {text}"),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Error::Transport(e) => Some(e),
            _ => None,
        }
    }
}

impl From<ApiError> for Error {
    fn from(e: ApiError) -> Error {
        Error::Api(e)
    }
}

/// An error answer of the API.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct ApiError {
    /// `int_error_code`. Decide with this.
    pub code: ErrorCode,
    /// `txt_error_name`, for example `InsufficientCredit`.
    pub name: String,
    /// `txt_message`: an English explanation that may change. Show or log it,
    /// but do not decide with it.
    pub message: String,
}

impl fmt::Display for ApiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "ExaSMS API error {} ({}): {}",
            self.code.code(),
            self.name,
            self.message
        )
    }
}

impl std::error::Error for ApiError {}

/// What kind of transport problem happened.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum TransportKind {
    /// Could not connect.
    Connect,
    /// No answer in time.
    Timeout,
    /// An HTTP status other than 200.
    Status(u16),
    /// Anything else, for example a connection that broke while reading.
    Other,
}

/// A request that did not get a usable HTTP answer.
#[derive(Debug)]
pub struct TransportError {
    kind: TransportKind,
    source: Option<Box<dyn std::error::Error + Send + Sync>>,
}

impl TransportError {
    #[cfg_attr(not(feature = "client"), allow(dead_code))]
    pub(crate) fn new(
        kind: TransportKind,
        source: Option<Box<dyn std::error::Error + Send + Sync>>,
    ) -> TransportError {
        TransportError { kind, source }
    }

    /// What happened.
    pub fn kind(&self) -> TransportKind {
        self.kind
    }

    /// Whether there was no answer in time.
    pub fn is_timeout(&self) -> bool {
        self.kind == TransportKind::Timeout
    }

    /// The HTTP status, when the server answered with a status other than 200.
    pub fn status(&self) -> Option<u16> {
        match self.kind {
            TransportKind::Status(code) => Some(code),
            _ => None,
        }
    }

    /// Whether sending the request again may work.
    pub fn is_retryable(&self) -> bool {
        match self.kind {
            TransportKind::Connect | TransportKind::Timeout | TransportKind::Other => true,
            TransportKind::Status(code) => code == 429 || (500..600).contains(&code),
        }
    }
}

impl fmt::Display for TransportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.kind {
            TransportKind::Connect => f.write_str("exasms: could not connect to the ExaSMS API"),
            TransportKind::Timeout => f.write_str("exasms: the ExaSMS API did not answer in time"),
            TransportKind::Status(code) => {
                write!(f, "exasms: the ExaSMS API answered with HTTP {code}")
            }
            TransportKind::Other => f.write_str("exasms: the request to the ExaSMS API failed"),
        }
    }
}

impl std::error::Error for TransportError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        self.source
            .as_deref()
            .map(|e| e as &(dyn std::error::Error + 'static))
    }
}

/// JSON that does not have the expected shape.
///
/// The text names the position and the kind of problem, but never the values
/// in the JSON, so it is safe to log.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodeError {
    message: String,
}

impl DecodeError {
    pub(crate) fn new(message: impl Into<String>) -> DecodeError {
        DecodeError {
            message: message.into(),
        }
    }

    /// From a serde_json error, without the values it may quote.
    pub(crate) fn from_json(what: &str, e: &serde_json::Error) -> DecodeError {
        let kind = match e.classify() {
            serde_json::error::Category::Io => "could not be read",
            serde_json::error::Category::Syntax => "is not valid JSON",
            serde_json::error::Category::Data => "has a value of the wrong type or a missing field",
            serde_json::error::Category::Eof => "ended too early",
        };
        DecodeError::new(format!(
            "{what} {kind} (line {}, column {})",
            e.line(),
            e.column()
        ))
    }
}

impl fmt::Display for DecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "exasms: {}", self.message)
    }
}

impl std::error::Error for DecodeError {}

macro_rules! error_codes {
    ($($(#[$doc:meta])* $name:ident = $code:literal,)*) => {
        /// An API error code (`int_error_code`).
        ///
        /// A code this version of the crate does not know is
        /// [`ErrorCode::Other`]. The table is the "Error code" section of the
        /// API documentation.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        #[non_exhaustive]
        pub enum ErrorCode {
            $($(#[$doc])* $name,)*
            /// A code this version of the crate does not know.
            Other(i64),
        }

        impl ErrorCode {
            /// The code for a number.
            pub fn from_code(code: i64) -> ErrorCode {
                match code {
                    $($code => ErrorCode::$name,)*
                    other => ErrorCode::Other(other),
                }
            }

            /// The number (`int_error_code`).
            pub fn code(self) -> i64 {
                match self {
                    $(ErrorCode::$name => $code,)*
                    ErrorCode::Other(code) => code,
                }
            }

            /// The name (`txt_error_name`), or `None` for [`ErrorCode::Other`].
            pub fn name(self) -> Option<&'static str> {
                match self {
                    $(ErrorCode::$name => Some(stringify!($name)),)*
                    ErrorCode::Other(_) => None,
                }
            }

            #[cfg(test)]
            pub(crate) const KNOWN: &'static [ErrorCode] = &[$(ErrorCode::$name,)*];
        }
    };
}

error_codes! {
    /// No error.
    Success = 0,
    /// An error without a more exact code.
    UnknownError = 1,
    /// ExaSMS is under maintenance. Try again later.
    SystemMaintenance = 2,
    /// The thing asked for does not exist, for example an unknown campaign.
    DataNotFound = 101,
    /// A value in the request is not valid.
    InvalidInput = 102,
    /// A required field is missing.
    MissingField = 103,
    /// The same thing already exists.
    DuplicateEntry = 104,
    /// A file is too large.
    FileTooLarge = 107,
    /// A file type is not supported.
    UnsupportedFileType = 108,
    /// No phone number in the request can be used.
    InvalidPhoneNumber = 109,
    /// More recipients than one request may have (1,000 by default).
    TooManyRecipients = 110,
    /// No API key in `Authorization: Bearer <key>`.
    AuthenticationRequired = 201,
    /// Not allowed.
    PermissionDenied = 202,
    /// The account is suspended.
    AccountSuspended = 203,
    /// The API key is wrong or revoked, the caller's IP address is not allowed
    /// for the key, or the organization is suspended.
    AuthenticationFailed = 204,
    /// A token is not valid or has expired.
    InvalidOrExpiredToken = 205,
    /// Too many requests for this key. Wait and try again.
    RateLimitExceeded = 206,
    /// ExaSMS could not reach its database.
    DatabaseConnectionError = 501,
    /// A database query of ExaSMS failed.
    DatabaseQueryError = 502,
    /// ExaSMS could not process the request.
    ServerProcessingError = 503,
    /// A server directory is missing.
    AppDirNotFound = 504,
    /// The request body is not valid JSON for this endpoint.
    JsonParseError = 505,
    /// A uid is not valid.
    UlidParseError = 506,
    /// A cookie is missing (not used by the public API).
    CookieNotFound = 600,
    /// A session is missing (not used by the public API).
    SessionNotFound = 601,
    /// A session could not start (not used by the public API).
    SessionInitializationFailed = 602,
    /// A business rule does not allow the request.
    BusinessLogicError = 901,
    /// Not enough credit. Nothing was sent; top up first.
    InsufficientCredit = 902,
    /// No approved sender name for a kind of recipient in the request, or the
    /// sender name given is not the organization's.
    SenderNotApproved = 903,
    /// The thing is in a state that does not allow this, for example
    /// cancelling a campaign that started sending.
    InvalidStateTransition = 904,
    /// The voice or language cannot be used.
    VoiceNotAvailable = 905,
    /// The text to a Thai number has blocked words. Nothing was sent;
    /// `Sms::check_text` lists them.
    ContentBlocked = 906,
}

impl ErrorCode {
    /// Whether the request may succeed later: `RateLimitExceeded` or
    /// `SystemMaintenance`.
    pub fn is_retryable(self) -> bool {
        matches!(
            self,
            ErrorCode::RateLimitExceeded | ErrorCode::SystemMaintenance
        )
    }
}

impl fmt::Display for ErrorCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.name() {
            Some(name) => write!(f, "{name} ({})", self.code()),
            None => write!(f, "{}", self.code()),
        }
    }
}

impl Serialize for ErrorCode {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_i64(self.code())
    }
}

impl<'de> Deserialize<'de> for ErrorCode {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<ErrorCode, D::Error> {
        i64::deserialize(deserializer).map(ErrorCode::from_code)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_round_trip() {
        for code in ErrorCode::KNOWN {
            assert_eq!(ErrorCode::from_code(code.code()), *code);
            assert!(code.name().is_some());
        }
        assert_eq!(ErrorCode::KNOWN.len(), 32);
        assert_eq!(ErrorCode::from_code(902), ErrorCode::InsufficientCredit);
        assert_eq!(
            ErrorCode::InsufficientCredit.name(),
            Some("InsufficientCredit")
        );
        assert_eq!(ErrorCode::from_code(999), ErrorCode::Other(999));
        assert_eq!(ErrorCode::Other(999).code(), 999);
        assert_eq!(ErrorCode::Other(999).name(), None);
    }

    #[test]
    fn only_rate_limit_and_maintenance_are_retryable() {
        let retryable: Vec<_> = ErrorCode::KNOWN
            .iter()
            .filter(|c| c.is_retryable())
            .collect();
        assert_eq!(
            retryable,
            [&ErrorCode::SystemMaintenance, &ErrorCode::RateLimitExceeded]
        );
    }

    #[test]
    fn transport_retry_rules() {
        let status = |code| TransportError::new(TransportKind::Status(code), None);
        assert!(status(502).is_retryable());
        assert!(status(429).is_retryable());
        assert!(!status(404).is_retryable());
        assert!(TransportError::new(TransportKind::Timeout, None).is_retryable());
        assert_eq!(status(503).status(), Some(503));
    }

    #[test]
    fn decode_error_never_quotes_values() {
        let e = serde_json::from_str::<i64>(r#""0812345678""#).unwrap_err();
        let text = DecodeError::from_json("The answer", &e).to_string();
        assert!(!text.contains("0812345678"), "{text}");
        assert!(text.contains("wrong type"));
    }
}
