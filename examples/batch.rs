//! Sends a different text to each recipient in one request.
//!
//! ```bash
//! EXASMS_API_KEY=exk_test_xxxxxxxx cargo run --example batch
//! ```

use exasms::sms::SmsBatch;

#[tokio::main]
async fn main() -> Result<(), exasms::Error> {
    let client = exasms::Client::from_env()?;
    let parcels = [
        ("0812345678", "TH123"),
        ("0898765432", "TH124"),
        ("not a number", "TH125"),
    ];

    let request = SmsBatch::new()
        .messages(
            parcels
                .iter()
                .map(|(to, parcel)| (*to, format!("Parcel {parcel} has shipped."))),
        )
        .client_ref(format!("example-batch-{}", std::process::id()));

    let sent = client.sms().batch(&request).await?;
    for message in &sent.messages {
        let parcel = message
            .index
            .and_then(|i| parcels.get(i as usize))
            .map(|p| p.1)
            .unwrap_or("?");
        println!("{parcel}: {} ({})", message.uid, message.state);
    }
    for skipped in &sent.skipped {
        let parcel = skipped
            .index
            .and_then(|i| parcels.get(i as usize))
            .map(|p| p.1)
            .unwrap_or("?");
        println!("{parcel}: skipped, {}", skipped.reason);
    }
    println!("Cost: {} THB", sent.cost);
    Ok(())
}
