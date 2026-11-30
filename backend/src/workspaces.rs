use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::Json;
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use uuid::Uuid;

use crate::db;
use crate::error::{ApiError, ApiResult};
use crate::AppState;

const MAX_NAME_CHARS: usize = 100;

#[derive(Debug, Serialize)]
pub struct Workspace {
    pub id: String,
    pub name: String,
    pub created_at: i64,
}

#[derive(Debug, Deserialize)]
pub struct WorkspaceInput {
    pub name: String,
}

pub async fn list(State(state): State<AppState>) -> ApiResult<Json<Vec<Workspace>>> {
    let rows: Vec<(String, String, i64)> =
        sqlx::query_as("SELECT id, name, created_at FROM workspaces ORDER BY created_at, id")
            .fetch_all(&state.db)
            .await?;
    Ok(Json(
        rows.into_iter()
            .map(|(id, name, created_at)| Workspace {
                id,
                name,
                created_at,
            })
            .collect(),
    ))
}

pub async fn create(
    State(state): State<AppState>,
    Json(body): Json<WorkspaceInput>,
) -> ApiResult<Json<Workspace>> {
    let name = clean_name(body.name)?;
    let id = Uuid::new_v4().to_string();
    let now = db::now_ms();
    sqlx::query("INSERT INTO workspaces (id, name, created_at) VALUES (?, ?, ?)")
        .bind(&id)
        .bind(&name)
        .bind(now)
        .execute(&state.db)
        .await?;
    Ok(Json(Workspace {
        id,
        name,
        created_at: now,
    }))
}

pub async fn rename(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(body): Json<WorkspaceInput>,
) -> ApiResult<StatusCode> {
    let name = clean_name(body.name)?;
    let result = sqlx::query("UPDATE workspaces SET name = ? WHERE id = ?")
        .bind(&name)
        .bind(&id)
        .execute(&state.db)
        .await?;
    if result.rows_affected() == 0 {
        return Err(ApiError::NotFound);
    }
    Ok(StatusCode::NO_CONTENT)
}

/// Only an empty workspace (trash included) can be deleted, and never the last
/// one: deleting a workspace must never be a way to lose pages.
pub async fn delete(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> ApiResult<StatusCode> {
    ensure_exists(&state.db, &id).await?;
    let (pages,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM pages WHERE workspace_id = ?")
        .bind(&id)
        .fetch_one(&state.db)
        .await?;
    if pages > 0 {
        return Err(ApiError::BadRequest(
            "move or delete this workspace's pages (and empty its trash) first".into(),
        ));
    }
    let (total,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM workspaces")
        .fetch_one(&state.db)
        .await?;
    if total <= 1 {
        return Err(ApiError::BadRequest(
            "the last workspace cannot be deleted".into(),
        ));
    }
    // The checks above give clear errors; this single statement is the real
    // guard, so a page created in between can never be orphaned.
    let result = sqlx::query(
        "DELETE FROM workspaces WHERE id = ?1
           AND NOT EXISTS (SELECT 1 FROM pages WHERE workspace_id = ?1)
           AND (SELECT COUNT(*) FROM workspaces) > 1",
    )
    .bind(&id)
    .execute(&state.db)
    .await?;
    if result.rows_affected() == 0 {
        return Err(ApiError::BadRequest(
            "the workspace changed while deleting it; try again".into(),
        ));
    }
    Ok(StatusCode::NO_CONTENT)
}

pub async fn first(pool: &SqlitePool) -> ApiResult<String> {
    let (id,): (String,) =
        sqlx::query_as("SELECT id FROM workspaces ORDER BY created_at, id LIMIT 1")
            .fetch_one(pool)
            .await?;
    Ok(id)
}

pub async fn ensure_exists(pool: &SqlitePool, id: &str) -> ApiResult<()> {
    let row: Option<(i64,)> = sqlx::query_as("SELECT 1 FROM workspaces WHERE id = ?")
        .bind(id)
        .fetch_optional(pool)
        .await?;
    row.map(|_| ()).ok_or(ApiError::NotFound)
}

fn clean_name(name: String) -> ApiResult<String> {
    let name: String = name.trim().chars().take(MAX_NAME_CHARS).collect();
    if name.is_empty() {
        return Err(ApiError::BadRequest("name is required".into()));
    }
    Ok(name)
}
