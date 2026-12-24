//! Values the API sends as text: states, channels, route types, and so on.
//!
//! Every enum here has an `Unknown` variant for a value this version of the
//! crate does not know yet, so a new value from ExaSMS does not break your
//! program. Do not create `Unknown` values yourself, and keep a `_ =>` arm
//! when you `match`.

use std::fmt;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

macro_rules! text_enum {
    (
        $(#[$meta:meta])*
        $name:ident {
            $($(#[$vdoc:meta])* $variant:ident = $text:literal,)*
        }
    ) => {
        $(#[$meta])*
        #[derive(Debug, Clone, PartialEq, Eq, Hash)]
        #[non_exhaustive]
        pub enum $name {
            $($(#[$vdoc])* $variant,)*
            /// A value this version of the crate does not know.
            Unknown(String),
        }

        impl $name {
            /// The text the API uses.
            pub fn as_str(&self) -> &str {
                match self {
                    $($name::$variant => $text,)*
                    $name::Unknown(text) => text,
                }
            }

            /// The value for the text the API uses.
            pub fn from_text(text: &str) -> $name {
                match text {
                    $($text => $name::$variant,)*
                    other => $name::Unknown(other.to_string()),
                }
            }

            #[cfg(test)]
            #[allow(dead_code)]
            pub(crate) const KNOWN: &'static [&'static str] = &[$($text,)*];
        }

        impl Default for $name {
            /// `Unknown` with no text: used only when the API leaves the field out.
            fn default() -> $name {
                $name::Unknown(String::new())
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(self.as_str())
            }
        }

        impl Serialize for $name {
            fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                serializer.serialize_str(self.as_str())
            }
        }

        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<$name, D::Error> {
                Ok($name::from_text(&String::deserialize(deserializer)?))
            }
        }
    };
}

text_enum! {
    /// The state of a message (`txt_state`).
    ///
    /// States only move forward, except that [`MessageState::Failed`] can
    /// still become [`MessageState::Delivered`] when the delivery report comes
    /// late.
    MessageState {
        /// Waiting to be sent, including a scheduled message.
        Queued = "queued",
        /// Being handed to the provider.
        Sending = "sending",
        /// The provider took it; waiting for the delivery report.
        Sent = "sent",
        /// Reached the recipient's phone (voice: the call was answered).
        Delivered = "delivered",
        /// Did not reach the recipient. Not refunded.
        Failed = "failed",
        /// The provider refused it before sending. Refunded.
        Rejected = "rejected",
        /// No delivery report in time. Not refunded.
        Expired = "expired",
        /// Cancelled before sending. Refunded.
        Cancelled = "cancelled",
    }
}

impl MessageState {
    /// Whether the result is not known yet: queued, sending, or sent.
    pub fn is_pending(&self) -> bool {
        matches!(
            self,
            MessageState::Queued | MessageState::Sending | MessageState::Sent
        )
    }

    /// Whether the cost of the message goes back to the credit: rejected or
    /// cancelled.
    pub fn is_refunded(&self) -> bool {
        matches!(self, MessageState::Rejected | MessageState::Cancelled)
    }
}

text_enum! {
    /// The state of a campaign (`txt_campaign_state`). One request is one campaign.
    CampaignState {
        /// Its messages are being created.
        Preparing = "preparing",
        /// Waiting for its scheduled time. It can still be cancelled.
        Scheduled = "scheduled",
        /// Sending.
        Sending = "sending",
        /// Every message was handed on.
        Done = "done",
        /// Cancelled before sending.
        Cancelled = "cancelled",
    }
}

text_enum! {
    /// How a message reaches the recipient (`txt_channel`).
    Channel {
        /// SMS.
        Sms = "sms",
        /// A voice call that reads the text.
        Voice = "voice",
    }
}

text_enum! {
    /// The kind of route of a message (`txt_route_type`). It decides the
    /// price and which sender names may be used.
    RouteType {
        /// SMS to a Thai number.
        SmsDomestic = "sms_domestic",
        /// SMS to a number outside Thailand.
        SmsInternational = "sms_international",
        /// A voice message.
        Voice = "voice",
    }
}

text_enum! {
    /// The kind of content of a message (`txt_category`).
    Category {
        /// A message a recipient expects, such as an order update or a code.
        Transactional = "transactional",
        /// Marketing.
        Promotional = "promotional",
    }
}

text_enum! {
    /// Where a message was sent from (`txt_source`).
    Source {
        /// The ExaSMS portal.
        Web = "web",
        /// The public API.
        Api = "api",
        /// ExaSMS itself.
        System = "system",
    }
}

text_enum! {
    /// Why a recipient was skipped (`txt_reason`). Skipped recipients are not
    /// charged.
    SkipReason {
        /// The number cannot be used.
        Invalid = "invalid",
        /// The number is in the request more than once.
        Duplicate = "duplicate",
        /// The recipient asked not to get messages.
        Optout = "optout",
        /// The text is empty (`sms/batch` only).
        Empty = "empty",
        /// The text is too long (`sms/batch` only).
        TooLong = "too_long",
        /// The text to a Thai number has blocked words (`sms/batch` only).
        BlockedWord = "blocked_word",
    }
}

text_enum! {
    /// How the text of an SMS is encoded (`txt_encoding`). It decides how many
    /// characters fit in one part.
    Encoding {
        /// GSM-7: 160 characters in one part, 153 per part when longer.
        Gsm7 = "gsm7",
        /// UCS-2, for Thai, emoji, and other characters: 70 characters in one
        /// part, 67 per part when longer.
        Ucs2 = "ucs2",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_and_unknown_text() {
        for text in MessageState::KNOWN {
            let state = MessageState::from_text(text);
            assert!(!matches!(state, MessageState::Unknown(_)), "{text}");
            assert_eq!(state.as_str(), *text);
        }
        let state: MessageState = serde_json::from_str(r#""bounced""#).unwrap();
        assert_eq!(state, MessageState::Unknown("bounced".into()));
        assert_eq!(serde_json::to_string(&state).unwrap(), r#""bounced""#);
        assert_eq!(
            serde_json::to_string(&RouteType::SmsDomestic).unwrap(),
            r#""sms_domestic""#
        );
        assert_eq!(SkipReason::from_text("too_long"), SkipReason::TooLong);
    }

    #[test]
    fn pending_and_refunded() {
        assert!(MessageState::Sent.is_pending());
        assert!(!MessageState::Failed.is_pending());
        assert!(MessageState::Cancelled.is_refunded());
        assert!(!MessageState::Failed.is_refunded());
        assert!(!MessageState::Expired.is_refunded());
    }
}
