//! Pairing: a new device trades a short code from the server's log for its own access key, so
//! nobody has to copy the long key by hand. A code works until a device uses it; then the log gets
//! a fresh one. Guessing is too slow to work: the server answers one wrong code per second.

use std::{
    fmt::{self, Write as _},
    sync::Arc,
    time::Duration,
};

use axum::{Json, Router, extract::State, routing::post};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::SqlitePool;
use subtle::ConstantTimeEq;
use tokio::sync::Mutex;

use crate::{
    api::{new_id, required},
    error::ApiError,
};

/// No 0/O or 1/I, so a code read from a log can't be mistyped that way. 32 letters divide 256,
/// so every letter is equally likely.
const ALPHABET: &[u8; 32] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
const LENGTH: usize = 8;
/// How long a wrong code holds up every pairing attempt. With 32^8 (about 10^12) codes, guessing
/// at one per second would take tens of thousands of years.
const WRONG_CODE_DELAY: Duration = Duration::from_secs(1);
const WRONG_CODE: &str = "that pairing code is wrong. Use the newest one in the server's log";

/// The current pairing code.
pub struct Code {
    letters: String,
}

impl Code {
    /// A new random code.
    #[must_use]
    pub fn new() -> Self {
        let letters = random_bytes::<LENGTH>()
            .iter()
            .map(|byte| char::from(ALPHABET[usize::from(byte % 32)]))
            .collect();
        Self { letters }
    }

    /// Writes the code to the server's log, where the owner copies it from.
    pub fn announce(&self) {
        tracing::info!(
            "Pairing code for a new device: {self}. In the app, open Settings > Server and enter this server's address and this code."
        );
    }
}

impl Default for Code {
    fn default() -> Self {
        Self::new()
    }
}

/// Shows the code the way people type it: `ABCD-2345`.
impl fmt::Display for Code {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (first, second) = self.letters.split_at(LENGTH / 2);
        write!(f, "{first}-{second}")
    }
}

#[derive(Clone)]
struct Pairing {
    db: SqlitePool,
    /// Every attempt holds this lock, so wrong guesses queue up behind the delay.
    code: Arc<Mutex<Option<Code>>>,
}

#[derive(Deserialize)]
struct PairRequest {
    code: String,
    /// The device, as the server lists it, for example the computer's name.
    name: String,
}

#[derive(Serialize)]
struct Paired {
    key: String,
}

pub fn router(db: SqlitePool, code: Option<Code>) -> Router {
    Router::new()
        .route("/pair", post(pair))
        .with_state(Pairing {
            db,
            code: Arc::new(Mutex::new(code)),
        })
}

/// Trades the pairing code for a new device key. The key is shown only here; the server keeps
/// just its hash.
async fn pair(
    State(pairing): State<Pairing>,
    Json(request): Json<PairRequest>,
) -> Result<Json<Paired>, ApiError> {
    let name = required("name", &request.name, 100)?;
    let sent: String = request
        .code
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_uppercase())
        .collect();

    let mut slot = pairing.code.lock().await;
    let Some(code) = slot.as_ref() else {
        return Err(ApiError::Forbidden(WRONG_CODE));
    };
    // Constant time, so response timing reveals nothing about the code.
    if !bool::from(sent.as_bytes().ct_eq(code.letters.as_bytes())) {
        tokio::time::sleep(WRONG_CODE_DELAY).await;
        return Err(ApiError::Forbidden(WRONG_CODE));
    }

    let key = hex(&random_bytes::<32>());
    sqlx::query("INSERT INTO devices (id, name, key_hash) VALUES (?1, ?2, ?3)")
        .bind(new_id())
        .bind(name)
        .bind(key_hash(&key))
        .execute(&pairing.db)
        .await?;
    // The used code is gone; the next device gets a fresh one from the log.
    let next = Code::new();
    next.announce();
    *slot = Some(next);
    Ok(Json(Paired { key }))
}

/// How a device key is stored: SHA-256 in hex. The keys are random, so no slow hash is needed.
#[must_use]
pub fn key_hash(key: &str) -> String {
    hex(&Sha256::digest(key.as_bytes()))
}

fn hex(bytes: &[u8]) -> String {
    bytes
        .iter()
        .fold(String::with_capacity(bytes.len() * 2), |mut out, byte| {
            // Writing to a String can't fail.
            let _ = write!(out, "{byte:02x}");
            out
        })
}

fn random_bytes<const N: usize>() -> [u8; N] {
    let mut bytes = [0; N];
    getrandom::fill(&mut bytes).expect("the system's random source failed");
    bytes
}
