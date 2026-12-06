//! Sender names.

use serde::{Deserialize, Serialize};

use crate::Client;
use crate::error::Error;
use crate::serde_util;
use crate::transport::Retry;
use crate::types::RouteType;

pub(crate) const PATH_LIST: &str = "sender/list";

/// Sender name endpoints. Get it with [`Client::senders`].
#[derive(Debug, Clone, Copy)]
pub struct Senders<'a> {
    pub(crate) client: &'a Client,
}

impl Senders<'_> {
    /// The approved sender names of the organization (`sender/list`), of one
    /// route type or of all.
    ///
    /// ```no_run
    /// use exasms::types::RouteType;
    ///
    /// # async fn run(client: exasms::Client) -> Result<(), exasms::Error> {
    /// for sender in client.senders().list(Some(RouteType::SmsDomestic)).await? {
    ///     println!("{} (default: {})", sender.name, sender.is_default);
    /// }
    /// # Ok(())
    /// # }
    /// ```
    pub async fn list(&self, route_type: Option<RouteType>) -> Result<Vec<Sender>, Error> {
        let request = SenderListRequest {
            txt_route_type: route_type,
        };
        let list: SenderList = self
            .client
            .transport()
            .post(PATH_LIST, &request, Retry::Safe)
            .await?;
        Ok(list.jsa_sender)
    }
}

#[derive(Serialize)]
pub(crate) struct SenderListRequest {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) txt_route_type: Option<RouteType>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct SenderList {
    #[serde(deserialize_with = "serde_util::list")]
    pub(crate) jsa_sender: Vec<Sender>,
}

/// An approved sender name.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
#[non_exhaustive]
pub struct Sender {
    /// `txt_route_type`: the kind of recipient it is for.
    #[serde(rename = "txt_route_type")]
    pub route_type: RouteType,
    /// `txt_name`: the name, or the caller number of voice messages.
    #[serde(rename = "txt_name")]
    pub name: String,
    /// `is_default`: used when a request does not name a sender.
    #[serde(rename = "is_default")]
    pub is_default: bool,
}
