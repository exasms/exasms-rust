# คู่มือการใช้งาน exasms (Rust)

คู่มือนี้อธิบายวิธีใช้ crate `exasms` เชื่อมระบบของคุณกับ ExaSMS public API ตั้งแต่ติดตั้ง ส่ง SMS และข้อความเสียง ติดตามสถานะ รับ callback ไปจนถึงจัดการ error

> **หมายเหตุ:** crate อยู่บน [crates.io](https://crates.io/crates/exasms) และเอกสาร API ของ crate อยู่ที่ [docs.rs/exasms](https://docs.rs/exasms) ถ้าโค้ดต่างจากคู่มือ ให้ถือว่าโค้ดและ rustdoc ถูกต้อง และแจ้งให้แก้คู่มือ ตัวอย่างที่รันได้จริงอยู่ใน [examples/](../examples/)

เอกสาร API ฉบับเต็ม (ทุกฟิลด์ ทุก error code) อยู่ที่ <https://app.exasms.com/developers/>

## สารบัญ

1. [ก่อนเริ่ม](#ก่อนเริ่ม)
2. [ติดตั้ง](#ติดตั้ง)
3. [สร้าง Client](#สร้าง-client)
4. [ส่ง SMS](#ส่ง-sms)
5. [ส่งหลายข้อความที่เนื้อความต่างกัน](#ส่งหลายข้อความที่เนื้อความต่างกัน)
6. [ประเมินราคาก่อนส่ง](#ประเมินราคาก่อนส่ง)
7. [ตรวจคำต้องห้ามก่อนส่ง](#ตรวจคำต้องห้ามก่อนส่ง)
8. [ข้อความเสียง](#ข้อความเสียง)
9. [ตั้งเวลาส่งและยกเลิก](#ตั้งเวลาส่งและยกเลิก)
10. [ติดตามสถานะข้อความ](#ติดตามสถานะข้อความ)
11. [รับ callback](#รับ-callback)
12. [เครดิต ราคา และชื่อผู้ส่ง](#เครดิต-ราคา-และชื่อผู้ส่ง)
13. [จัดการ error](#จัดการ-error)
14. [Retry และ `client_ref`](#retry-และ-client_ref)
15. [Key ทดสอบ](#key-ทดสอบ)
16. [ความปลอดภัย](#ความปลอดภัย)
17. [คำถามที่พบบ่อย](#คำถามที่พบบ่อย)

## ก่อนเริ่ม

1. **สร้าง API key** ให้ผู้ใช้ที่เป็น Owner หรือ Admin ขององค์กรเปิดหน้า **API keys** ใน portal แล้วกด **สร้าง API key** ระบบแสดง key ครั้งเดียว ให้เก็บไว้ในที่ปลอดภัยทันที
   - key จริงขึ้นต้นด้วย `exk_live_`
   - key ทดสอบขึ้นต้นด้วย `exk_test_` (ติ๊ก "Key ทดสอบ" ตอนสร้าง) ใช้ระหว่างพัฒนา ไม่ส่งจริงและไม่ตัดเครดิต ดู [Key ทดสอบ](#key-ทดสอบ)
   - กำหนด IP หรือช่วง CIDR ที่อนุญาตให้ key ได้ตอนสร้าง
2. **ขอชื่อผู้ส่ง** ในหน้า **Sender names** แล้วรอให้ ExaSMS อนุมัติ ชื่อสำหรับเบอร์ไทย ชื่อสำหรับเบอร์ต่างประเทศ และเบอร์ผู้โทรของข้อความเสียง ต้องขอแยกกัน
3. **เติมเครดิต** ExaSMS เป็นระบบเติมเงินก่อน ถ้าเครดิตไม่พอ request จะไม่ถูกส่งเลย
4. ใช้ Rust 1.85 ขึ้นไป

## ติดตั้ง

```bash
cargo add exasms
cargo add tokio --features macros,rt-multi-thread
```

หรือเขียนใน `Cargo.toml`

```toml
[dependencies]
exasms = "0.3"
tokio = { version = "1", features = ["macros", "rt-multi-thread"] }
```

feature ที่เลือกได้:

| Feature | ค่าเริ่มต้น | ใช้ทำอะไร |
| --- | --- | --- |
| `client` | เปิด | HTTP client (`Client`) ปิดได้ถ้าระบบนั้นแค่รับ callback |
| `rustls` | เปิด | TLS ด้วย rustls ไม่ต้องพึ่ง OpenSSL ของเครื่อง |
| `native-tls` | ปิด | ใช้ TLS ของระบบปฏิบัติการแทน rustls |

ถ้าใช้แค่ตรวจ callback: `exasms = { version = "0.3", default-features = false }`

## สร้าง Client

เก็บ key ไว้ใน environment variable ห้ามเขียนไว้ในโค้ดหรือ commit ลง repository

```bash
export EXASMS_API_KEY=exk_test_xxxxxxxx
```

```rust
use exasms::Client;

let client = Client::from_env()?;          // อ่าน EXASMS_API_KEY และ EXASMS_BASE_URL (ถ้ามี)
let client = Client::new("exk_test_xxxxxxxx")?; // หรือส่ง key ตรงๆ
println!("key ทดสอบ: {}", client.is_test());
```

ปรับค่าได้ด้วย builder:

```rust
use std::time::Duration;

let client = Client::builder(api_key)
    .base_url("https://api.exasms.com/v1/") // ค่าเริ่มต้น
    .timeout(Duration::from_secs(30))       // ค่าเริ่มต้น
    .max_retries(2)                         // ค่าเริ่มต้น ตั้ง 0 เพื่อปิด retry
    .retry_delay(Duration::from_millis(500)) // ค่าเริ่มต้น รอนานขึ้นเท่าตัวทุกครั้ง ไม่เกิน 8 วินาที
    .user_agent("my-shop/2.1")              // ต่อท้าย exasms-rust/<version>
    .build()?;
```

- `Client::new` และ `build()` ตอบ `Error::Config` ถ้า key ไม่ได้ขึ้นต้นด้วย `exk_live_` หรือ `exk_test_`
- `Client` clone ได้ถูกและใช้ร่วมกันหลาย task ได้ ให้สร้างครั้งเดียวตอนเริ่มโปรแกรม แล้วส่งต่อ (เช่น ใส่ใน state ของ axum) อย่าสร้างใหม่ทุก request
- base URL `https://app.exasms.com/api/v1/` ใช้ได้เหมือนกัน
- ใช้ `reqwest::Client` ของคุณเองได้ด้วย `.http_client(...)` (เช่น ต้องผ่าน proxy) client นั้นต้องไม่ตาม redirect

## ส่ง SMS

```rust
use exasms::sms::SmsSend;
use exasms::types::Category;

let request = SmsSend::new(["0812345678", "+6591234567"], "รหัสสั่งซื้อ 1234 จัดส่งแล้ว")
    .client_ref("order-1234")            // แนะนำให้ใส่ทุกครั้ง
    .country("TH")                       // ประเทศของเบอร์ที่ไม่มี + (ไม่ใส่ = ประเทศขององค์กร)
    .sender_domestic("ExaShop")          // ชื่อผู้ส่งถึงเบอร์ไทย (ไม่ใส่ = ชื่อเริ่มต้น)
    .sender_international("ExaShop")     // ชื่อผู้ส่งถึงเบอร์ต่างประเทศ
    .category(Category::Transactional);  // หรือ Promotional

let sent = client.sms().send(&request).await?;
```

**เบอร์โทร**
- ส่งแบบ E.164 (`+66812345678`) หรือเบอร์ในประเทศ (`0812345678`) คู่กับ `country` ก็ได้ เว้นวรรคและขีดได้ ระบบแปลงเป็นรูปแบบเดียวกันให้
- request หนึ่งส่งได้ไม่เกิน 1,000 เบอร์ (ค่าเริ่มต้น) ถ้าเกินได้ `TooManyRecipients`
- เบอร์ที่ใช้ไม่ได้ เบอร์ซ้ำ และเบอร์ที่ขอไม่รับข้อความ (opt-out) **ไม่ทำให้ทั้ง request ล้ม** แต่อยู่ใน `sent.skipped` และไม่ถูกคิดเงิน ถ้าไม่มีเบอร์ไหนใช้ได้เลย จะได้ `InvalidPhoneNumber`

**ชื่อผู้ส่ง** ถ้า request มีผู้รับประเภทที่องค์กรยังไม่มีชื่อผู้ส่งที่อนุมัติแล้ว (เช่น มีเบอร์ต่างประเทศแต่ไม่มีชื่อสำหรับต่างประเทศ) ทั้ง request ได้ `SenderNotApproved` และไม่มีอะไรถูกส่ง ระบบไม่เปลี่ยนไปใช้ชื่ออื่นแทน

**ผลลัพธ์ (`SendResult`)**

| ฟิลด์ | ความหมาย |
| --- | --- |
| `campaign_uid` | หนึ่ง request คือหนึ่ง campaign ใช้ดูสถานะหรือยกเลิก |
| `campaign_state` | `CampaignState` (`Preparing`, `Scheduled`, `Sending`, `Done`, `Cancelled`) |
| `schedule_stamp` | เวลาที่ตั้งไว้ (`None` = ส่งทันที) |
| `recipient`, `part` | จำนวนผู้รับและจำนวน part รวม |
| `cost` | ยอดที่ตัดเครดิต (`Satang`) |
| `client_ref` | ค่าที่ส่งมา |
| `is_replay` | `true` เมื่อเป็นผลของ request เดิมที่ส่งซ้ำด้วย `client_ref` เดิม (ไม่ได้ส่งและไม่ได้ตัดเครดิตใหม่) |
| `is_test` | `true` เมื่อส่งด้วย key ทดสอบ |
| `messages` | `SentMessage` ทีละผู้รับ: `uid`, `to`, `sender`, `route_type`, `part`, `cost`, `state`, `index` |
| `skipped` | `Skipped` ที่ไม่ได้ส่ง: `to`, `reason` (`Invalid`, `Duplicate`, `Optout`, `Empty`, `TooLong`, `BlockedWord`), `index` |

เก็บ `messages[].uid` ไว้คู่กับข้อมูลในระบบของคุณ เพราะ callback และ `message/status` อ้างถึงข้อความด้วย uid นี้

**การนับ part** ข้อความภาษาอังกฤษ (GSM-7) ได้ 160 ตัวอักษรใน part เดียว หรือ 153 ต่อ part ถ้ายาวกว่านั้น ข้อความที่มีภาษาไทยหรืออีโมจิ (UCS-2) ได้ 70 ตัวอักษร หรือ 67 ต่อ part ทุก part คิดเงิน ใช้ [ประเมินราคาก่อนส่ง](#ประเมินราคาก่อนส่ง) ถ้าอยากรู้ก่อน

## ส่งหลายข้อความที่เนื้อความต่างกัน

ถ้าแต่ละผู้รับได้ข้อความไม่เหมือนกัน เช่น แจ้งเลขพัสดุของลูกค้าแต่ละคน ให้ใช้ `SmsBatch` แทนการเรียก `send` ทีละข้อความ หนึ่ง request ได้สูงสุด 1,000 ข้อความ นับเป็นหนึ่งครั้งใน rate limit และตัดเครดิตครั้งเดียว

```rust
use exasms::sms::SmsBatch;

let orders = vec![("+66812345678", "TH123"), ("0898765432", "TH124")];
let request = SmsBatch::new()
    .messages(orders.iter().map(|(to, parcel)| (*to, format!("พัสดุ {parcel} ของคุณจัดส่งแล้ว"))))
    .client_ref("shipping-2026-01-01");

let sent = client.sms().batch(&request).await?;
for message in &sent.messages {
    // message.index คือลำดับใน request (เริ่มที่ 0) ใช้จับคู่กับ orders
    println!("{:?} -> {}", message.index, message.uid);
}
```

- เนื้อความถูกส่งตามที่ให้มา ไม่มีการแทนค่าตัวแปร
- หนึ่ง request ส่งถึงเบอร์หนึ่งได้ข้อความเดียว ถ้าต้องส่งหลายข้อความถึงเบอร์เดียวกัน ให้แยก request
- รายการที่เนื้อความว่าง ยาวเกิน หรือมีคำต้องห้าม (เบอร์ไทย) อยู่ใน `skipped` ด้วยเหตุผล `Empty`, `TooLong` หรือ `BlockedWord`
- ตั้งชื่อผู้ส่ง ประเทศ ประเภท และเวลาส่งได้เหมือน `SmsSend`

## ประเมินราคาก่อนส่ง

`estimate` รับ request แบบเดียวกับตอนส่ง แต่ไม่ส่ง ไม่ตัดเครดิต และไม่บันทึกอะไร จึงสร้าง request ครั้งเดียวแล้วใช้ทั้งสองอย่างได้

```rust
let request = SmsSend::new(["0812345678"], "สวัสดีครับ").client_ref("hello-1");

let estimate = client.sms().estimate(&request).await?;
println!("{} part ราคา {} บาท (มี {} บาท)", estimate.part, estimate.cost, estimate.balance);

if estimate.is_enough {
    client.sms().send(&request).await?;
}
```

- `client.sms().estimate_batch(&batch)` สำหรับ `SmsBatch` และ `client.voice().estimate(&voice)` สำหรับข้อความเสียง
- `estimate.messages` บอกต่อผู้รับ: `encoding` (`Gsm7` หรือ `Ucs2`), `chars` (จำนวนตัวอักษร), `part`, `price`, `cost`
- `estimate.routes` สรุปตามประเภทเส้นทาง พร้อมชื่อผู้ส่งที่จะใช้
- ผลประเมินอาจต่างจากตอนส่งจริงได้ถ้าเครดิตหรือแพ็คเกจราคาเปลี่ยนระหว่างนั้น

## ตรวจคำต้องห้ามก่อนส่ง

SMS ถึงเบอร์ไทยที่มีคำต้องห้ามส่งไม่ได้ `send` และ `estimate` ได้ `ErrorCode::ContentBlocked` โดยไม่มีอะไรถูกส่งและไม่ตัดเครดิต ส่วน `batch` ข้ามเฉพาะรายการนั้น `check_text` ตรวจข้อความสำเร็จรูปและบอกคำที่พบ โดยไม่ส่ง ไม่ตัดเครดิต และไม่บันทึกอะไร

```rust
let check = client.sms().check_text("พัสดุของคุณถึงแล้ว").await?;
if !check.is_passed {
    println!("แก้คำเหล่านี้ก่อนส่ง: {}", check.blocked_words.join(", "));
}
```

- `client.sms().blocked_words()` คืนรายการคำทั้งหมดเป็น `Vec<String>` รายการเปลี่ยนได้ ถ้าเก็บสำเนาไว้ควรดึงใหม่ประมาณชั่วโมงละครั้ง
- ข้อความที่ผ่านยังอาจถูกปฏิเสธได้ เช่น เมื่อใช้ตัวอักษรที่หน้าตาคล้ายกันแทน จึงยังต้องดูสถานะของข้อความหลังส่ง
- ถ้า server ยังไม่มีรายการให้ใช้ จะได้ `SystemMaintenance` ซึ่ง SDK retry ให้ตามปกติ

## ข้อความเสียง

ข้อความเสียงคือระบบโทรออกแล้วอ่านข้อความให้ผู้รับฟัง ดูภาษาและชุดเสียงที่ใช้ได้ก่อน

```rust
let voices = client.voice().voices(Some("th-TH")).await?; // None = ทุกภาษา
for voice in &voices {
    println!("{} {} {}", voice.code, voice.language, voice.name);
}
```

แล้วเลือกด้วยภาษา หรือด้วยรหัสชุดเสียง (ต้องมีอย่างใดอย่างหนึ่ง)

```rust
use exasms::voice::VoiceSend;

let request = VoiceSend::with_language(["0812345678"], "รหัสของคุณคือ 1 2 3 4", "th-TH")
    .caller("021234567")          // เบอร์ผู้โทรที่อนุมัติแล้ว (ไม่ใส่ = ค่าเริ่มต้น)
    .client_ref("call-1234");
// หรือเลือกชุดเสียง: VoiceSend::with_voice(["0812345678"], "...", &voices[0].code)

let sent = client.voice().send(&request).await?;
```

- คิดเงินต่อนาทีที่คุยหลังรับสาย (ปัดขึ้น) สายที่ไม่มีคนรับคิด 0 นาที
- ตอนส่ง ระบบ**กันเงิน**ตามนาทีสูงสุดที่ข้อความนั้นอาจใช้ (`minute_hold`) และตัดสายเมื่อถึงเวลานั้น เมื่อรู้ผลการโทร ส่วนที่ไม่ได้ใช้จะคืนเข้าเครดิต ดูนาทีที่คิดจริงได้จาก `minute_billed` และ `duration_sec` ของข้อความ
- ถ้าภาษาหรือชุดเสียงนั้นใช้ไม่ได้ จะได้ `VoiceNotAvailable`

## ตั้งเวลาส่งและยกเลิก

```rust
let at = 1_767_225_600; // Unix seconds (UTC)
let request = SmsSend::new(["0812345678"], "โปรโมชันเริ่มพรุ่งนี้").schedule_at(at).client_ref("promo-1");
let sent = client.sms().send(&request).await?; // ตัดเครดิตตอนนี้ campaign_state = Scheduled

let cancelled = client.campaigns().cancel(&sent.campaign_uid).await?;
println!("คืนเครดิต {} บาท", cancelled.refund);
```

- เวลาทุกค่าใน crate เป็น Unix seconds แปลงจากเวลาท้องถิ่นด้วย crate อย่าง `time` หรือ `chrono` ฝั่งของคุณเอง
- ยกเลิกได้เฉพาะ campaign ที่ยังไม่เริ่มส่ง ถ้าเริ่มแล้วจะได้ `InvalidStateTransition`
- ข้อความที่ถูกยกเลิกได้สถานะ `Cancelled` และคืนเงินเต็มจำนวน

## ติดตามสถานะข้อความ

ทางที่ดีที่สุดคือ [รับ callback](#รับ-callback) ส่วนการถามสถานะเหมาะกับการตรวจซ้ำหรือระบบที่รับ callback ไม่ได้

**ตาม uid หรือตาม campaign**

```rust
use exasms::message::StatusQuery;

let page = client.messages().status(&StatusQuery::messages([&uid1, &uid2])).await?;
let page = client.messages().status(&StatusQuery::campaign(&campaign_uid).page(2)).await?;

for message in &page.messages {
    println!("{} {:?} {:?}", message.to, message.state, message.events);
}
```

`message/status` คืนไทม์ไลน์ของแต่ละข้อความใน `events` (เรียงจากเก่าไปใหม่) ถ้า `page.is_more` เป็น `true` ให้ขอหน้าถัดไป

**ทุกข้อความในช่วงเวลา** (รวมที่ส่งจาก portal) ช่วงละไม่เกิน 31 วัน เรียงจากใหม่ไปเก่า

```rust
use exasms::message::ListQuery;
use exasms::types::{Channel, MessageState};

let query = ListQuery::new(from, to)          // Unix seconds, from <= เวลา < to
    .channel(Channel::Sms)
    .state(MessageState::Failed);

let mut pages = client.messages().pages(query);
while let Some(page) = pages.next().await? {
    for message in &page.messages {
        println!("{} {}", message.uid, message.error);
    }
}
```

`client.messages().list(&query)` ขอทีละหน้าเองได้ (`.page(n)`) ส่วน `ListQuery` ที่ห่างเกิน 31 วันได้ `Error::Config` ก่อนส่ง

**สถานะของข้อความ (`MessageState`)**

| สถานะ | ความหมาย | เงิน |
| --- | --- | --- |
| `Queued` | รอส่ง (รวมที่ตั้งเวลาไว้) | |
| `Sending` | กำลังส่งให้ผู้ให้บริการ | |
| `Sent` | ผู้ให้บริการรับไปแล้ว รอผลถึงเครื่อง | |
| `Delivered` | ถึงเครื่องผู้รับแล้ว (ข้อความเสียง: มีคนรับสาย) | |
| `Failed` | ส่งไม่ถึง | ไม่คืน |
| `Rejected` | ผู้ให้บริการปฏิเสธก่อนส่งออก | คืน |
| `Expired` | ไม่ได้ผลภายในเวลาที่กำหนด | ไม่คืน |
| `Cancelled` | ยกเลิกก่อนส่ง | คืน |
| `Unknown(String)` | สถานะใหม่ที่ SDK เวอร์ชันนี้ยังไม่รู้จัก | |

- สถานะเปลี่ยนไปข้างหน้าเท่านั้น ยกเว้น `Failed` ที่ยังเปลี่ยนเป็น `Delivered` ได้ถ้าผลการส่งมาทีหลัง
- `state.is_pending()` คือยังไม่รู้ผล (`Queued`, `Sending`, `Sent`) และ `state.is_refunded()` คือได้เงินคืน (`Rejected`, `Cancelled`)
- ใน `match` ให้มี `_ =>` เสมอ เพราะ enum เป็น `#[non_exhaustive]`

## รับ callback

ExaSMS แจ้งทุกครั้งที่ข้อความเปลี่ยนสถานะ (`sent`, `delivered`, `failed`, `rejected`, `expired`, `cancelled`) ด้วยการ `POST` JSON ไปที่ URL ของคุณ

**ตั้งค่า**: เปิดหน้า **API keys** ใน portal แล้วตั้ง callback URL ให้ key (ต้องเป็น `https://` ที่เป็นที่อยู่สาธารณะ) ระบบแสดง secret (`whsec_…`) ครั้งเดียว เก็บไว้ใน environment variable callback แจ้งเฉพาะข้อความที่ส่งด้วย key นั้น

**ตรวจลายเซ็นทุกครั้ง** ด้วย `verify_event` ต้องใช้ **body ดิบ** ที่ได้รับ ห้าม parse JSON แล้ว serialize ใหม่ก่อนตรวจ

```rust
use axum::{Router, body::Bytes, extract::State, http::{HeaderMap, StatusCode}, routing::post};
use exasms::webhook::{self, Event};

#[derive(Clone)]
struct AppState {
    callback_secret: String,
}

async fn exasms_callback(State(state): State<AppState>, headers: HeaderMap, body: Bytes) -> StatusCode {
    let signature = headers.get(webhook::SIGNATURE_HEADER).and_then(|v| v.to_str().ok()).unwrap_or("");
    let event = match webhook::verify_event(&state.callback_secret, signature, &body) {
        Ok(event) => event,
        Err(_) => return StatusCode::BAD_REQUEST, // ลายเซ็นผิด เวลาเกิน 5 นาที หรือ body ไม่ถูกต้อง
    };
    match event {
        Event::MessageStatus(event) => {
            // 1. ข้ามถ้าเคยประมวลผล event.delivery_uid นี้แล้ว (การลองส่งใหม่ใช้ uid เดิม)
            // 2. หาข้อมูลของคุณด้วย event.message.uid หรือ event.message.client_ref
            // 3. อัปเดตสถานะถ้า event.message.stamp ใหม่กว่าที่มีอยู่ (ลำดับที่มาถึงอาจสลับกัน)
            save_state(&event.message.uid, &event.message.state).await;
        }
        Event::Test(_) => {} // กดทดสอบจาก portal
        _ => {}              // event ชนิดใหม่ในอนาคต
    }
    StatusCode::NO_CONTENT
}

let app = Router::new()
    .route("/exasms/callback", post(exasms_callback))
    .with_state(AppState { callback_secret: std::env::var("EXASMS_CALLBACK_SECRET")? });
```

**ข้อมูลใน `Event::MessageStatus`**: `delivery_uid`, `stamp` และ `message` ซึ่งมี `uid`, `campaign_uid`, `client_ref`, `channel`, `route_type`, `state`, `error`, `part`, `cost`, `stamp`, `sent_stamp`, `done_stamp`, `duration_sec` และ `minute_billed` callback **ไม่มีเบอร์ผู้รับและเนื้อความ** ให้จับคู่ด้วย `uid` หรือ `client_ref`

**สิ่งที่ต้องทำฝั่งผู้รับ**
- ตอบ HTTP 2xx ภายใน 10 วินาที ถ้างานหนัก ให้บันทึกลงคิวแล้วตอบทันที
- ถ้าตอบไม่สำเร็จ ExaSMS ลองใหม่แบบเว้นระยะ (เริ่ม 30 วินาที เพิ่มเท่าตัวไปจนถึง 6 ชั่วโมง) สูงสุด 8 ครั้ง ด้วย `delivery_uid` เดิม
- ExaSMS ไม่ตาม redirect และไม่ส่งไปที่อยู่ในเครือข่ายภายใน

**ใช้กับ framework อื่น** ทุก framework ใช้ได้ ขอแค่ได้ body ดิบเป็น `&[u8]` และค่าของ header `X-ExaSMS-Signature` (`webhook::SIGNATURE_HEADER`) header อื่นที่ส่งมาคือ `X-ExaSMS-Event` (`message.status` หรือ `test`) และ `X-ExaSMS-Delivery` (เหมือน `delivery_uid`)

**ทดสอบโค้ดรับ callback** สร้างลายเซ็นแบบเดียวกับ ExaSMS ด้วย `webhook::sign(secret, stamp, body)` แล้วส่งเข้า handler ของคุณ ตรวจโดยกำหนดเวลาเองได้ด้วย `webhook::verify_at(secret, signature, body, now, tolerance)` และอ่าน body โดยไม่ตรวจลายเซ็นด้วย `webhook::parse(body)` (ใช้ใน test เท่านั้น)

ตัวอย่าง server ที่รันได้: `EXASMS_CALLBACK_SECRET=whsec_xxxxxxxx cargo run --example webhook_axum`

## เครดิต ราคา และชื่อผู้ส่ง

```rust
let balance = client.credit().balance().await?;
println!("เครดิตคงเหลือ {} บาท ({} สตางค์)", balance.balance, balance.balance.0);

let rates = client.credit().rates(None).await?;        // หรือ Some("SG") ดูราคาของประเทศนั้น
println!("แพ็คเกจ {}: SMS ไทย {} บาท/part, ต่างประเทศ {} บาท/part, เสียง {} บาท/นาที",
    rates.package_name, rates.sms_domestic, rates.sms_international, rates.voice);
for price in &rates.country_prices {
    println!("{} {:?} {}", price.country, price.route_type, price.price);
}

let senders = client.senders().list(None).await?;     // หรือ Some(RouteType::SmsDomestic)
for sender in &senders {
    println!("{:?} {} เริ่มต้น={}", sender.route_type, sender.name, sender.is_default);
}
```

**เงินเป็น `Satang` เสมอ** (`i64`, `100` = 1 บาท) `Display` แสดงเป็นบาททศนิยมสองตำแหน่ง (`1500.00`) ค่าดิบอยู่ที่ `.0` อย่าแปลงเป็น `f64` เพื่อคำนวณเงิน

ExaSMS ไม่มีการเติมเครดิตผ่าน API ติดต่อ ExaSMS เพื่อเติมเงิน

## จัดการ error

ทุก method คืน `Result<T, exasms::Error>`

| `Error` | เกิดเมื่อ |
| --- | --- |
| `Error::Api(ApiError)` | API ตอบ error (`code`, `name`, `message`) |
| `Error::Transport(_)` | เชื่อมต่อไม่ได้, timeout หรือได้ HTTP status ที่ไม่ใช่ 200 |
| `Error::Decode(_)` | response ไม่ใช่ JSON ที่ถูกต้อง |
| `Error::Config(_)` | ตั้งค่าผิด เช่น key ผิดรูปแบบ หรือ `ListQuery` ห่างเกิน 31 วัน |

**ตัดสินด้วย `code` เท่านั้น** `message` เป็นคำอธิบายภาษาอังกฤษที่อาจเปลี่ยนได้

```rust
use exasms::{Error, ErrorCode};

match client.sms().send(&request).await {
    Ok(sent) => { /* ... */ }
    Err(Error::Api(e)) => match e.code {
        ErrorCode::InsufficientCredit => notify_finance(),
        ErrorCode::SenderNotApproved => notify_admin("ยังไม่มีชื่อผู้ส่งที่อนุมัติ"),
        ErrorCode::AuthenticationFailed => panic!("API key ใช้ไม่ได้"),
        _ => tracing::warn!(code = e.code.code(), name = %e.name, "ExaSMS error"),
    },
    Err(e) if e.is_retryable() => retry_later(),
    Err(e) => return Err(e.into()),
}
```

error ที่พบบ่อยและสิ่งที่ควรทำ:

| `ErrorCode` | Code | ควรทำ |
| --- | --- | --- |
| `MissingField`, `InvalidInput` | 103, 102 | ข้อมูลใน request ไม่ครบหรือไม่ถูกต้อง แก้ request |
| `InvalidPhoneNumber` | 109 | ไม่มีเบอร์ไหนใช้ได้เลย |
| `TooManyRecipients` | 110 | แบ่ง request ให้ไม่เกิน 1,000 เบอร์ |
| `AuthenticationRequired`, `AuthenticationFailed` | 201, 204 | key ผิด ถูกเพิกถอน IP ไม่อยู่ในรายการที่อนุญาต หรือองค์กรถูกระงับ ห้าม retry |
| `RateLimitExceeded` | 206 | เรียกถี่เกิน รอแล้วลองใหม่ (SDK retry ให้ตาม [นโยบาย](#retry-และ-client_ref)) |
| `InsufficientCredit` | 902 | เครดิตไม่พอ ไม่มีอะไรถูกส่ง เติมเครดิตก่อน |
| `SenderNotApproved` | 903 | ไม่มีชื่อผู้ส่งที่อนุมัติแล้วสำหรับประเภทของผู้รับ หรือชื่อที่ระบุไม่ใช่ขององค์กร |
| `InvalidStateTransition` | 904 | เช่น ยกเลิก campaign ที่เริ่มส่งแล้ว |
| `VoiceNotAvailable` | 905 | ภาษาหรือชุดเสียงนี้ใช้ไม่ได้ |
| `ContentBlocked` | 906 | ข้อความถึงเบอร์ไทยมีคำต้องห้าม ดูคำที่พบด้วย [`check_text`](#ตรวจคำต้องห้ามก่อนส่ง) แล้วแก้ข้อความ |
| `Other(n)` | อื่นๆ | code ใหม่ที่ SDK เวอร์ชันนี้ยังไม่รู้จัก |

รายการ code ทั้งหมดอยู่ในเอกสาร API หัวข้อ "Error code"

## Retry และ `client_ref`

เครือข่ายอาจขาดหลังจาก ExaSMS ส่งข้อความไปแล้ว แต่ก่อนที่คุณจะได้คำตอบ ถ้าส่ง request เดิมซ้ำโดยไม่มีอะไรกันไว้ ผู้รับจะได้ SMS สองครั้งและเสียเงินสองครั้ง

`client_ref` กันเรื่องนี้: ถ้าส่ง request ที่มี `client_ref` เดิมด้วย key เดิมซ้ำ ExaSMS คืนผลของครั้งแรกพร้อม `is_replay: true` โดยไม่ส่งและไม่ตัดเครดิตซ้ำ (ผลที่คืนซ้ำไม่มี `skipped`)

- ใช้ค่าที่ไม่ซ้ำและผูกกับงานจริง เช่น เลขที่คำสั่งซื้อ หรือ `invoice-<id>-reminder-1` ยาวไม่เกิน 100 ตัวอักษร
- ค่าเดียวกันใช้กับคนละ key ได้

**นโยบาย retry ของ SDK** (ค่าเริ่มต้น 2 ครั้ง แบบ backoff)

| Request | Retry เมื่อ |
| --- | --- |
| `sms().send`, `sms().batch`, `voice().send` **ที่มี** `client_ref` | เครือข่ายล้ม, timeout, HTTP 5xx หรือ 429, `RateLimitExceeded`, `SystemMaintenance` |
| `sms().send`, `sms().batch`, `voice().send` **ที่ไม่มี** `client_ref` | ไม่ retry เลย (คืน error ให้คุณตัดสินเอง) |
| `campaigns().cancel` | ไม่ retry เลย เพราะถ้าคำตอบแรกหายไประหว่างทาง ครั้งที่สองจะได้ `InvalidStateTransition` ทั้งที่ยกเลิกสำเร็จแล้ว |
| endpoint อื่นทั้งหมด (อ่านอย่างเดียวและ estimate) | เครือข่ายล้ม, timeout, HTTP 5xx หรือ 429, `RateLimitExceeded`, `SystemMaintenance` |

รอ 0.5 วินาทีก่อน retry ครั้งแรก แล้วนานขึ้นเท่าตัวทุกครั้ง (ไม่เกิน 8 วินาที) error อื่น เช่น `InsufficientCredit` หรือ `InvalidInput` ไม่ retry เพราะส่งซ้ำก็ได้ผลเดิม ปิด retry ทั้งหมดได้ด้วย `.max_retries(0)`

## Key ทดสอบ

key ที่ขึ้นต้นด้วย `exk_test_` ตรวจทุกอย่างเหมือน key จริง (เบอร์ ชื่อผู้ส่ง ราคา rate limit `client_ref`) แต่:

- ไม่ส่งข้อความออกจริงและไม่ตัดเครดิต `cost` ยังคำนวณตามแพ็คเกจราคาจริง
- ข้อความเปลี่ยนสถานะเหมือนจริงภายในไม่กี่วินาที (`Queued` → `Sending` → `Sent` → `Delivered`) และ callback ถูกส่งเหมือนจริง
- `is_test` เป็น `true` ทั้งใน `SendResult` และใน `Message` ข้อความทดสอบไม่นับในรายงานและใบแจ้งยอด
- ส่งได้ไม่เกิน 1,000 ข้อความทดสอบต่อวันต่อองค์กร เกินแล้วได้ `RateLimitExceeded`
- ชื่อผู้ส่งยังต้องได้รับอนุมัติเหมือนส่งจริง

ส่งถึงเบอร์เหล่านี้เพื่อลองกรณีที่ส่งไม่สำเร็จ เบอร์อื่นทุกเบอร์ได้ `Delivered`

| เบอร์ | สถานะสุดท้าย |
| --- | --- |
| `+66800000001` | `Failed` |
| `+66800000002` | `Rejected` |
| `+66800000003` | `Expired` |

ตรวจในโค้ดได้ด้วย `client.is_test()` เช่น กันไม่ให้ระบบ production เริ่มทำงานด้วย key ทดสอบโดยไม่ตั้งใจ

## ความปลอดภัย

- ห้ามใส่ API key ในแอปมือถือ หน้าเว็บ หรือ repository เรียก ExaSMS จาก server ของคุณเท่านั้น
- ถ้า key รั่ว ให้เพิกถอนในหน้า API keys แล้วสร้างใหม่ key ที่เพิกถอนแล้วใช้ไม่ได้ทันที
- จำกัด IP ที่อนุญาตให้ key ถ้า server ของคุณมี IP คงที่
- ตรวจลายเซ็นของ callback ทุกครั้งก่อนเชื่อข้อมูลใน body
- crate นี้ไม่ log key, callback secret, เบอร์โทร หรือเนื้อความ และ `Debug` ของ `Client` แสดงแค่ `exk_live_…` หรือ `exk_test_…` ระวังอย่า log สิ่งเหล่านี้ในโค้ดของคุณเอง

## คำถามที่พบบ่อย

**ได้ `AuthenticationFailed` ทั้งที่ key ถูก**
ตรวจว่า key ยังไม่ถูกเพิกถอน, IP ของ server อยู่ในรายการที่อนุญาตของ key (ถ้าตั้งไว้) และองค์กรไม่ได้ถูกระงับ ทุกกรณีได้ error เดียวกันเพื่อความปลอดภัย

**ส่งแล้วไม่มี error แต่บางเบอร์ไม่ได้รับ**
ดู `sent.skipped` ก่อน แล้วดูสถานะของแต่ละข้อความด้วย `messages().status()` หรือ callback ข้อความที่ได้ `Failed` มีเหตุผลใน `error`

**ทำไม `cost` ของข้อความภาษาไทยแพงกว่าที่คิด**
ข้อความภาษาไทยเป็น UCS-2 ได้แค่ 70 ตัวอักษรต่อ part (67 ถ้ามีหลาย part) ใช้ `estimate` ดู `part` และ `encoding` ก่อนส่ง

**ส่งพร้อมกันหลายพันเบอร์อย่างไร**
รวมเบอร์ไว้ใน request เดียว (สูงสุด 1,000 เบอร์ต่อ request) แทนการเรียกทีละเบอร์ ถ้าเนื้อความต่างกันใช้ `SmsBatch` และใส่ `client_ref` คนละค่าในแต่ละ request

**เจอค่า `Unknown(...)` หรือ `ErrorCode::Other(...)`**
ExaSMS เพิ่มค่าใหม่ใน API แล้ว แต่ SDK เวอร์ชันที่ใช้ยังไม่รู้จัก โปรแกรมยังทำงานต่อได้ อัปเดต crate เป็นเวอร์ชันล่าสุดเพื่อให้ได้ค่าที่มีชื่อ

**ใช้กับ runtime อื่นที่ไม่ใช่ tokio ได้ไหม**
`Client` ใช้ `reqwest` ซึ่งต้องการ tokio runtime ส่วน module `webhook` ไม่ต้องใช้ runtime ใดเลย
