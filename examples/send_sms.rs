//! Estimates and sends one SMS.
//!
//! ```bash
//! EXASMS_API_KEY=exk_test_xxxxxxxx cargo run --example send_sms -- 0812345678 "Hello from ExaSMS"
//! ```

use exasms::sms::SmsSend;
use exasms::{Error, ErrorCode};

#[tokio::main]
async fn main() -> Result<(), Error> {
    let mut args = std::env::args().skip(1);
    let to = args.next().unwrap_or_else(|| "0812345678".into());
    let body = args.next().unwrap_or_else(|| "Hello from ExaSMS".into());

    let client = exasms::Client::from_env()?;
    // A reference of your own makes the request safe to send again.
    let client_ref = format!("example-{}", std::process::id());
    let request = SmsSend::new([to], body).client_ref(client_ref);

    let estimate = client.sms().estimate(&request).await?;
    println!(
        "{} part(s), {} THB, credit {} THB",
        estimate.part, estimate.cost, estimate.balance
    );
    if !estimate.is_enough {
        println!("Not enough credit");
        return Ok(());
    }

    match client.sms().send(&request).await {
        Ok(sent) => {
            println!(
                "Campaign {} ({}), cost {} THB, test key: {}",
                sent.campaign_uid, sent.campaign_state, sent.cost, sent.is_test
            );
            for message in &sent.messages {
                println!("  {} -> {} ({})", message.to, message.uid, message.state);
            }
            for skipped in &sent.skipped {
                println!("  skipped {}: {}", skipped.to, skipped.reason);
            }
        }
        Err(Error::Api(e)) if e.code == ErrorCode::SenderNotApproved => {
            println!("Ask ExaSMS to approve a sender name first")
        }
        Err(e) => return Err(e),
    }
    Ok(())
}
