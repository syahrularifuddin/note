use argon2::{Argon2, PasswordHash, PasswordVerifier};
use axum::extract::State;
use axum::http::{header, HeaderMap, HeaderValue, Request, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use axum::Json;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use serde::Deserialize;
use serde_json::json;
use sha2::{Digest, Sha256};

use crate::db;
use crate::error::{ApiError, ApiResult};
use crate::AppState;

pub const COOKIE_NAME: &str = "note_session";
const MAX_ATTEMPTS: u32 = 6;
const WINDOW_MS: i64 = 15 * 60 * 1000;

#[derive(Debug, Default)]
struct Attempt {
    count: u32,
    reset_at: i64,
}

#[derive(Debug, Default)]
pub struct LoginLimiter {
    attempts: std::collections::HashMap<String, Attempt>,
}

impl LoginLimiter {
    /// Seconds until the next attempt is allowed, if currently blocked.
    pub fn blocked_for(&mut self, ip: &str, now: i64) -> Option<u64> {
        let attempt = self.attempts.get(ip)?;
        if attempt.count < MAX_ATTEMPTS {
            return None;
        }
        if attempt.reset_at <= now {
            self.attempts.remove(ip);
            return None;
        }
        Some(((attempt.reset_at - now) / 1000).max(1) as u64)
    }

    pub fn record_failure(&mut self, ip: &str, now: i64) {
        // Keep the map from growing without bound if someone sprays us.
        if self.attempts.len() > 1000 {
            self.attempts.retain(|_, a| a.reset_at > now);
        }
        let entry = self.attempts.entry(ip.to_string()).or_insert(Attempt {
            count: 0,
            reset_at: now + WINDOW_MS,
        });
        if entry.reset_at <= now {
            entry.count = 0;
            entry.reset_at = now + WINDOW_MS;
        }
        entry.count += 1;
    }

    pub fn reset(&mut self, ip: &str) {
        self.attempts.remove(ip);
    }
}

#[derive(Deserialize)]
pub struct LoginBody {
    password: String,
}

pub async fn login(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<LoginBody>,
) -> ApiResult<Response> {
    let ip = client_ip(&headers);
    let now = db::now_ms();

    {
        let mut limiter = state.limiter.lock().await;
        if let Some(secs) = limiter.blocked_for(&ip, now) {
            return Err(ApiError::TooManyRequests(secs));
        }
    }

    let ok = if body.password.is_empty() || body.password.len() > 1024 {
        false
    } else {
        let hash = state.config.password_hash.clone();
        let password = body.password.clone();
        tokio::task::spawn_blocking(move || verify(&hash, &password))
            .await
            .map_err(ApiError::internal)?
    };

    if !ok {
        state.limiter.lock().await.record_failure(&ip, now);
        return Err(ApiError::Unauthorized);
    }
    state.limiter.lock().await.reset(&ip);

    let token = new_token()?;
    let token_hash = hash_token(&token);
    let expires_at = now + state.config.session_ttl_secs * 1000;
    sqlx::query("INSERT INTO sessions (token_hash, created_at, expires_at) VALUES (?, ?, ?)")
        .bind(&token_hash)
        .bind(now)
        .bind(expires_at)
        .execute(&state.db)
        .await?;
    sqlx::query("DELETE FROM sessions WHERE expires_at < ?")
        .bind(now)
        .execute(&state.db)
        .await?;

    let cookie = session_cookie(
        &token,
        state.config.session_ttl_secs,
        state.config.cookie_secure,
    );
    let mut response = Json(json!({ "ok": true })).into_response();
    response.headers_mut().insert(
        header::SET_COOKIE,
        HeaderValue::from_str(&cookie).map_err(ApiError::internal)?,
    );
    Ok(response)
}

pub async fn logout(State(state): State<AppState>, headers: HeaderMap) -> ApiResult<Response> {
    if let Some(token) = cookie_token(&headers) {
        sqlx::query("DELETE FROM sessions WHERE token_hash = ?")
            .bind(hash_token(&token))
            .execute(&state.db)
            .await?;
    }
    let mut response = StatusCode::NO_CONTENT.into_response();
    response.headers_mut().insert(
        header::SET_COOKIE,
        HeaderValue::from_str(&session_cookie("", 0, state.config.cookie_secure))
            .map_err(ApiError::internal)?,
    );
    Ok(response)
}

pub async fn me() -> ApiResult<Json<serde_json::Value>> {
    Ok(Json(json!({ "authenticated": true })))
}

/// Every /api route except login runs behind this.
pub async fn require_session(
    State(state): State<AppState>,
    headers: HeaderMap,
    request: Request<axum::body::Body>,
    next: Next,
) -> Result<Response, ApiError> {
    let token = cookie_token(&headers).ok_or(ApiError::Unauthorized)?;
    let now = db::now_ms();
    let row: Option<(i64,)> =
        sqlx::query_as("SELECT expires_at FROM sessions WHERE token_hash = ?")
            .bind(hash_token(&token))
            .fetch_optional(&state.db)
            .await?;
    match row {
        Some((expires_at,)) if expires_at > now => Ok(next.run(request).await),
        Some(_) => {
            sqlx::query("DELETE FROM sessions WHERE token_hash = ?")
                .bind(hash_token(&token))
                .execute(&state.db)
                .await?;
            Err(ApiError::Unauthorized)
        }
        None => Err(ApiError::Unauthorized),
    }
}

/// CSRF guard for cookie-authenticated writes: a browser sends Origin on every
/// cross-site mutating request, so it must match the Host the request arrived on.
pub async fn check_origin(
    request: Request<axum::body::Body>,
    next: Next,
) -> Result<Response, ApiError> {
    if matches!(
        *request.method(),
        axum::http::Method::GET | axum::http::Method::HEAD | axum::http::Method::OPTIONS
    ) {
        return Ok(next.run(request).await);
    }
    if let Some(origin) = request.headers().get(header::ORIGIN) {
        let origin = origin.to_str().map_err(|_| ApiError::Forbidden)?;
        let Some(host) = request
            .headers()
            .get(header::HOST)
            .and_then(|value| value.to_str().ok())
        else {
            return Ok(next.run(request).await);
        };
        let origin_host = origin
            .split("://")
            .nth(1)
            .unwrap_or_default()
            .trim_end_matches('/');
        if origin_host != host {
            return Err(ApiError::Forbidden);
        }
    }
    Ok(next.run(request).await)
}

fn verify(hash: &str, password: &str) -> bool {
    match PasswordHash::new(hash) {
        Ok(parsed) => Argon2::default()
            .verify_password(password.as_bytes(), &parsed)
            .is_ok(),
        Err(_) => false,
    }
}

fn new_token() -> ApiResult<String> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes)
        .map_err(|err| ApiError::internal(anyhow::anyhow!("random source: {err}")))?;
    Ok(URL_SAFE_NO_PAD.encode(bytes))
}

fn hash_token(token: &str) -> String {
    let digest = Sha256::digest(token.as_bytes());
    URL_SAFE_NO_PAD.encode(digest)
}

fn session_cookie(token: &str, ttl_secs: i64, secure: bool) -> String {
    format!(
        "{COOKIE_NAME}={token}; Path=/; HttpOnly; SameSite=Strict; Max-Age={ttl_secs}{secure}",
        secure = if secure { "; Secure" } else { "" }
    )
}

fn cookie_token(headers: &HeaderMap) -> Option<String> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(';'))
        .find_map(|pair| {
            let (name, value) = pair.trim().split_once('=')?;
            (name == COOKIE_NAME).then(|| value.to_string())
        })
}

/// Behind Caddy the client address is the last X-Forwarded-For hop, which the
/// proxy appends (a client-supplied prefix cannot spoof it).
fn client_ip(headers: &HeaderMap) -> String {
    if let Some(value) = headers
        .get("x-forwarded-for")
        .and_then(|value| value.to_str().ok())
    {
        if let Some(last) = value.split(',').next_back() {
            let last = last.trim();
            if !last.is_empty() {
                return last.to_string();
            }
        }
    }
    headers
        .get("x-real-ip")
        .and_then(|value| value.to_str().ok())
        .unwrap_or("local")
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limiter_blocks_after_repeated_failures() {
        let mut limiter = LoginLimiter::default();
        let now = 1_000_000;
        for _ in 0..MAX_ATTEMPTS {
            assert!(limiter.blocked_for("1.2.3.4", now).is_none());
            limiter.record_failure("1.2.3.4", now);
        }
        assert!(limiter.blocked_for("1.2.3.4", now).is_some());
        assert!(limiter.blocked_for("5.6.7.8", now).is_none());
        assert!(limiter
            .blocked_for("1.2.3.4", now + WINDOW_MS + 1)
            .is_none());
    }

    #[test]
    fn cookie_parsing_ignores_other_cookies() {
        let mut headers = HeaderMap::new();
        headers.insert(
            header::COOKIE,
            HeaderValue::from_static("theme=dark; note_session=abc123; other=1"),
        );
        assert_eq!(cookie_token(&headers).as_deref(), Some("abc123"));
    }
}
