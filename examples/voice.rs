//! Lists the Thai voices and calls one number.
//!
//! ```bash
//! EXASMS_API_KEY=exk_test_xxxxxxxx cargo run --example voice -- 0812345678
//! ```

use exasms::voice::VoiceSend;

#[tokio::main]
async fn main() -> Result<(), exasms::Error> {
    let to = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "0812345678".into());
    let client = exasms::Client::from_env()?;

    let voices = client.voice().voices(Some("th-TH")).await?;
    for voice in &voices {
        println!("{} {} {}", voice.code, voice.language, voice.name);
    }

    let request = VoiceSend::with_language([to], "รหัสของคุณคือ 1 2 3 4", "th-TH")
        .client_ref(format!("example-call-{}", std::process::id()));
    let estimate = client.voice().estimate(&request).await?;
    println!(
        "Holds {} minute(s), {} THB",
        estimate.minute_hold, estimate.cost
    );

    let sent = client.voice().send(&request).await?;
    println!("Campaign {}", sent.campaign_uid);
    Ok(())
}
