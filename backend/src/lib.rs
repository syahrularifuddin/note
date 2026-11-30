pub mod auth;
pub mod config;
pub mod content;
pub mod db;
pub mod error;
pub mod pages;
pub mod position;
mod routes;
pub mod search;
pub mod uploads;
pub mod workspaces;

use std::path::PathBuf;
use std::sync::Arc;

use argon2::password_hash::SaltString;
use argon2::{Argon2, PasswordHasher};
use axum::Router;
use sqlx::SqlitePool;
use tokio::sync::Mutex;

use crate::config::Config;

#[derive(Clone)]
pub struct AppState {
    pub db: SqlitePool,
    pub config: Arc<Config>,
    pub uploads_dir: Arc<PathBuf>,
    pub limiter: Arc<Mutex<auth::LoginLimiter>>,
}

pub async fn build_state(config: Config) -> anyhow::Result<AppState> {
    tokio::fs::create_dir_all(&config.uploads_dir).await?;
    let db = db::connect(&config.database_path).await?;
    Ok(AppState {
        db,
        uploads_dir: Arc::new(config.uploads_dir.clone()),
        limiter: Arc::new(Mutex::new(auth::LoginLimiter::default())),
        config: Arc::new(config),
    })
}

pub fn app(state: AppState) -> Router {
    routes::router(state)
}

/// Used by `note-backend hash-password` and by the integration tests.
pub fn hash_password(password: &str) -> anyhow::Result<String> {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).map_err(|err| anyhow::anyhow!("could not generate salt: {err}"))?;
    let salt = SaltString::encode_b64(&bytes)
        .map_err(|err| anyhow::anyhow!("could not encode salt: {err}"))?;
    let hash = Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map_err(|err| anyhow::anyhow!("could not hash password: {err}"))?;
    Ok(hash.to_string())
}
