use axum::extract::{Query, State};
use axum::http::{header, HeaderMap, HeaderValue, Request, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use axum::Json;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use serde::Deserialize;
use serde_json::json;
use sha2::{Digest, Sha256};

use crate::config::GoogleConfig;
use crate::db;
use crate::error::{ApiError, ApiResult};
use crate::AppState;

pub const COOKIE_NAME: &str = "note_session";
/// The signed-in user. `require_session` puts it on every protected request;
/// handlers take it as `Extension<UserId>` and scope their queries with it.
#[derive(Debug, Clone)]
pub struct UserId(pub String);
const STATE_COOKIE: &str = "note_oauth_state";
/// Stores a new session and returns its Set-Cookie value.
pub async fn issue_session(state: &AppState, now: i64, user_id: &str) -> ApiResult<String> {
    let token = new_token()?;
    let expires_at = now + state.config.session_ttl_secs * 1000;
    sqlx::query(
        "INSERT INTO sessions (token_hash, created_at, expires_at, user_id) VALUES (?, ?, ?, ?)",
    )
    .bind(hash_token(&token))
    .bind(now)
    .bind(expires_at)
    .bind(user_id)
    .execute(&state.db)
    .await?;
    sqlx::query("DELETE FROM sessions WHERE expires_at < ?")
        .bind(now)
        .execute(&state.db)
        .await?;
    Ok(session_cookie(
        &token,
        state.config.session_ttl_secs,
        state.config.cookie_secure,
    ))
}

/// Sends the browser to Google's consent screen.
pub async fn google_start(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Response> {
    let google = &state.config.google;
    let csrf = new_token()?;
    let redirect_uri = google_redirect_uri(&state, &headers)?;
    let url = reqwest::Url::parse_with_params(
        "https://accounts.google.com/o/oauth2/v2/auth",
        &[
            ("client_id", google.client_id.as_str()),
            ("redirect_uri", redirect_uri.as_str()),
            ("response_type", "code"),
            ("scope", "openid email"),
            ("state", csrf.as_str()),
        ],
    )
    .map_err(ApiError::internal)?;
    redirect(
        url.as_str(),
        &[state_cookie(&csrf, 600, state.config.cookie_secure)],
    )
}

#[derive(Deserialize)]
pub struct GoogleCallback {
    code: Option<String>,
    state: Option<String>,
}

/// Google sends the browser back here. Any failure lands on the login page
/// with a generic error; the reason goes to the log only.
pub async fn google_callback(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<GoogleCallback>,
) -> ApiResult<Response> {
    let clear_state = state_cookie("", 0, state.config.cookie_secure);
    match google_sign_in(&state, &headers, query).await {
        Ok(email) => {
            tracing::info!("google sign-in: {email}");
            let user_id = google_user(&state, &email).await?;
            let session = issue_session(&state, db::now_ms(), &user_id).await?;
            redirect("/", &[session, clear_state])
        }
        Err(err) => {
            tracing::warn!("google sign-in rejected: {err:#}");
            redirect("/login?error=google", &[clear_state])
        }
    }
}

/// The user behind a Google account, created with an empty "Personal"
/// workspace on first sign-in. `email` must be lowercased and verified.
// ponytail: accounts are keyed by email, so a renamed Google account starts a
// fresh notebook. Key by the ID token's `sub` if that ever matters.
pub async fn google_user(state: &AppState, email: &str) -> ApiResult<String> {
    let existing: Option<(String,)> = sqlx::query_as("SELECT id FROM users WHERE email = ?")
        .bind(email)
        .fetch_optional(&state.db)
        .await?;
    if let Some((id,)) = existing {
        return Ok(id);
    }
    let id = uuid::Uuid::new_v4().to_string();
    let now = db::now_ms();
    let mut tx = state.db.begin().await?;
    sqlx::query("INSERT INTO users (id, email, created_at) VALUES (?, ?, ?)")
        .bind(&id)
        .bind(email)
        .bind(now)
        .execute(&mut *tx)
        .await?;
    sqlx::query(
        "INSERT INTO workspaces (id, name, created_at, user_id) VALUES (?, 'Personal', ?, ?)",
    )
    .bind(uuid::Uuid::new_v4().to_string())
    .bind(now)
    .bind(&id)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(id)
}

async fn google_sign_in(
    state: &AppState,
    headers: &HeaderMap,
    query: GoogleCallback,
) -> anyhow::Result<String> {
    let google = &state.config.google;
    // The state cookie ties the callback to the browser that started the flow.
    let expected = cookie(headers, STATE_COOKIE).filter(|value| !value.is_empty());
    if expected.is_none() || expected != query.state {
        anyhow::bail!("state mismatch");
    }
    let code = query
        .code
        .ok_or_else(|| anyhow::anyhow!("no authorization code (consent denied?)"))?;
    let redirect_uri =
        google_redirect_uri(state, headers).map_err(|_| anyhow::anyhow!("no Host header"))?;

    #[derive(Deserialize)]
    struct Tokens {
        id_token: String,
    }
    let tokens: Tokens = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(10))
        .build()?
        .post("https://oauth2.googleapis.com/token")
        .form(&[
            ("code", code.as_str()),
            ("client_id", google.client_id.as_str()),
            ("client_secret", google.client_secret.as_str()),
            ("redirect_uri", redirect_uri.as_str()),
            ("grant_type", "authorization_code"),
        ])
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    verified_email(&tokens.id_token, google)
}

/// Reads the claims of an ID token that came straight from Google's token
/// endpoint over TLS. That channel authenticates it, so the signature is not
/// checked (OpenID Connect Core 3.1.3.7). Never call this with a token that
/// passed through the browser.
fn verified_email(id_token: &str, google: &GoogleConfig) -> anyhow::Result<String> {
    #[derive(Deserialize)]
    struct Claims {
        aud: String,
        email: String,
        #[serde(default)]
        email_verified: bool,
    }
    let payload = id_token
        .split('.')
        .nth(1)
        .ok_or_else(|| anyhow::anyhow!("malformed ID token"))?;
    let claims: Claims = serde_json::from_slice(&URL_SAFE_NO_PAD.decode(payload)?)?;
    let email = claims.email.to_ascii_lowercase();
    if claims.aud != google.client_id {
        anyhow::bail!("ID token is for another client");
    }
    if !claims.email_verified {
        anyhow::bail!("{email} is not verified");
    }
    Ok(email)
}

/// Must match an authorized redirect URI of the Google OAuth client exactly.
/// Built from the Host the browser used, so one build serves dev and production.
fn google_redirect_uri(state: &AppState, headers: &HeaderMap) -> ApiResult<String> {
    let host = headers
        .get(header::HOST)
        .and_then(|value| value.to_str().ok())
        .ok_or_else(|| ApiError::BadRequest("Missing Host header.".into()))?;
    let scheme = if state.config.cookie_secure {
        "https"
    } else {
        "http"
    };
    Ok(format!("{scheme}://{host}/api/auth/google/callback"))
}

fn redirect(location: &str, cookies: &[String]) -> ApiResult<Response> {
    let mut response = StatusCode::FOUND.into_response();
    let headers = response.headers_mut();
    headers.insert(
        header::LOCATION,
        HeaderValue::from_str(location).map_err(ApiError::internal)?,
    );
    for cookie in cookies {
        headers.append(
            header::SET_COOKIE,
            HeaderValue::from_str(cookie).map_err(ApiError::internal)?,
        );
    }
    Ok(response)
}

/// Lax, not Strict: the callback is a top-level navigation coming from Google.
fn state_cookie(value: &str, ttl_secs: i64, secure: bool) -> String {
    format!(
        "{STATE_COOKIE}={value}; Path=/api/auth/google; HttpOnly; SameSite=Lax; Max-Age={ttl_secs}{secure}",
        secure = if secure { "; Secure" } else { "" }
    )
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

/// Every /api route except the Google sign-in hops runs behind this.
pub async fn require_session(
    State(state): State<AppState>,
    headers: HeaderMap,
    mut request: Request<axum::body::Body>,
    next: Next,
) -> Result<Response, ApiError> {
    let token = cookie_token(&headers).ok_or(ApiError::Unauthorized)?;
    let now = db::now_ms();
    let row: Option<(i64, String)> =
        sqlx::query_as("SELECT expires_at, user_id FROM sessions WHERE token_hash = ?")
            .bind(hash_token(&token))
            .fetch_optional(&state.db)
            .await?;
    match row {
        Some((expires_at, user_id)) if expires_at > now => {
            request.extensions_mut().insert(UserId(user_id));
            Ok(next.run(request).await)
        }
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

pub(crate) fn new_token() -> ApiResult<String> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes)
        .map_err(|err| ApiError::internal(anyhow::anyhow!("random source: {err}")))?;
    Ok(URL_SAFE_NO_PAD.encode(bytes))
}

pub(crate) fn hash_token(token: &str) -> String {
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
    cookie(headers, COOKIE_NAME)
}

fn cookie(headers: &HeaderMap, wanted: &str) -> Option<String> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(';'))
        .find_map(|pair| {
            let (name, value) = pair.trim().split_once('=')?;
            (name == wanted).then(|| value.to_string())
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cookie_parsing_ignores_other_cookies() {
        let mut headers = HeaderMap::new();
        headers.insert(
            header::COOKIE,
            HeaderValue::from_static("theme=dark; note_session=abc123; other=1"),
        );
        assert_eq!(cookie_token(&headers).as_deref(), Some("abc123"));
    }

    #[test]
    fn google_sign_in_only_admits_verified_emails_for_this_client() {
        let google = GoogleConfig {
            client_id: "client".into(),
            client_secret: "secret".into(),
        };
        let token = |claims: serde_json::Value| {
            format!("h.{}.s", URL_SAFE_NO_PAD.encode(claims.to_string()))
        };
        let ok = json!({ "aud": "client", "email": "Me@Example.com", "email_verified": true });
        assert_eq!(
            verified_email(&token(ok), &google).unwrap(),
            "me@example.com"
        );
        for bad in [
            json!({ "aud": "client", "email": "me@example.com", "email_verified": false }),
            json!({ "aud": "client", "email": "me@example.com" }),
            json!({ "aud": "other", "email": "me@example.com", "email_verified": true }),
        ] {
            assert!(verified_email(&token(bad), &google).is_err());
        }
        assert!(verified_email("garbage", &google).is_err());
    }
}
