pub mod auth;
pub mod config;
pub mod content;
pub mod db;
pub mod error;
pub mod pages;
pub mod position;
mod routes;
pub mod search;
pub mod secrets;
pub mod uploads;
pub mod workspaces;

use std::path::PathBuf;
use std::sync::Arc;

use axum::Router;
use sqlx::SqlitePool;

use crate::config::Config;

#[derive(Clone)]
pub struct AppState {
    pub db: SqlitePool,
    pub config: Arc<Config>,
    pub uploads_dir: Arc<PathBuf>,
}

pub async fn build_state(config: Config) -> anyhow::Result<AppState> {
    tokio::fs::create_dir_all(&config.uploads_dir).await?;
    let db = db::connect(&config.database_path).await?;
    Ok(AppState {
        db,
        uploads_dir: Arc::new(config.uploads_dir.clone()),
        config: Arc::new(config),
    })
}

pub fn app(state: AppState) -> Router {
    routes::router(state)
}
