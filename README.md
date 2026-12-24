# exasms-rust

Official Rust client for the [ExaSMS](https://app.exasms.com/developers/) public API: send SMS and voice messages, check delivery status, credit balance, and rates, and verify callbacks.

[![crates.io](https://img.shields.io/crates/v/exasms.svg)](https://crates.io/crates/exasms) [![docs.rs](https://docs.rs/exasms/badge.svg)](https://docs.rs/exasms)

- Covers every endpoint of ExaSMS API `v1` (spec `1.4.0`)
- Async, built on `reqwest` with `rustls` (needs a Tokio runtime)
- Money is always an integer number of satang (`Satang`), never a float
- Safe retries: sending is retried only when you set a `client_ref`, so a message is never sent or charged twice
- Callback signature verification that works without the HTTP client

ภาษาไทย: ดู [สรุปภาษาไทย](#ภาษาไทย) และ [คู่มือการใช้งาน](docs/guide.md)

## Install

```bash
cargo add exasms
cargo add tokio --features macros,rt-multi-thread
```

or in `Cargo.toml`:

```toml
[dependencies]
exasms = "0.3"
tokio = { version = "1", features = ["macros", "rt-multi-thread"] }
```

The API reference is on [docs.rs/exasms](https://docs.rs/exasms).

| Feature | Default | What it does |
| --- | --- | --- |
| `client` | yes | The HTTP client (`Client`). Turn it off when you only verify callbacks |
| `rustls` | yes | TLS with rustls |
| `native-tls` | no | TLS with the platform's library instead of rustls |

Callback verification only: `exasms = { version = "0.3", default-features = false }`. The `client` feature needs `rustls` or `native-tls`.

The minimum supported Rust version is 1.85.

## Quick start

Create an API key in the **API keys** page of the ExaSMS portal, and keep it in an environment variable, not in your code.

```bash
export EXASMS_API_KEY=exk_test_xxxxxxxx
```

```rust
use exasms::{Client, sms::SmsSend};

#[tokio::main]
async fn main() -> Result<(), exasms::Error> {
    let client = Client::from_env()?;

    let balance = client.credit().balance().await?;
    println!("Credit: {} THB", balance.balance); // 1500.00 THB

    let request = SmsSend::new(["0812345678"], "Your order 1234 has shipped.")
        .client_ref("order-1234");
    let sent = client.sms().send(&request).await?;
    println!("Campaign {} costs {} THB", sent.campaign_uid, sent.cost);
    for skipped in &sent.skipped {
        println!("Not sent to {}: {:?}", skipped.to, skipped.reason);
    }
    Ok(())
}
```

A key that starts with `exk_test_` is a **test key**: it checks everything like a real key, but sends nothing and charges nothing. Use it while you integrate, then switch to an `exk_live_` key.

## What you can do

| Method | Endpoint | Returns |
| --- | --- | --- |
| `client.sms().send(&SmsSend)` | `sms/send` | `SendResult` |
| `client.sms().batch(&SmsBatch)` | `sms/batch` | `SendResult` |
| `client.sms().estimate(&SmsSend)`, `estimate_batch(&SmsBatch)` | `sms/estimate` | `Estimate` |
| `client.sms().check_text(text)` | `sms/check_text` | `TextCheck` |
| `client.sms().blocked_words()` | `sms/blocked_words` | `Vec<String>` |
| `client.voice().send(&VoiceSend)` | `voice/send` | `SendResult` |
| `client.voice().estimate(&VoiceSend)` | `voice/estimate` | `Estimate` |
| `client.voice().voices(language)` | `voice/voices` | `Vec<Voice>` |
| `client.messages().status(&StatusQuery)` | `message/status` | `StatusPage` |
| `client.messages().list(&ListQuery)`, `pages(ListQuery)` | `message/list` | `MessagePage`, `Pager` |
| `client.campaigns().cancel(uid)` | `campaign/cancel` | `Cancelled` |
| `client.credit().balance()` | `credit/balance` | `Balance` |
| `client.credit().rates(country)` | `credit/rates` | `Rates` |
| `client.senders().list(route_type)` | `sender/list` | `Vec<Sender>` |
| `client.senders().is_set_by_system()` | `sender/list` | `bool` |
| `exasms::webhook::verify_event(secret, signature, body)` | callback to your URL | `webhook::Event` |

## Examples

**Different text for each recipient** (one request, up to 1,000 messages, charged once):

```rust
use exasms::sms::SmsBatch;

let request = SmsBatch::new()
    .message("+66812345678", "Parcel TH123 has shipped.")
    .message("0898765432", "Parcel TH124 has shipped.")
    .client_ref("shipping-2026-01-01");
let sent = client.sms().batch(&request).await?;
```

**Estimate before sending** (nothing is sent, charged, or saved):

```rust
let estimate = client.sms().estimate_batch(&request).await?;
if !estimate.is_enough {
    println!("Needs {} THB, has {} THB", estimate.cost, estimate.balance);
}
```

**Check a text for blocked words** (SMS to Thai numbers with these words fails with `ErrorCode::ContentBlocked`):

```rust
let check = client.sms().check_text("Your order 1234 has shipped.").await?;
if !check.is_passed {
    println!("Change these words first: {}", check.blocked_words.join(", "));
}
```

**Voice message**:

```rust
use exasms::voice::VoiceSend;

let request = VoiceSend::with_language(["0812345678"], "Your code is 1 2 3 4", "th-TH")
    .client_ref("call-1234");
let sent = client.voice().send(&request).await?;
```

**Message status**:

```rust
use exasms::message::StatusQuery;

let page = client.messages().status(&StatusQuery::campaign(&sent.campaign_uid)).await?;
for message in &page.messages {
    println!("{} {:?}", message.to, message.state);
}
```

**Errors**: decide by the code, never by the message text.

```rust
use exasms::{Error, ErrorCode};

match client.sms().send(&request).await {
    Ok(sent) => println!("sent: {}", sent.campaign_uid),
    Err(Error::Api(e)) if e.code == ErrorCode::InsufficientCredit => println!("Top up first"),
    Err(Error::Api(e)) if e.code == ErrorCode::SenderNotApproved => println!("No approved sender name"),
    Err(e) => return Err(e),
}
```

**Callbacks** (with axum; any framework works, you need the raw body and one header):

```rust
use axum::{body::Bytes, http::{HeaderMap, StatusCode}};
use exasms::webhook::{self, Event};

async fn exasms_callback(headers: HeaderMap, body: Bytes) -> StatusCode {
    let secret = std::env::var("EXASMS_CALLBACK_SECRET").unwrap_or_default();
    let signature = headers.get(webhook::SIGNATURE_HEADER).and_then(|v| v.to_str().ok()).unwrap_or("");
    match webhook::verify_event(&secret, signature, &body) {
        Ok(Event::MessageStatus(event)) => {
            // Match on event.message.uid or event.message.client_ref; skip a repeated event.delivery_uid
            println!("{} is now {:?}", event.message.uid, event.message.state);
            StatusCode::NO_CONTENT
        }
        Ok(_) => StatusCode::NO_CONTENT,
        Err(_) => StatusCode::BAD_REQUEST,
    }
}
```

Runnable programs are in [examples/](examples/) (`cargo run --example send_sms`), and every step is in the [usage guide](docs/guide.md) (Thai).

## Good to know

- **Money** is `Satang` (`i64`, `100` = 1 THB). `Display` prints baht with two decimals.
- **Time** is Unix seconds (`i64`, UTC). A time that has not happened yet is `None`.
- **Phone numbers** may be E.164 (`+66812345678`) or national (`0812345678`) with `country("TH")`; without a country, the organization's country is used. Invalid, duplicate, and opted-out numbers do not fail the request: they are listed in `skipped` and not charged.
- **Retries**: by default a failed request is retried twice (network errors, timeouts, HTTP 5xx and 429, `RateLimitExceeded`, `SystemMaintenance`), waiting 0.5 s and then 1 s. Cancelling a campaign is never retried. A request that sends messages is retried only when it has a `client_ref`; the API then answers a repeat with the first result and `is_replay: true`. Change it with `Client::builder(key).max_retries(n)`.
- **Forward compatible**: ExaSMS adds only optional fields and new endpoints within `v1`. Every enum has an `Unknown` value and every error code an `Other` value, so a new value from the server does not break your build or your program.
- **Rate limit**: by default 120 requests per minute per key, and up to 1,000 recipients per request. Put many recipients in one request instead of one request each.

## Configuration

```rust
use std::time::Duration;

let client = exasms::Client::builder("exk_live_xxxxxxxx")
    .base_url("https://api.exasms.com/v1/")   // the default
    .timeout(Duration::from_secs(30))         // the default
    .max_retries(2)                           // the default; 0 turns retries off
    .retry_delay(Duration::from_millis(500))  // the default; doubles per retry, at most 8 s
    .user_agent("my-shop/2.1")                // added after exasms-rust/<version>
    .build()?;
```

`Client::from_env()` reads `EXASMS_API_KEY` and, when set, `EXASMS_BASE_URL`. `http_client(reqwest::Client)` lets you bring your own client, for example with a proxy. A `Client` is cheap to clone and safe to share between tasks; create one and reuse it.

## Versions

The crate follows SemVer on its own. `exasms::API_VERSION` is the version of the ExaSMS API spec it was built against. See [CHANGELOG.md](CHANGELOG.md).

## Security

- Never put an API key in a mobile app, a web page, or a repository. If a key leaks, revoke it in the portal and create a new one.
- Always verify the callback signature before you trust the body.
- The crate never logs your key, callback secret, phone numbers, or message text. `Debug` of a `Client` shows only `exk_live_…` or `exk_test_…`.

Report a security problem privately to ExaSMS instead of opening a public issue.

## ภาษาไทย

`exasms` คือ Rust library อย่างเป็นทางการสำหรับเชื่อมระบบของคุณกับ ExaSMS public API (`/api/v1/`) ใช้ส่ง SMS และข้อความเสียง ดูสถานะข้อความ ดูเครดิตคงเหลือและราคา และตรวจลายเซ็นของ callback

- **ติดตั้ง:** `cargo add exasms` จาก [crates.io](https://crates.io/crates/exasms) ตามหัวข้อ [Install](#install) เอกสาร API อยู่ที่ [docs.rs/exasms](https://docs.rs/exasms)
- เงินเป็นสตางค์แบบจำนวนเต็มเสมอ (`Satang`, `100` = 1 บาท)
- ใส่ `client_ref` ทุกครั้งที่ส่งข้อความ SDK จะ retry ให้อย่างปลอดภัยโดยไม่ส่งและไม่ตัดเครดิตซ้ำ
- ใช้ key ทดสอบ (`exk_test_`) ระหว่างพัฒนา ไม่มีการส่งจริงและไม่ตัดเครดิต

อ่านวิธีใช้งานทั้งหมดเป็นภาษาไทยได้ที่ [docs/guide.md](docs/guide.md) และเอกสาร API ฉบับเต็มที่ <https://app.exasms.com/developers/>

## License

[MIT](LICENSE)
