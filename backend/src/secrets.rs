//! One-time secret notes. The server stores opaque ciphertext: encryption and
//! decryption happen in the browser, and the key never leaves the share link's
//! URL fragment.

use axum::extract::{Path, State};
use axum::http::header;
use axum::response::{IntoResponse, Response};
use axum::{Extension, Json};
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use serde::Deserialize;
use serde_json::json;

use crate::auth::{self, UserId};
use crate::db;
use crate::error::{ApiError, ApiResult};
use crate::AppState;

const MAX_CIPHERTEXT_CHARS: usize = 64 * 1024;
/// AES-GCM framing: 12-byte IV + 16-byte tag around at least one byte.
const MIN_CIPHERTEXT_BYTES: usize = 12 + 16 + 1;
const MIN_TTL_SECS: i64 = 60;
const MAX_TTL_SECS: i64 = 7 * 24 * 60 * 60;

#[derive(Debug, Deserialize)]
pub struct CreateSecret {
    ciphertext: String,
    ttl_secs: i64,
    /// Proof derived from the passphrase, when the sender set one.
    auth: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
pub struct RevealSecret {
    auth: Option<String>,
}

pub async fn create(
    State(state): State<AppState>,
    Extension(user): Extension<UserId>,
    Json(input): Json<CreateSecret>,
) -> ApiResult<Json<serde_json::Value>> {
    if !(MIN_TTL_SECS..=MAX_TTL_SECS).contains(&input.ttl_secs) {
        return Err(ApiError::BadRequest(
            "Expiry must be between 1 minute and 7 days.".into(),
        ));
    }
    if input.ciphertext.len() > MAX_CIPHERTEXT_CHARS {
        return Err(ApiError::BadRequest("That secret is too long.".into()));
    }
    match URL_SAFE_NO_PAD.decode(&input.ciphertext) {
        Ok(bytes) if bytes.len() >= MIN_CIPHERTEXT_BYTES => {}
        _ => return Err(ApiError::BadRequest("Malformed ciphertext.".into())),
    }
    if let Some(auth) = &input.auth {
        match URL_SAFE_NO_PAD.decode(auth) {
            Ok(bytes) if bytes.len() == 32 => {}
            _ => return Err(ApiError::BadRequest("Malformed passphrase proof.".into())),
        }
    }

    let now = db::now_ms();
    sweep(&state, now, None).await;

    let id = auth::new_token()?;
    let expires_at = now + input.ttl_secs * 1000;
    sqlx::query(
        "INSERT INTO secrets (id, user_id, ciphertext, expires_at, created_at, auth_hash)
         VALUES (?, ?, ?, ?, ?, ?)",
    )
    .bind(&id)
    .bind(&user.0)
    .bind(&input.ciphertext)
    .bind(expires_at)
    .bind(now)
    .bind(input.auth.as_deref().map(auth::hash_token))
    .execute(&state.db)
    .await?;
    Ok(Json(json!({ "id": id, "expires_at": expires_at })))
}

/// Deletes expired notes, and the note `spent` if a reveal has used it up.
/// Both deletes are index lookups (expires_at, primary key). Best effort:
/// such rows are already unreadable, so a failure here must not fail the
/// request, least of all a reveal that has just spent its note. A spent row
/// that survives is removed when it expires.
async fn sweep(state: &AppState, now: i64, spent: Option<&str>) {
    let expired = sqlx::query("DELETE FROM secrets WHERE expires_at <= ?")
        .bind(now)
        .execute(&state.db)
        .await;
    let spent = sqlx::query("DELETE FROM secrets WHERE id = ? AND attempts_left <= 0")
        .bind(spent)
        .execute(&state.db)
        .await;
    if let Err(err) = expired.and(spent) {
        tracing::warn!("could not sweep secrets: {err}");
    }
}

/// Public, and a POST so link previews and prefetchers cannot burn the note.
///
/// One UPDATE checks the proof and spends the note: a match (or a note with
/// no passphrase) drops `attempts_left` to 0 and returns the ciphertext, a
/// wrong proof costs one try and returns none. Because it is a single
/// statement, parallel requests can neither both read the note nor test more
/// guesses than there are tries. Spent rows are then swept.
pub async fn reveal(
    State(state): State<AppState>,
    Path(id): Path<String>,
    input: Option<Json<RevealSecret>>,
) -> ApiResult<Response> {
    let proof = input
        .and_then(|Json(input)| input.auth)
        .map(|auth| auth::hash_token(&auth));
    let now = db::now_ms();
    let row: Option<(i64, Option<String>)> = sqlx::query_as(
        "UPDATE secrets
         SET attempts_left = CASE
             WHEN auth_hash IS NULL OR auth_hash IS ?1 THEN 0
             ELSE attempts_left - 1
         END
         WHERE id = ?2 AND expires_at > ?3 AND attempts_left > 0
         RETURNING attempts_left,
             CASE WHEN auth_hash IS NULL OR auth_hash IS ?1 THEN ciphertext END",
    )
    .bind(&proof)
    .bind(&id)
    .bind(now)
    .fetch_optional(&state.db)
    .await?;
    sweep(&state, now, Some(&id)).await;
    let (attempts_left, ciphertext) = row.ok_or(ApiError::NotFound)?;
    match ciphertext {
        Some(ciphertext) => Ok((
            [(header::CACHE_CONTROL, "no-store")],
            Json(json!({ "ciphertext": ciphertext })),
        )
            .into_response()),
        None => Err(ApiError::WrongPassphrase { attempts_left }),
    }
}
