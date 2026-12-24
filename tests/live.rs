//! Calls the real ExaSMS API with a **test key**: nothing reaches a phone or
//! uses credit. Ignored by default; run with
//!
//! ```bash
//! EXASMS_TEST_KEY=exk_test_xxxxxxxx cargo test --test live -- --ignored --test-threads 1
//! ```
//!
//! `EXASMS_BASE_URL` changes the API address. The organization of the key
//! needs an approved sender name for Thai numbers; when none is the default,
//! the tests use the first one from `senders().list()`.
#![cfg(feature = "client")]

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use exasms::message::{ListQuery, StatusQuery};
use exasms::sms::{SmsBatch, SmsSend};
use exasms::types::{MessageState, RouteType, SkipReason};
use exasms::{Client, ErrorCode};

fn client() -> Client {
    let key =
        std::env::var("EXASMS_TEST_KEY").expect("set EXASMS_TEST_KEY to a test key (exk_test_...)");
    assert!(
        key.starts_with("exk_test_"),
        "live tests run only with a test key (exk_test_...)"
    );
    let mut builder = Client::builder(key).user_agent("exasms-rust-live-test");
    if let Ok(url) = std::env::var("EXASMS_BASE_URL") {
        builder = builder.base_url(url);
    }
    let client = builder.build().unwrap();
    assert!(client.is_test());
    client
}

/// The approved sender name for Thai numbers to set on a request, or `None`
/// when the organization has a default one.
async fn domestic_sender(client: &Client) -> Option<String> {
    let senders = client
        .senders()
        .list(Some(RouteType::SmsDomestic))
        .await
        .unwrap();
    assert!(
        !senders.is_empty(),
        "the key's organization needs an approved sender name for Thai numbers"
    );
    if senders.iter().any(|s| s.is_default) {
        None
    } else {
        Some(senders[0].name.clone())
    }
}

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64
}

#[tokio::test]
#[ignore]
async fn reads_credit_senders_and_voices() {
    let client = client();
    client.credit().balance().await.unwrap();
    client.credit().rates(None).await.unwrap();
    client.senders().list(None).await.unwrap();
    client.voice().voices(None).await.unwrap();
}

#[tokio::test]
#[ignore]
async fn finds_blocked_words() {
    let client = client();
    let words = client.sms().blocked_words().await.unwrap();
    let passed = client.sms().check_text("hello").await.unwrap();
    assert!(passed.is_passed && passed.blocked_words.is_empty());
    if let Some(word) = words.first() {
        let failed = client.sms().check_text(word).await.unwrap();
        assert!(!failed.is_passed);
        assert!(failed.blocked_words.contains(word));
    }
}

#[tokio::test]
#[ignore]
async fn sends_replays_and_reports_status() {
    let client = client();
    let client_ref = format!("exasms-rust-live-{}", now());
    // +66800000001 always ends as `failed` with a test key.
    let mut request = SmsSend::new(
        ["+66800000001", "0812345678", "not a number"],
        "exasms-rust live test",
    )
    .client_ref(&client_ref);
    if let Some(sender) = domestic_sender(&client).await {
        request = request.sender_domestic(sender);
    }

    let estimate = client.sms().estimate(&request).await.unwrap();
    assert_eq!(estimate.recipient, 2);
    assert_eq!(estimate.skipped.len(), 1);

    let sent = match client.sms().send(&request).await {
        Ok(sent) => sent,
        Err(e) if e.code() == Some(ErrorCode::SenderNotApproved) => {
            panic!("the key's organization needs an approved sender name")
        }
        Err(e) => panic!("{e}"),
    };
    assert!(sent.is_test);
    assert!(!sent.is_replay);
    assert_eq!(sent.messages.len(), 2);
    assert_eq!(sent.skipped[0].reason, SkipReason::Invalid);
    assert_eq!(sent.client_ref.as_deref(), Some(client_ref.as_str()));

    let again = client.sms().send(&request).await.unwrap();
    assert!(
        again.is_replay,
        "the same client_ref returns the first result"
    );
    assert_eq!(again.campaign_uid, sent.campaign_uid);

    // A test key moves the states within seconds.
    let failing = sent
        .messages
        .iter()
        .find(|m| m.to == "+66800000001")
        .unwrap()
        .uid
        .clone();
    let mut state = MessageState::Queued;
    for _ in 0..30 {
        tokio::time::sleep(Duration::from_secs(1)).await;
        let page = client
            .messages()
            .status(&StatusQuery::messages([&failing]))
            .await
            .unwrap();
        state = page.messages[0].state.clone();
        if !state.is_pending() {
            assert!(
                page.messages[0]
                    .events
                    .as_ref()
                    .is_some_and(|e| !e.is_empty())
            );
            break;
        }
    }
    assert_eq!(state, MessageState::Failed);

    let page = client
        .messages()
        .list(&ListQuery::new(now() - 3600, now() + 60))
        .await
        .unwrap();
    assert!(
        page.messages
            .iter()
            .any(|m| m.campaign_uid == sent.campaign_uid)
    );
}

#[tokio::test]
#[ignore]
async fn batch_estimate_and_schedule_cancel() {
    let client = client();
    let sender = domestic_sender(&client).await;
    let mut batch = SmsBatch::new()
        .message("0812345678", "one")
        .message("0898765432", "")
        .message("0812345678", "again");
    if let Some(sender) = &sender {
        batch = batch.sender_domestic(sender);
    }
    let estimate = client.sms().estimate_batch(&batch).await.unwrap();
    assert_eq!(estimate.recipient, 1);
    let reasons: Vec<_> = estimate
        .skipped
        .iter()
        .map(|s| (s.index, s.reason.clone()))
        .collect();
    assert!(
        reasons.contains(&(Some(1), SkipReason::Empty)),
        "{reasons:?}"
    );
    assert!(
        reasons.contains(&(Some(2), SkipReason::Duplicate)),
        "{reasons:?}"
    );

    let mut request = SmsSend::new(["0812345678"], "scheduled")
        .schedule_at(now() + 3600)
        .client_ref(format!("exasms-rust-live-cancel-{}", now()));
    if let Some(sender) = sender {
        request = request.sender_domestic(sender);
    }
    let sent = client.sms().send(&request).await.unwrap();
    let cancelled = client.campaigns().cancel(&sent.campaign_uid).await.unwrap();
    assert_eq!(cancelled.campaign_uid, sent.campaign_uid);
    let e = client
        .campaigns()
        .cancel(&sent.campaign_uid)
        .await
        .unwrap_err();
    assert_eq!(e.code(), Some(ErrorCode::InvalidStateTransition));
}
