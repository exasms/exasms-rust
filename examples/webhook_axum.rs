//! Receives ExaSMS callbacks with axum.
//!
//! ```bash
//! EXASMS_CALLBACK_SECRET=whsec_xxxxxxxx cargo run --example webhook_axum
//! ```
//!
//! Then set `https://<your host>/exasms/callback` as the callback URL of the
//! API key in the ExaSMS portal (it must be a public https:// address).

use std::collections::HashSet;
use std::sync::{Arc, Mutex};

use axum::Router;
use axum::body::Bytes;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::routing::post;
use exasms::webhook::{self, Event};

#[derive(Clone)]
struct AppState {
    secret: Arc<String>,
    /// Delivery uids already handled. Keep them in your database instead.
    seen: Arc<Mutex<HashSet<String>>>,
}

async fn callback(State(state): State<AppState>, headers: HeaderMap, body: Bytes) -> StatusCode {
    let signature = headers
        .get(webhook::SIGNATURE_HEADER)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    let event = match webhook::verify_event(&state.secret, signature, &body) {
        Ok(event) => event,
        Err(e) => {
            eprintln!("refused a callback: {e}");
            return StatusCode::BAD_REQUEST;
        }
    };
    if !state
        .seen
        .lock()
        .unwrap()
        .insert(event.delivery_uid().to_string())
    {
        return StatusCode::NO_CONTENT; // a retry of a callback already handled
    }
    match event {
        Event::MessageStatus(event) => {
            let message = &event.message;
            println!(
                "message {} (ref {:?}) is {} at {}{}",
                message.uid,
                message.client_ref,
                message.state,
                event.stamp,
                if message.error.is_empty() {
                    String::new()
                } else {
                    format!(": {}", message.error)
                }
            );
        }
        Event::Test(event) => println!("test callback: {}", event.message),
        other => println!("callback {}", other.delivery_uid()),
    }
    StatusCode::NO_CONTENT
}

#[tokio::main]
async fn main() {
    let secret = std::env::var("EXASMS_CALLBACK_SECRET").expect("set EXASMS_CALLBACK_SECRET");
    let state = AppState {
        secret: Arc::new(secret),
        seen: Arc::default(),
    };
    let app = Router::new()
        .route("/exasms/callback", post(callback))
        .with_state(state);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:3000")
        .await
        .unwrap();
    println!("listening on http://127.0.0.1:3000/exasms/callback");
    axum::serve(listener, app).await.unwrap();
}
