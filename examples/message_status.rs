//! Prints the status of a campaign, or every failed message of the last day.
//!
//! ```bash
//! EXASMS_API_KEY=exk_test_xxxxxxxx cargo run --example message_status -- <campaign uid>
//! EXASMS_API_KEY=exk_test_xxxxxxxx cargo run --example message_status
//! ```

use std::time::{SystemTime, UNIX_EPOCH};

use exasms::message::{ListQuery, StatusQuery};
use exasms::types::MessageState;

#[tokio::main]
async fn main() -> Result<(), exasms::Error> {
    let client = exasms::Client::from_env()?;

    if let Some(campaign_uid) = std::env::args().nth(1) {
        let mut page_number = 1;
        loop {
            let page = client
                .messages()
                .status(&StatusQuery::campaign(&campaign_uid).page(page_number))
                .await?;
            for message in &page.messages {
                println!("{} {} {}", message.uid, message.to, message.state);
                for event in message.events.iter().flatten() {
                    println!("    {} {} {}", event.stamp, event.state, event.error);
                }
            }
            if !page.is_more {
                break;
            }
            page_number += 1;
        }
        return Ok(());
    }

    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let mut pages = client
        .messages()
        .pages(ListQuery::new(now - 24 * 3600, now + 1).state(MessageState::Failed));
    while let Some(page) = pages.next().await? {
        for message in &page.messages {
            println!("{} {} {}", message.uid, message.to, message.error);
        }
    }
    Ok(())
}
