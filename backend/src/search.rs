use axum::extract::{Query, State};
use axum::{Extension, Json};
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;

use crate::auth::UserId;
use crate::error::ApiResult;
use crate::AppState;

#[derive(Debug, Deserialize)]
pub struct SearchParams {
    pub q: Option<String>,
    pub workspace: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct SearchHit {
    pub id: String,
    pub title: String,
    pub icon: Option<String>,
    pub updated_at: i64,
    pub snippet: Option<String>,
    pub kind: String,
}

pub async fn search(
    State(state): State<AppState>,
    Extension(user): Extension<UserId>,
    Query(params): Query<SearchParams>,
) -> ApiResult<Json<Vec<SearchHit>>> {
    let tokens = tokenize(params.q.unwrap_or_default().as_str());
    if tokens.is_empty() {
        return Ok(Json(
            recent(&state.db, &user, params.workspace.as_deref()).await?,
        ));
    }

    // Prefix-match every token, ANDed. Tokens are alphanumeric only, so the
    // expression cannot break out of FTS5 syntax.
    let expression = tokens
        .iter()
        .map(|token| format!("\"{token}\"*"))
        .collect::<Vec<_>>()
        .join(" ");

    let rows: Vec<(String, String, Option<String>, i64, String, String)> = sqlx::query_as(
        "SELECT p.id, p.title, p.icon, p.updated_at,
                COALESCE(snippet(pages_fts, 1, '', '', ' … ', 16), ''),
                p.kind
         FROM pages_fts
         JOIN pages p ON p.rowid = pages_fts.rowid
         WHERE pages_fts MATCH ?1 AND p.deleted_at IS NULL
           AND (?2 IS NULL OR p.workspace_id = ?2)
           AND p.workspace_id IN (SELECT id FROM workspaces WHERE user_id = ?3)
         ORDER BY bm25(pages_fts)
         LIMIT 20",
    )
    .bind(expression)
    .bind(params.workspace.as_deref())
    .bind(&user.0)
    .fetch_all(&state.db)
    .await?;

    Ok(Json(
        rows.into_iter()
            .map(|(id, title, icon, updated_at, snippet, kind)| SearchHit {
                id,
                title,
                icon,
                updated_at,
                snippet: (!snippet.trim().is_empty()).then_some(snippet),
                kind,
            })
            .collect(),
    ))
}

pub async fn recent(
    pool: &SqlitePool,
    user: &UserId,
    workspace: Option<&str>,
) -> ApiResult<Vec<SearchHit>> {
    let rows: Vec<(String, String, Option<String>, i64, String)> = sqlx::query_as(
        "SELECT id, title, icon, updated_at,
                kind
         FROM pages
         WHERE deleted_at IS NULL AND (?1 IS NULL OR workspace_id = ?1)
           AND workspace_id IN (SELECT id FROM workspaces WHERE user_id = ?2)
         ORDER BY updated_at DESC LIMIT 8",
    )
    .bind(workspace)
    .bind(&user.0)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(id, title, icon, updated_at, kind)| SearchHit {
            id,
            title,
            icon,
            updated_at,
            snippet: None,
            kind,
        })
        .collect())
}

fn tokenize(query: &str) -> Vec<String> {
    query
        .split(|c: char| !c.is_alphanumeric() && c != '_')
        .filter(|token| !token.is_empty())
        .take(8)
        .map(|token| token.to_lowercase().chars().take(64).collect::<String>())
        .filter(|token| !token.is_empty())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quotes_stay_out_of_the_fts_expression() {
        assert_eq!(
            tokenize("hello \"world\" OR *"),
            vec!["hello", "world", "or"]
        );
        assert!(tokenize("!!! ***").is_empty());
    }
}
