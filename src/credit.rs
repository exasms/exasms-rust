//! Credit: balance and rates.

use serde::{Deserialize, Serialize};

use crate::Client;
use crate::error::Error;
use crate::money::Satang;
use crate::serde_util;
use crate::transport::Retry;
use crate::types::RouteType;

pub(crate) const PATH_BALANCE: &str = "credit/balance";
pub(crate) const PATH_RATES: &str = "credit/rates";

/// Credit endpoints. Get it with [`Client::credit`].
#[derive(Debug, Clone, Copy)]
pub struct Credit<'a> {
    pub(crate) client: &'a Client,
}

impl Credit<'_> {
    /// The organization's credit balance (`credit/balance`).
    ///
    /// ```no_run
    /// # async fn run(client: exasms::Client) -> Result<(), exasms::Error> {
    /// let balance = client.credit().balance().await?;
    /// println!("{} THB ({} satang)", balance.balance, balance.balance.0);
    /// # Ok(())
    /// # }
    /// ```
    pub async fn balance(&self) -> Result<Balance, Error> {
        self.client
            .transport()
            .post(PATH_BALANCE, &BalanceRequest {}, Retry::Safe)
            .await
    }

    /// The organization's price package (`credit/rates`). With a country
    /// (ISO 3166-1 alpha-2, for example `SG`), only that country's own
    /// prices are listed in [`Rates::country_prices`].
    ///
    /// ```no_run
    /// # async fn run(client: exasms::Client) -> Result<(), exasms::Error> {
    /// let rates = client.credit().rates(None).await?;
    /// println!("{}: {} THB per SMS part to Thai numbers", rates.package_name, rates.sms_domestic);
    /// # Ok(())
    /// # }
    /// ```
    pub async fn rates(&self, country: Option<&str>) -> Result<Rates, Error> {
        let request = RatesRequest {
            txt_country: country,
        };
        self.client
            .transport()
            .post(PATH_RATES, &request, Retry::Safe)
            .await
    }
}

#[derive(Serialize)]
pub(crate) struct BalanceRequest {}

#[derive(Serialize)]
pub(crate) struct RatesRequest<'a> {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) txt_country: Option<&'a str>,
}

/// The credit balance.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
#[non_exhaustive]
pub struct Balance {
    /// `int_balance`: what the organization can spend.
    #[serde(rename = "int_balance")]
    pub balance: Satang,
}

/// The organization's price package. Prices are per SMS part, or per minute
/// for voice.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
#[non_exhaustive]
pub struct Rates {
    /// `txt_package_name`.
    #[serde(rename = "txt_package_name")]
    pub package_name: String,
    /// `int_price_sms_domestic`: per SMS part to a Thai number.
    #[serde(rename = "int_price_sms_domestic")]
    pub sms_domestic: Satang,
    /// `int_price_sms_international`: per SMS part to a number outside
    /// Thailand, unless the country has its own price.
    #[serde(rename = "int_price_sms_international")]
    pub sms_international: Satang,
    /// `int_price_voice`: per minute of a voice message, unless the country
    /// has its own price.
    #[serde(rename = "int_price_voice")]
    pub voice: Satang,
    /// `jsa_country_price`: countries with their own price.
    #[serde(rename = "jsa_country_price", deserialize_with = "serde_util::list")]
    pub country_prices: Vec<CountryPrice>,
}

/// A country's own price.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
#[non_exhaustive]
pub struct CountryPrice {
    /// `txt_country`: ISO 3166-1 alpha-2.
    #[serde(rename = "txt_country")]
    pub country: String,
    /// `txt_route_type`: `SmsInternational` or `Voice`.
    #[serde(rename = "txt_route_type")]
    pub route_type: RouteType,
    /// `int_price`: per SMS part or per minute.
    #[serde(rename = "int_price")]
    pub price: Satang,
}
