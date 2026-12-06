//! Campaigns. One send request is one campaign.

use serde::{Deserialize, Serialize};

use crate::Client;
use crate::error::Error;
use crate::money::Satang;
use crate::transport::Retry;

pub(crate) const PATH_CANCEL: &str = "campaign/cancel";

/// Campaign endpoints. Get it with [`Client::campaigns`].
#[derive(Debug, Clone, Copy)]
pub struct Campaigns<'a> {
    pub(crate) client: &'a Client,
}

impl Campaigns<'_> {
    /// Cancels a scheduled campaign that has not started sending
    /// (`campaign/cancel`). Its messages become `cancelled` and their cost
    /// goes back to the credit.
    ///
    /// A campaign that started sending gives
    /// [`ErrorCode::InvalidStateTransition`](crate::ErrorCode::InvalidStateTransition).
    /// This call is never retried, because a retry after a lost answer would
    /// report that error for a campaign that was in fact cancelled.
    ///
    /// ```no_run
    /// # async fn run(client: exasms::Client, campaign_uid: String) -> Result<(), exasms::Error> {
    /// let cancelled = client.campaigns().cancel(&campaign_uid).await?;
    /// println!("{} THB back", cancelled.refund);
    /// # Ok(())
    /// # }
    /// ```
    pub async fn cancel(&self, campaign_uid: &str) -> Result<Cancelled, Error> {
        let request = CancelRequest {
            txt_campaign_uid: campaign_uid,
        };
        self.client
            .transport()
            .post(PATH_CANCEL, &request, Retry::Never)
            .await
    }
}

#[derive(Serialize)]
pub(crate) struct CancelRequest<'a> {
    pub(crate) txt_campaign_uid: &'a str,
}

/// A cancelled campaign.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
#[non_exhaustive]
pub struct Cancelled {
    /// `txt_campaign_uid`.
    #[serde(rename = "txt_campaign_uid")]
    pub campaign_uid: String,
    /// `int_refund`: what went back to the credit.
    #[serde(rename = "int_refund")]
    pub refund: Satang,
}
