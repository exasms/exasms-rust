//! The client against a mock API on 127.0.0.1: headers, envelope, retries, and paging.
#![cfg(feature = "client")]

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::Router;
use axum::body::Bytes;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode, Uri};
use exasms::message::ListQuery;
use exasms::sms::SmsSend;
use exasms::{Client, Error, ErrorCode, Satang};
use serde_json::{Value, json};

#[derive(Debug, Clone)]
struct Seen {
    path: String,
    headers: HeaderMap,
    body: Value,
}

#[derive(Clone, Default)]
struct Mock {
    answers: Arc<Mutex<VecDeque<(u16, Value, Duration)>>>,
    seen: Arc<Mutex<Vec<Seen>>>,
}

impl Mock {
    fn answer(&self, status: u16, body: Value) -> &Mock {
        self.answers
            .lock()
            .unwrap()
            .push_back((status, body, Duration::ZERO));
        self
    }

    fn answer_late(&self, delay: Duration, body: Value) -> &Mock {
        self.answers.lock().unwrap().push_back((200, body, delay));
        self
    }

    fn seen(&self) -> Vec<Seen> {
        self.seen.lock().unwrap().clone()
    }
}

async fn handle(
    State(mock): State<Mock>,
    uri: Uri,
    headers: HeaderMap,
    body: Bytes,
) -> (StatusCode, String) {
    mock.seen.lock().unwrap().push(Seen {
        path: uri.path().to_string(),
        headers,
        body: serde_json::from_slice(&body).unwrap_or(Value::Null),
    });
    let (status, body, delay) = mock.answers.lock().unwrap().pop_front().unwrap_or((
        500,
        json!("no answer queued"),
        Duration::ZERO,
    ));
    tokio::time::sleep(delay).await;
    (StatusCode::from_u16(status).unwrap(), body.to_string())
}

async fn start() -> (Mock, Client) {
    let mock = Mock::default();
    let app = Router::new().fallback(handle).with_state(mock.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let client = Client::builder("exk_test_abc123")
        .base_url(format!("http://{address}/v1"))
        .retry_delay(Duration::from_millis(10))
        .timeout(Duration::from_secs(5))
        .user_agent("tests/1.0")
        .build()
        .unwrap();
    (mock, client)
}

fn ok(data: Value) -> Value {
    json!({"int_status": 1, "jso_data": data})
}

fn api_error(code: i64, name: &str) -> Value {
    json!({"int_status": 0, "int_error_code": code, "txt_error_name": name, "txt_message": "Something about it."})
}

fn send_result() -> Value {
    ok(
        json!({"txt_campaign_uid": "CMP", "txt_channel": "sms", "txt_campaign_state": "sending", "int_cost": 35, "jsa_message": [], "jsa_skipped": []}),
    )
}

#[tokio::test]
async fn sends_the_key_and_json_and_reads_the_data() {
    let (mock, client) = start().await;
    mock.answer(200, ok(json!({"int_balance": 150_000})));
    let balance = client.credit().balance().await.unwrap();
    assert_eq!(balance.balance, Satang(150_000));

    let seen = &mock.seen()[0];
    assert_eq!(seen.path, "/v1/credit/balance");
    assert_eq!(seen.headers["authorization"], "Bearer exk_test_abc123");
    assert_eq!(seen.headers["content-type"], "application/json");
    let agent = seen.headers["user-agent"].to_str().unwrap();
    assert!(
        agent.starts_with("exasms-rust/") && agent.ends_with(" tests/1.0"),
        "{agent}"
    );
    assert_eq!(seen.body, json!({}));
}

#[tokio::test]
async fn checks_a_text_for_blocked_words() {
    let (mock, client) = start().await;
    mock.answer(
        200,
        ok(json!({"is_passed": false, "jsa_blocked_word": ["แทงบอล"]})),
    )
    .answer(200, ok(json!({"is_passed": true, "jsa_blocked_word": []})))
    .answer(200, api_error(2, "SystemMaintenance"))
    .answer(200, ok(json!({"jsa_word": ["คาสิโน", "แทงบอล"]})));
    let failed = client.sms().check_text("เว็บแทงบอล").await.unwrap();
    assert!(!failed.is_passed);
    assert_eq!(failed.blocked_words, ["แทงบอล"]);
    let passed = client.sms().check_text("hello").await.unwrap();
    assert!(passed.is_passed && passed.blocked_words.is_empty());
    // Read only, so a temporary error is retried.
    let words = client.sms().blocked_words().await.unwrap();
    assert_eq!(words, ["คาสิโน", "แทงบอล"]);

    let seen = mock.seen();
    assert_eq!(seen[0].path, "/v1/sms/check_text");
    assert_eq!(seen[0].body, json!({"txt_body": "เว็บแทงบอล"}));
    assert_eq!(seen[2].path, "/v1/sms/blocked_words");
    assert_eq!(seen.len(), 4);
}

#[tokio::test]
async fn tells_when_the_system_sets_the_sender_name() {
    let (mock, client) = start().await;
    mock.answer(200, ok(json!({"jsa_sender": [], "is_system_sender": true})))
        .answer(200, ok(json!({"jsa_sender": []})));
    assert!(client.senders().is_set_by_system().await.unwrap());
    // A server that does not have the field yet.
    assert!(!client.senders().is_set_by_system().await.unwrap());
}

#[tokio::test]
async fn an_api_error_keeps_its_code() {
    let (mock, client) = start().await;
    mock.answer(200, api_error(902, "InsufficientCredit"));
    let e = client
        .sms()
        .send(&SmsSend::new(["0812345678"], "hi").client_ref("r1"))
        .await
        .unwrap_err();
    let Error::Api(api) = &e else { panic!("{e:?}") };
    assert_eq!(api.code, ErrorCode::InsufficientCredit);
    assert_eq!(api.message, "Something about it.");
    assert!(!e.is_retryable());
    assert_eq!(
        mock.seen().len(),
        1,
        "an error that will not change is not retried"
    );
}

#[tokio::test]
async fn sending_without_a_client_ref_is_never_retried() {
    let (mock, client) = start().await;
    mock.answer(503, json!("busy")).answer(200, send_result());
    let e = client
        .sms()
        .send(&SmsSend::new(["0812345678"], "hi"))
        .await
        .unwrap_err();
    assert_eq!(
        e.to_string(),
        "exasms: the ExaSMS API answered with HTTP 503"
    );
    assert!(matches!(&e, Error::Transport(t) if t.status() == Some(503)));
    assert_eq!(mock.seen().len(), 1);
}

#[tokio::test]
async fn sending_with_a_client_ref_is_retried() {
    let (mock, client) = start().await;
    mock.answer(503, json!("busy"))
        .answer(200, api_error(206, "RateLimitExceeded"))
        .answer(200, send_result());
    let sent = client
        .sms()
        .send(&SmsSend::new(["0812345678"], "hi").client_ref("order-1"))
        .await
        .unwrap();
    assert_eq!(sent.campaign_uid, "CMP");
    let seen = mock.seen();
    assert_eq!(seen.len(), 3);
    assert!(
        seen.iter()
            .all(|s| s.body["txt_client_ref"] == "order-1" && s.path == "/v1/sms/send")
    );
}

#[tokio::test]
async fn retries_stop_at_max_retries() {
    let (mock, client) = start().await;
    for _ in 0..5 {
        mock.answer(502, json!("bad gateway"));
    }
    assert!(client.credit().rates(None).await.is_err());
    assert_eq!(mock.seen().len(), 3, "the first try and two retries");
}

#[tokio::test]
async fn no_retries_when_turned_off() {
    let (mock, client) = start().await;
    let client = Client::builder("exk_live_abc123")
        .base_url(client.base_url())
        .max_retries(0)
        .build()
        .unwrap();
    mock.answer(502, json!("bad gateway"))
        .answer(200, ok(json!({"int_balance": 1})));
    assert!(client.credit().balance().await.is_err());
    assert_eq!(mock.seen().len(), 1);
}

#[tokio::test]
async fn cancelling_is_never_retried() {
    let (mock, client) = start().await;
    mock.answer(503, json!("busy")).answer(
        200,
        ok(json!({"txt_campaign_uid": "CMP", "int_refund": 35})),
    );
    assert!(client.campaigns().cancel("CMP").await.is_err());
    assert_eq!(mock.seen().len(), 1);
    assert_eq!(mock.seen()[0].body, json!({"txt_campaign_uid": "CMP"}));
}

#[tokio::test]
async fn a_slow_answer_is_a_timeout() {
    let (mock, client) = start().await;
    let client = Client::builder("exk_test_abc123")
        .base_url(client.base_url())
        .timeout(Duration::from_millis(100))
        .max_retries(0)
        .build()
        .unwrap();
    mock.answer_late(Duration::from_secs(2), ok(json!({"int_balance": 1})));
    let e = client.credit().balance().await.unwrap_err();
    assert!(matches!(&e, Error::Transport(t) if t.is_timeout()), "{e:?}");
    assert!(e.is_retryable());
}

#[tokio::test]
async fn the_pager_goes_through_every_page() {
    let (mock, client) = start().await;
    let message = json!({"txt_uid": "M1", "txt_state": "failed", "int_stamp": 10});
    mock.answer(
        200,
        ok(json!({"jsa_message": [message], "int_page": 1, "int_page_size": 1, "is_more": true})),
    )
    .answer(
        200,
        ok(json!({"jsa_message": [message], "int_page": 2, "int_page_size": 1, "is_more": false})),
    );
    let mut pages = client.messages().pages(ListQuery::new(0, 100));
    let mut count = 0;
    while let Some(page) = pages.next().await.unwrap() {
        count += page.messages.len();
    }
    assert_eq!(count, 2);
    assert!(pages.next().await.unwrap().is_none());
    let pages_asked: Vec<_> = mock
        .seen()
        .iter()
        .map(|s| s.body["int_page"].clone())
        .collect();
    assert_eq!(pages_asked, [json!(1), json!(2)]);

    let e = client
        .messages()
        .list(&ListQuery::new(0, 40 * 24 * 3600))
        .await
        .unwrap_err();
    assert!(matches!(e, Error::Config(_)));
    assert_eq!(mock.seen().len(), 2, "a range that is too long is not sent");
}
