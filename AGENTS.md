# AGENTS.md

แนวทางสำหรับ AI coding agent และนักพัฒนาที่ทำงานใน `exasms-rust` ซึ่งเป็น crate `exasms`: Rust client อย่างเป็นทางการของ ExaSMS public API (`/api/v1/*`) [README.md](README.md) คือภาพรวมสำหรับผู้ใช้ และ [docs/guide.md](docs/guide.md) คือคู่มือการใช้งาน

ไฟล์นี้เขียนเป็นภาษาไทย เพราะทีมพัฒนาหลักเป็นคนไทย แต่ชื่อในโค้ด ชื่อ type และชื่อฟิลด์เป็นภาษาอังกฤษ ส่วน rustdoc, README และ CHANGELOG เขียนเป็นภาษาอังกฤษ เพราะลูกค้าทั่วโลกอ่าน

> **สถานะ: ระยะ 1–4 เสร็จแล้ว อยู่บน crates.io ตั้งแต่ `0.1.3` (2026-12-08)** ดู [แผน](#plan) เมื่อส่วนไหนเสร็จ ให้ทำเครื่องหมายในแผน และอัปเดต README, คู่มือ และ CHANGELOG ใน change เดียวกัน

## ความสัมพันธ์กับระบบ ExaSMS

- ตัวระบบ (user-api, admin-api และแอป) อยู่ใน monorepo ส่วนตัว `exasms/workspace` repo นี้เป็น repo สาธารณะแยกต่างหาก และ**ห้ามพึ่งโค้ดใน monorepo** (crate ภายในทุกตัวตั้ง `publish = false`)
- **แหล่งความจริงคือสเปก OpenAPI** ที่ server สร้างจากโค้ด: `GET https://api.exasms.com/v1/openapi.json` (เวอร์ชันของสเปกอยู่ที่ `info.version` ตอนวางแผนคือ `1.2.0`) สำเนาที่ crate นี้รองรับเก็บไว้ที่ `tests/fixtures/openapi-<version>.json`
- SDK ครอบคลุมเฉพาะสัญญาสาธารณะ: endpoint ใต้ `/api/v1/` และ callback ที่ส่งไปยัง URL ของลูกค้า ห้ามเรียก endpoint ของ portal (session cookie), `/hook/*` หรือ admin-api
- กติกาของ v1 ฝั่ง server: เพิ่มได้เฉพาะ endpoint ใหม่และฟิลด์ที่ไม่บังคับ การเปลี่ยนแบบเข้ากันไม่ได้จะไปอยู่ที่ `/api/v2/` SDK ต้องไม่พังเมื่อ server เพิ่มฟิลด์หรือค่าใหม่

## คำสั่ง

```bash
cargo fmt --all --check
RUSTFLAGS="-D warnings" cargo clippy --all-targets
RUSTFLAGS="-D warnings" cargo clippy --all-targets --no-default-features
cargo test                                      # unit, contract, mock server, doctest: ไม่เรียกเครือข่ายภายนอก
cargo test --no-default-features                # เฉพาะ webhook ไม่มี HTTP client
RUSTDOCFLAGS="-D warnings" cargo doc --no-deps
cargo +1.85 check --all-targets                 # MSRV (rustup toolchain install 1.85 --profile minimal)
EXASMS_TEST_KEY=exk_test_... cargo test --test live -- --ignored --test-threads 1   # live test กับ production ด้วย key ทดสอบเท่านั้น
scripts/update-openapi.sh                       # ดึงสเปกล่าสุดมาเป็น fixture ใหม่
```

`--all-features` เปิด `native-tls` ซึ่งต้องมี OpenSSL สำหรับ build (`libssl-dev`) ถ้าเครื่องไม่มี ให้รันแบบ feature ปกติ CI ตรวจ `native-tls` ให้แล้ว

ก่อนจบงานทุกครั้ง ให้รันทุกคำสั่งยกเว้น live test และ script ให้ผ่าน และบอกให้ชัดว่าอะไรยังไม่ได้ตรวจ (เช่น ไม่ได้รัน live test)

## กฎที่พลาดได้ง่าย

- **ชื่อใน Rust เป็นแบบปกติ ชื่อบนสายเป็นของ API** ฟิลด์ใช้ชื่อ snake_case ที่อ่านง่าย (`body`, `campaign_uid`, `cost`) คู่กับ `#[serde(rename = "txt_body")]` และเขียนชื่อบนสายไว้ใน rustdoc ของฟิลด์ทุกตัว ห้ามเปิดเผยชื่อแบบมีคำนำหน้าชนิด (`txt_`, `int_`, `jsa_`) ใน API สาธารณะของ crate
- **รับของใหม่จาก server ได้เสมอ** ห้ามใช้ `deny_unknown_fields` ทุก struct ของ response มี `#[non_exhaustive]` และ `#[serde(default)]` กับฟิลด์ที่อาจไม่มี ทุก enum ที่มาจากค่าของ server (`MessageState`, `CampaignState`, `Channel`, `RouteType`, `Category`, `Source`, `SkipReason`, `Encoding`) เป็น `#[non_exhaustive]` และมี `Unknown(String)` ส่วน `ErrorCode` มี `Other(i64)`
- **เงินเป็นสตางค์แบบจำนวนเต็มเสมอ** ทุกฟิลด์เงินเป็น `Satang` (newtype ของ `i64`, `100` = 1 บาท) ห้ามใช้ `f32`/`f64` หรือสตริงบาทที่ไหนเลย การแปลงเป็นบาทมีแค่ใน `Satang` (`as_baht_string`, `Display`)
- **เวลาเป็น Unix seconds** ฟิลด์เวลาเป็น `i64` ค่า `0` ของ server แปลว่า "ยังไม่มี" และแปลงเป็น `Option<i64>` (`None`) ด้วย deserializer กลางตัวเดียว ห้ามใช้เวลาท้องถิ่นของเครื่อง
- **ตัดสิน error ด้วย code เท่านั้น** `int_status = 0` กลายเป็น `Error::Api(ApiError { code, name, message })` `txt_message` เป็นคำอธิบายที่เปลี่ยนได้ ห้ามใช้ในตรรกะของ SDK รายการ `ErrorCode` ต้องตรงกับตารางในสเปกทุกตัว error ของ HTTP เป็น HTTP 200 เสมอ HTTP status อื่นถือเป็น `Error::Transport`
- **ห้ามส่ง SMS ซ้ำเพราะ retry** คำสั่งที่ส่งข้อความ (`sms/send`, `sms/batch`, `voice/send`) retry ได้เฉพาะเมื่อ request มี `client_ref` เพราะ server คืนผลครั้งแรกพร้อม `is_replay: true` แทนการส่งซ้ำ ถ้าไม่มี `client_ref` ห้าม retry เลยแม้ timeout endpoint ที่อ่านอย่างเดียวและ estimate retry ได้เสมอ retry เฉพาะเครือข่ายล้ม, HTTP 5xx, `RateLimitExceeded` (206) และ `SystemMaintenance` (2) แบบ backoff
- **ห้าม log หรือแสดงข้อมูลลับ** crate ไม่ log อะไรเลย API key และ callback secret ห้ามอยู่ใน `Debug` หรือ `Display` ใดๆ (`Debug` ของ `Client` และ `ClientBuilder` แสดงแค่ `exk_live_…` หรือ `exk_test_…` และ header `Authorization` ตั้งเป็น sensitive) ข้อความของ error ห้ามมีค่าจาก request หรือ response (`DecodeError::from_json` บอกแค่ตำแหน่งและชนิดของปัญหา) ส่วน `Debug` ของ request และ response แสดงข้อมูลของลูกค้าได้ เพราะลูกค้าเป็นคนเลือกเองว่าจะ log หรือไม่ ตัวอย่างทุกที่ใช้ค่าสมมติ: `exk_test_xxxxxxxx`, `whsec_xxxxxxxx`, `+66812345678`, `0812345678`
- **ตรวจลายเซ็น callback แบบเดียวกับ server** header `X-ExaSMS-Signature: t=<unix seconds>,v1=<hex>` โดย `v1` คือ HMAC-SHA256 ของ `"<t>.<body>"` ใช้ secret **ทั้งสตริงรวม `whsec_`** เป็น key เทียบแบบ constant time ปฏิเสธ `t` ที่ห่างจากเวลาปัจจุบันเกิน 300 วินาที และตรวจกับ body ดิบก่อน parse JSON ต้องมี test vector ที่สร้างจาก `exasms_api::callback::sign` ใน monorepo
- **test ปกติไม่เรียกเครือข่าย** ใช้ mock HTTP server ในเครื่อง live test เป็น `#[ignore]` อ่าน `EXASMS_TEST_KEY` และต้องปฏิเสธ key ที่ไม่ขึ้นต้นด้วย `exk_test_` ห้ามรันด้วย key จริง
- **dependency น้อยที่สุด** HTTP ใช้ `reqwest` (`default-features = false`) อยู่หลัง feature `client` และ `tokio` ใช้ได้แค่ feature `time` (รอระหว่าง retry) เป็น optional ใต้ `client` เพราะ `reqwest` ต้องใช้ Tokio อยู่แล้ว feature อื่นของ tokio ใส่ได้แค่ใน dev-dependencies ห้ามใส่ type ของ `reqwest` ใน API สาธารณะ ยกเว้น `ClientBuilder::http_client` ใช้ `hmac` 0.12 และ `sha2` 0.10 เพราะ `sha2` 0.11 ต้องการ Rust 1.88 เวอร์ชันของ dependency เพิ่มได้เมื่อจำเป็นเท่านั้น MSRV คือ 1.85 (edition 2024) การขึ้น MSRV นับเป็นการเปลี่ยนแบบ minor
- **เวอร์ชันของ SDK แยกจากเวอร์ชันของ API** crate ใช้ SemVer ของตัวเอง ค่าคงที่ `API_VERSION` บอกเวอร์ชันสเปกที่ SDK รองรับ
- **ขึ้นเวอร์ชันของ crate ทุกครั้งที่แก้และ build** ทุก change ที่แก้สิ่งที่อยู่ใน package (`src/`, `Cargo.toml`, `Cargo.lock`, `examples/`, `tests/`, README, คู่มือ) ต้องขึ้น `version` ใน `Cargo.toml` ใน commit เดียวกัน รัน `cargo check` ให้ `Cargo.lock` ได้เวอร์ชันใหม่ และเพิ่มหัวข้อของเวอร์ชันนั้นใน CHANGELOG พร้อมวันที่ ระหว่าง `0.x` ใช้ **minor** (`0.1.x` → `0.2.0`) สำหรับการเปลี่ยนที่เข้ากันไม่ได้ (ลบ เปลี่ยนชื่อ หรือเปลี่ยน signature ของ item สาธารณะ หรือลบ feature), endpoint ฟิลด์ หรือ feature ใหม่ และการขึ้น MSRV ใช้ **patch** (`0.1.0` → `0.1.1`) สำหรับการแก้บั๊ก, อัปเดต dependency, เอกสาร และงานภายในที่ไม่เปลี่ยน API สาธารณะ ไม่ต้องขึ้นเวอร์ชันเมื่อแก้แค่ `.github/`, `scripts/`, `tests/fixtures/` (ไม่อยู่ใน package) หรือ `AGENTS.md` เลขเวอร์ชันอยู่ใน `Cargo.toml` ที่เดียว (`User-Agent` อ่านจาก `CARGO_PKG_VERSION`) README และคู่มือเขียนเลขเต็มได้แค่ในบรรทัดสถานะ ตัวอย่างการติดตั้งใช้ `"0.2"`
- **เอกสารเปลี่ยนพร้อมโค้ด** ทุก item สาธารณะมี rustdoc และมีตัวอย่างอย่างน้อยหนึ่งตัวต่อ method เมื่อพฤติกรรมเปลี่ยน ให้อัปเดต README, [docs/guide.md](docs/guide.md) และ CHANGELOG ใน change เดียวกัน ตัวอย่างใน README และคู่มือต้องตรงกับ API จริง (ตรวจด้วย `examples/` ที่ compile ได้)
- **commit, push และ publish เมื่อถูกสั่งเท่านั้น** ใช้ Conventional Commits (`feat: ...`, `fix: ...`, `docs: ...`, `chore(release): 0.1.0`) ห้ามรัน `cargo publish` ถ้าเจ้าของไม่ได้สั่ง ขั้นตอน publish: merge เข้า `main` และ push ก่อน, รอ CI ผ่าน, รัน `RUSTDOCFLAGS="--cfg docsrs" cargo +nightly doc --no-deps` (แบบที่ docs.rs build) และ `cargo publish --dry-run` แล้วจึง `cargo publish` จาก `main` ที่ไม่มีไฟล์ค้าง token ของ crates.io อยู่ในเครื่องของเจ้าของ (`cargo login`) ห้ามใส่ใน repo หรือ CI publish แล้วลบไม่ได้ (ทำได้แค่ `cargo yank`) เวอร์ชันที่ publish แล้วห้ามใช้เลขซ้ำ

## เมื่อสเปกของ API เปลี่ยน

1. รัน `scripts/update-openapi.sh` ได้ไฟล์ `tests/fixtures/openapi-<version>.json` ใหม่ (ลบไฟล์เก่าได้เมื่อไม่มี test ใช้)
2. `cargo test` ต้องล้มที่ contract test ตรงจุดที่ต่าง เพิ่ม endpoint, ฟิลด์ หรือค่า enum ให้ครบ
3. อัปเดต `API_VERSION`, README, คู่มือ และ CHANGELOG แล้วขึ้นเวอร์ชันของ crate (ฟิลด์หรือ endpoint ใหม่ = minor)

<a id="plan"></a>

## แผน

### ขอบเขตของ 0.1.0

ครอบคลุม endpoint ของ v1 ทั้ง 12 ตัวตามสเปก `1.2.0` และการตรวจ callback

| กลุ่ม | method | endpoint | request → response |
| --- | --- | --- | --- |
| SMS | `client.sms().send(&req)` | `sms/send` | `SmsSend` → `SendResult` |
| | `client.sms().batch(&req)` | `sms/batch` | `SmsBatch` → `SendResult` |
| | `client.sms().estimate(&req)` / `estimate_batch(&req)` | `sms/estimate` | `SmsSend` หรือ `SmsBatch` → `Estimate` |
| | `client.sms().check_text(text)` (0.2.0, สเปก 1.3.0) | `sms/check_text` | `&str` → `TextCheck` |
| | `client.sms().blocked_words()` (0.2.0, สเปก 1.3.0) | `sms/blocked_words` | → `Vec<String>` |
| ข้อความเสียง | `client.voice().send(&req)` | `voice/send` | `VoiceSend` → `SendResult` |
| | `client.voice().estimate(&req)` | `voice/estimate` | `VoiceSend` → `Estimate` |
| | `client.voice().voices(language)` | `voice/voices` | `Option<&str>` → `Vec<Voice>` |
| ข้อความ | `client.messages().status(&query)` | `message/status` | `StatusQuery` → `StatusPage` |
| | `client.messages().list(&query)` / `pages(query)` | `message/list` | `ListQuery` → `MessagePage` / `Pager` |
| Campaign | `client.campaigns().cancel(uid)` | `campaign/cancel` | `&str` → `Cancelled` |
| เครดิต | `client.credit().balance()` | `credit/balance` | → `Balance` |
| | `client.credit().rates(country)` | `credit/rates` | `Option<&str>` → `Rates` |
| ชื่อผู้ส่ง | `client.senders().list(route_type)` | `sender/list` | `Option<RouteType>` → `Vec<Sender>` |
| | `client.senders().is_set_by_system()` (0.2.0, สเปก 1.3.0) | `sender/list` | → `bool` |
| Callback | `webhook::verify_event(secret, signature, body)` | (ExaSMS เรียกเข้ามา) | → `webhook::Event` |

### โครงของ crate

```text
Cargo.toml        features: default = ["client", "rustls"], "native-tls"
src/
  lib.rs          Client, ClientBuilder, DEFAULT_BASE_URL, API_VERSION, re-exports
  error.rs        Error, ApiError, ErrorCode, TransportError, DecodeError
  money.rs        Satang
  types.rs        MessageState, CampaignState, Channel, RouteType, Category, Source, SkipReason, Encoding
  serde_util.rs   ค่า 0 → None ของเวลา, "" → None ของข้อความ, null → [] ของรายการ
  transport.rs    POST JSON, แกะ envelope, retry, User-Agent
  sms.rs          SmsSend, SmsBatch, SendResult, SentMessage, Skipped, Estimate, ...
  voice.rs        VoiceSend, Voice
  message.rs      StatusQuery, ListQuery, Message, MessageEvent, StatusPage, MessagePage, Pager
  campaign.rs     Cancelled
  credit.rs       Balance, Rates, CountryPrice
  sender.rs       Sender
  webhook.rs      verify, verify_at, sign, parse, verify_event, Event, VerifyError (ไม่ต้องใช้ feature client) และ test vector จาก server
  contract.rs     #[cfg(test)] ตรวจกับสเปก (อยู่ใน src เพื่อใช้ type ภายในได้)
examples/         send_sms.rs, batch.rs, balance.rs, voice.rs, message_status.rs, webhook_axum.rs
tests/
  fixtures/openapi-1.3.0.json
  client.rs       ตรวจ header, envelope, retry, timeout และการไล่หน้ากับ mock server (axum)
  live.rs         #[ignore] ใช้ EXASMS_TEST_KEY และเลือกชื่อผู้ส่งจาก senders().list() ถ้าองค์กรไม่มีชื่อเริ่มต้น
scripts/update-openapi.sh
docs/guide.md     คู่มือการใช้งาน (ภาษาไทย)
CHANGELOG.md
.github/workflows/ci.yml, spec-drift.yml
```

### API สาธารณะ

- `Client::new(api_key)`, `Client::from_env()` (อ่าน `EXASMS_API_KEY` และ `EXASMS_BASE_URL` ถ้ามี), `Client::builder(api_key)` พร้อม `base_url`, `timeout` (ค่าเริ่มต้น 30 วินาที), `max_retries` (ค่าเริ่มต้น 2), `user_agent` (ต่อท้าย `exasms-rust/<version>`) และ `http_client` `build()` ตรวจว่า key ขึ้นต้นด้วย `exk_live_` หรือ `exk_test_` และ `client.is_test()` บอกว่าเป็น key ทดสอบ
- request เป็น builder ที่ส่งเข้า method แบบ reference จึงใช้ request เดียวกัน estimate ก่อนแล้วค่อยส่งได้
  - `SmsSend::new(to, body)` + `country`, `sender_domestic`, `sender_international`, `category`, `schedule_at`, `client_ref`
  - `SmsBatch::new()` + `message(to, body)` / `messages(iter)` + ตัวเลือกเดียวกับ `SmsSend`
  - `VoiceSend::with_language(to, body, language)` หรือ `VoiceSend::with_voice(to, body, voice_code)` (server บังคับให้มีอย่างใดอย่างหนึ่ง จึงบังคับตั้งแต่ตอน compile) + `country`, `caller`, `schedule_at`, `client_ref`
  - `StatusQuery::messages(uids)` หรือ `StatusQuery::campaign(uid)` + `page`
  - `ListQuery::new(from, to)` (ห่างกันไม่เกิน 31 วัน ตรวจในเครื่องก่อนส่ง) + `channel`, `state`, `source`, `page`
- `Pager::next().await -> Result<Option<MessagePage>>` ไล่หน้าจน `is_more = false` โดยไม่ต้องพึ่ง crate `futures`
- `MessageState::is_pending()` (`queued`, `sending`, `sent`) และ `is_refunded()` (`rejected`, `cancelled`) ห้ามมี `is_final()` เพราะ `failed` ยังเปลี่ยนเป็น `delivered` ได้
- `Error::code() -> Option<ErrorCode>` และ `Error::is_retryable()`
- `webhook::verify_event(secret, signature, body) -> Result<Event, WebhookError>` ตรวจแล้ว parse ในครั้งเดียว `Event::MessageStatus`, `Event::Test` และ `Event::Unknown` ค่าคงที่ `SIGNATURE_HEADER`, `EVENT_HEADER`, `DELIVERY_HEADER`, `TOLERANCE_SEC`

### กันไม่ให้ SDK กับ API ไม่ตรงกัน

- `src/contract.rs`
  - ทุก `operationId` ในสเปกมี method ใน SDK (ตารางคู่ในโค้ด test)
  - ทุก schema ของ response: สร้าง JSON ที่มีทุกฟิลด์ตามสเปก deserialize แล้ว serialize กลับ key ที่หายแปลว่า struct ขาดฟิลด์
  - ทุก request ที่ตั้งค่าครบ: key ที่ serialize ออกมาต้องอยู่ใน `properties` ของ schema นั้น
  - ค่าของ `ErrorCode` และสถานะตรงกับตารางในคำอธิบายของสเปก
- test ใน `src/webhook.rs` ใช้ test vector ที่สร้างด้วย `exasms_api::callback::sign` ของ server ทั้งกรณีถูก ลายเซ็นผิด body ถูกแก้ เวลาเกิน และ secret ว่าง
- CI `ci.yml`: fmt, clippy, doc บน Linux, test (default, `--no-default-features` และ `native-tls`) บน Linux, macOS และ Windows, MSRV 1.85 และ `docsrs` (nightly กับ `--cfg docsrs` แบบที่ docs.rs build)
- CI `spec-drift.yml` รายสัปดาห์: ดึงสเปกจาก production มาเทียบกับ fixture ถ้าต่างให้ล้ม

### ระยะการพัฒนา

- [x] **ระยะ 1: โครงและแกนหลัก** `Cargo.toml`, `Client` และ `ClientBuilder`, transport, envelope, `Error` และ `ErrorCode`, `Satang`, enum ใน `types.rs`, `credit().balance()` และ `rates()`, fixture และ contract test ชุดแรก, `ci.yml`
- [x] **ระยะ 2: ส่งข้อความ** `sms().send()`, `batch()`, `estimate()`, `estimate_batch()`, `voice().send()`, `estimate()`, `voices()`, `senders().list()` และนโยบาย retry ตาม `client_ref` พร้อม test กับ mock server
- [x] **ระยะ 3: ติดตามผลและ callback** `messages().status()`, `list()`, `pages()`, `campaigns().cancel()`, module `webhook` และ `examples/webhook_axum.rs`
- [x] **ระยะ 4: เอกสารและ release** rustdoc ครบ (`missing_docs`), ตัวอย่างใน `examples/`, README และคู่มือตรงกับโค้ด, `spec-drift.yml`, `tests/live.rs` และ `CHANGELOG.md` live test ผ่านกับ production ด้วย key ทดสอบ (2026-12-06), CI ผ่านบน GitHub และ publish `0.1.3` ขึ้น crates.io (2026-12-08)

### การตัดสินใจ

ค่าเหล่านี้ใช้ตามที่แนะนำตอนวางแผน (2026-12-05) ถ้าจะเปลี่ยน ให้แก้ก่อนเริ่มระยะที่เกี่ยวข้อง

| เรื่อง | ค่าที่ใช้ | เหตุผล |
| --- | --- | --- |
| ชื่อ repo และ crate | repo `exasms/exasms-rust`, crate `exasms` | ตามธรรมเนียม `<บริษัท>-<ภาษา>` และ `cargo add exasms` สั้นที่สุด ห้ามใช้ชื่อที่ชนกับ crate ภายใน (`exasms-api`, `exasms-sms`, `exasms-phone`) |
| Base URL เริ่มต้น | `https://api.exasms.com/v1/` | โดเมนของ API โดยตรง (`https://app.exasms.com/api/v1/` ใช้ได้เหมือนกัน) เปลี่ยนได้ด้วย `base_url` |
| Async หรือ blocking | async อย่างเดียวใน 0.1.0 | blocking เพิ่มเป็น feature `blocking` ทีหลังได้โดยไม่เสียความเข้ากันได้ |
| MSRV | 1.85 (edition 2024) | |
| ชื่อฟิลด์ | แบบ Rust ปกติ + `serde(rename)` | ลูกค้าไม่ต้องรู้คำนำหน้าชนิดของ API |
| Retry | ค่าเริ่มต้น 2 ครั้ง คำสั่งส่งข้อความ retry เฉพาะเมื่อมี `client_ref` | ไม่ส่ง SMS ซ้ำและไม่ตัดเครดิตซ้ำ |
| TLS | `rustls` เป็นค่าเริ่มต้น เลือก `native-tls` ได้ | ไม่ต้องพึ่ง OpenSSL ของเครื่อง |
| License | MIT (ไฟล์ `LICENSE` ที่มีอยู่) | |
| ภาษาของเอกสาร | README และ rustdoc ภาษาอังกฤษ (README มีส่วนภาษาไทย), คู่มือ `docs/guide.md` ภาษาไทย | ลูกค้าหลักเป็นคนไทย แต่ crates.io และ docs.rs อ่านทั่วโลก |

### เรื่องที่ยังต้องตัดสินใจ

ห้ามตัดสินเรื่องเหล่านี้เองโดยไม่ถามเจ้าของก่อน

- จะทำคู่มือภาษาอังกฤษ (`docs/guide.en.md`) ด้วยหรือไม่
- feature `blocking` และ feature `time` (แปลงเวลาเป็น `time::OffsetDateTime`) จะทำในเวอร์ชันไหน
- เมื่อ ExaSMS เพิ่ม endpoint สำหรับรายการเคลื่อนไหวของเครดิตใน v1 จะเพิ่มใน SDK เวอร์ชันไหน
