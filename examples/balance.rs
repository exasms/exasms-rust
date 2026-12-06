//! Prints the credit balance and the price package.
//!
//! ```bash
//! EXASMS_API_KEY=exk_test_xxxxxxxx cargo run --example balance
//! ```

#[tokio::main]
async fn main() -> Result<(), exasms::Error> {
    let client = exasms::Client::from_env()?;

    let balance = client.credit().balance().await?;
    println!("Credit: {} THB", balance.balance);

    let rates = client.credit().rates(None).await?;
    println!("Package: {}", rates.package_name);
    println!(
        "  SMS to Thai numbers:  {} THB per part",
        rates.sms_domestic
    );
    println!(
        "  SMS to other numbers: {} THB per part",
        rates.sms_international
    );
    println!("  Voice:                {} THB per minute", rates.voice);
    for price in &rates.country_prices {
        println!(
            "  {} {}: {} THB",
            price.country, price.route_type, price.price
        );
    }

    for sender in client.senders().list(None).await? {
        println!(
            "Sender {} ({}){}",
            sender.name,
            sender.route_type,
            if sender.is_default { ", default" } else { "" }
        );
    }
    Ok(())
}
