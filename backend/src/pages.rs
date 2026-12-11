use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::{Extension, Json};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sqlx::SqlitePool;
use uuid::Uuid;

use crate::auth::UserId;
use crate::content;
use crate::db;
use crate::error::{ApiError, ApiResult};
use crate::position;
use crate::workspaces;
use crate::AppState;

type SummaryRow = (
    String,
    Option<String>,
    String,
    Option<String>,
    String,
    i64,
    String,
    String,
);
type PageRow = (
    String,
    Option<String>,
    String,
    Option<String>,
    String,
    String,
    i64,
    i64,
    i64,
    String,
);
type TrashRow = (String, Option<String>, String, Option<String>, i64, String);
const MAX_TITLE_CHARS: usize = 1000;
const MAX_ICON_CHARS: usize = 32;
const MAX_CONTENT_BYTES: usize = 4 * 1024 * 1024;

#[derive(Debug, Serialize)]
pub struct PageSummary {
    pub id: String,
    pub parent_id: Option<String>,
    pub title: String,
    pub icon: Option<String>,
    pub position: String,
    pub updated_at: i64,
    /// "doc" (Tiptap) or "markdown", derived from `content.type`.
    pub kind: String,
    pub workspace_id: String,
}

#[derive(Debug, Serialize)]
pub struct Page {
    pub id: String,
    pub parent_id: Option<String>,
    pub title: String,
    pub icon: Option<String>,
    pub content: Value,
    pub position: String,
    pub version: i64,
    pub created_at: i64,
    pub updated_at: i64,
    pub workspace_id: String,
}

#[derive(Debug, Serialize)]
pub struct TrashItem {
    pub id: String,
    pub parent_id: Option<String>,
    pub title: String,
    pub icon: Option<String>,
    pub deleted_at: i64,
    pub kind: String,
}

#[derive(Debug, Deserialize)]
pub struct CreatePage {
    pub parent_id: Option<String>,
    /// Root pages only; a child always lives in its parent's workspace.
    pub workspace_id: Option<String>,
    pub after_id: Option<String>,
    pub title: Option<String>,
    /// "doc" (default) or "markdown".
    pub kind: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct PatchPage {
    pub version: Option<i64>,
    pub force: Option<bool>,
    pub title: Option<String>,
    /// Missing keeps the icon; `null` clears it.
    #[serde(default, deserialize_with = "present")]
    pub icon: Option<Value>,
    pub content: Option<Value>,
}

/// Serde maps `null` to `None` for `Option<T>`; this keeps it as `Some(Null)`
/// so a present-but-null field differs from a missing one.
fn present<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<Value>, D::Error> {
    Value::deserialize(d).map(Some)
}

#[derive(Debug, Deserialize)]
pub struct MovePage {
    pub parent_id: Option<String>,
    pub after_id: Option<String>,
    /// Moves the page and its whole subtree into this workspace.
    pub workspace_id: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct WorkspaceFilter {
    pub workspace: Option<String>,
}

pub async fn list(
    State(state): State<AppState>,
    Extension(user): Extension<UserId>,
    Query(filter): Query<WorkspaceFilter>,
) -> ApiResult<Json<Vec<PageSummary>>> {
    let rows: Vec<SummaryRow> = sqlx::query_as(
        "SELECT id, parent_id, title, icon, position, updated_at,
                kind, workspace_id
         FROM pages WHERE deleted_at IS NULL AND (?1 IS NULL OR workspace_id = ?1)
           AND workspace_id IN (SELECT id FROM workspaces WHERE user_id = ?2)
         ORDER BY position",
    )
    .bind(filter.workspace)
    .bind(&user.0)
    .fetch_all(&state.db)
    .await?;
    Ok(Json(
        rows.into_iter()
            .map(
                |(id, parent_id, title, icon, position, updated_at, kind, workspace_id)| {
                    PageSummary {
                        id,
                        parent_id,
                        title,
                        icon,
                        position,
                        updated_at,
                        kind,
                        workspace_id,
                    }
                },
            )
            .collect(),
    ))
}

pub async fn get(
    State(state): State<AppState>,
    Extension(user): Extension<UserId>,
    Path(id): Path<String>,
) -> ApiResult<Json<Page>> {
    ensure_owned(&state.db, &user, &id).await?;
    let page = load_page(&state.db, &id).await?;
    Ok(Json(page))
}

pub async fn create(
    State(state): State<AppState>,
    Extension(user): Extension<UserId>,
    Json(body): Json<CreatePage>,
) -> ApiResult<Json<Page>> {
    let parent = body.parent_id.as_deref();
    let workspace_id = match parent {
        Some(parent) => {
            ensure_owned(&state.db, &user, parent).await?;
            live_page_workspace(&state.db, parent).await?
        }
        None => {
            let id = match body.workspace_id {
                Some(id) => id,
                // "default" itself can be deleted, so fall back to the oldest.
                None => workspaces::first(&state.db, &user).await?,
            };
            workspaces::ensure_exists(&state.db, &user, &id).await?;
            id
        }
    };
    if let Some(after) = body.after_id.as_deref() {
        let sibling: Option<(String,)> = sqlx::query_as(
            "SELECT id FROM pages
             WHERE id = ? AND parent_id IS ? AND workspace_id = ? AND deleted_at IS NULL",
        )
        .bind(after)
        .bind(parent)
        .bind(&workspace_id)
        .fetch_optional(&state.db)
        .await?;
        if sibling.is_none() {
            return Err(ApiError::BadRequest(
                "after_id must be a sibling under the same parent".into(),
            ));
        }
    }

    let (kind, content) = match body.kind.as_deref() {
        None | Some("doc") => ("doc", json!({"type": "doc", "content": []})),
        Some("markdown") => ("markdown", json!({"type": "markdown", "text": ""})),
        Some(_) => {
            return Err(ApiError::BadRequest(
                "kind must be \"doc\" or \"markdown\"".into(),
            ))
        }
    };

    let id = Uuid::new_v4().to_string();
    let now = db::now_ms();
    let title = clip(body.title.unwrap_or_default(), MAX_TITLE_CHARS);
    let position = position_for(&state.db, parent, body.after_id.as_deref(), None).await?;

    // Conditional insert: a workspace deleted since the check above makes this
    // a 404 instead of an orphaned page.
    let result = sqlx::query(
        "INSERT INTO pages (id, parent_id, workspace_id, title, icon, content, content_text, kind, position, version, created_at, updated_at)
         SELECT ?1, ?2, ?3, ?4, NULL, ?5, '', ?6, ?7, 1, ?8, ?9
         WHERE EXISTS (SELECT 1 FROM workspaces WHERE id = ?3)",
    )
    .bind(&id)
    .bind(parent)
    .bind(&workspace_id)
    .bind(&title)
    .bind(content.to_string())
    .bind(kind)
    .bind(&position)
    .bind(now)
    .bind(now)
    .execute(&state.db)
    .await?;
    if result.rows_affected() == 0 {
        return Err(ApiError::NotFound);
    }

    Ok(Json(Page {
        id,
        parent_id: parent.map(str::to_string),
        title,
        icon: None,
        content,
        position,
        version: 1,
        created_at: now,
        updated_at: now,
        workspace_id,
    }))
}

/// Mirrors content.type into the `kind` column (see migration 0002).
fn page_kind(content: &Value) -> &'static str {
    if content.get("type").and_then(Value::as_str) == Some("markdown") {
        "markdown"
    } else {
        "doc"
    }
}

pub async fn patch(
    State(state): State<AppState>,
    Extension(user): Extension<UserId>,
    Path(id): Path<String>,
    Json(body): Json<PatchPage>,
) -> ApiResult<Json<Value>> {
    ensure_owned(&state.db, &user, &id).await?;
    let current = load_page(&state.db, &id).await?;
    let force = body.force.unwrap_or(false);
    let now = db::now_ms();

    let title = match body.title {
        Some(title) => clip(title, MAX_TITLE_CHARS),
        None => current.title.clone(),
    };
    let icon = match body.icon {
        None => current.icon.clone(),
        Some(Value::Null) => None,
        Some(Value::String(icon)) => {
            let icon = clip(icon.trim().to_string(), MAX_ICON_CHARS);
            if icon.is_empty() {
                None
            } else {
                Some(icon)
            }
        }
        Some(_) => return Err(ApiError::BadRequest("icon must be a string or null".into())),
    };

    // Title/icon patches (sidebar rename, emoji) must not bump `version`: they
    // would make an open editor's next autosave look like a conflict. Only body
    // edits participate in optimistic concurrency.
    let mut bump_version = false;
    // Content text is always derived here, never trusted from the client.
    let (content, content_text) = match body.content {
        Some(content) => {
            bump_version = true;
            let bytes = serde_json::to_vec(&content).map_err(ApiError::internal)?;
            if bytes.len() > MAX_CONTENT_BYTES {
                return Err(ApiError::PayloadTooLarge);
            }
            let (content, text) = content::prepare(content).map_err(ApiError::BadRequest)?;
            (content, Some(text))
        }
        // None keeps the stored search text: a rename must not drop the body
        // from the FTS index.
        None => (current.content.clone(), None),
    };
    let content_json = serde_json::to_string(&content).map_err(ApiError::internal)?;
    let kind = page_kind(&content);

    if !force {
        let expected = body
            .version
            .ok_or_else(|| ApiError::BadRequest("version is required".into()))?;
        if expected != current.version {
            return Err(ApiError::Conflict {
                current_version: current.version,
            });
        }
    }

    let bump = i64::from(bump_version);
    let result = if force {
        sqlx::query(
            "UPDATE pages SET title = ?, icon = ?, content = ?, content_text = COALESCE(?, content_text), kind = ?,
                    version = version + ?, updated_at = ?
             WHERE id = ? AND deleted_at IS NULL",
        )
        .bind(&title)
        .bind(&icon)
        .bind(&content_json)
        .bind(&content_text)
        .bind(kind)
        .bind(bump)
        .bind(now)
        .bind(&id)
        .execute(&state.db)
        .await?
    } else {
        sqlx::query(
            "UPDATE pages SET title = ?, icon = ?, content = ?, content_text = COALESCE(?, content_text), kind = ?,
                    version = version + ?, updated_at = ?
             WHERE id = ? AND deleted_at IS NULL AND version = ?",
        )
        .bind(&title)
        .bind(&icon)
        .bind(&content_json)
        .bind(&content_text)
        .bind(kind)
        .bind(bump)
        .bind(now)
        .bind(&id)
        .bind(current.version)
        .execute(&state.db)
        .await?
    };

    if result.rows_affected() == 0 {
        // Either the page vanished or another tab wrote first.
        match load_page_version(&state.db, &id).await? {
            Some(version) => {
                return Err(ApiError::Conflict {
                    current_version: version,
                })
            }
            None => return Err(ApiError::NotFound),
        }
    }

    Ok(Json(json!({
        "id": id,
        "version": current.version + bump,
        "updated_at": now,
    })))
}

pub async fn move_page(
    State(state): State<AppState>,
    Extension(user): Extension<UserId>,
    Path(id): Path<String>,
    Json(body): Json<MovePage>,
) -> ApiResult<Json<PageSummary>> {
    // The target workspace is checked below, and the new parent has to live in
    // it, so the parent needs no ownership check of its own.
    ensure_owned(&state.db, &user, &id).await?;
    let source_workspace = live_page_workspace(&state.db, &id).await?;
    let workspace_id = match body.workspace_id {
        Some(target) if target != source_workspace => {
            workspaces::ensure_exists(&state.db, &user, &target).await?;
            target
        }
        _ => source_workspace.clone(),
    };
    let parent = body.parent_id.as_deref();

    if parent == Some(id.as_str()) {
        return Err(ApiError::BadRequest("a page cannot contain itself".into()));
    }
    if let Some(parent) = parent {
        if live_page_workspace(&state.db, parent).await? != workspace_id {
            return Err(ApiError::BadRequest(
                "the new parent must be in the target workspace".into(),
            ));
        }
        if is_descendant(&state.db, parent, &id).await? {
            return Err(ApiError::BadRequest(
                "a page cannot be moved inside its own subtree".into(),
            ));
        }
    }
    if let Some(after) = body.after_id.as_deref() {
        let sibling: Option<(String,)> = sqlx::query_as(
            "SELECT id FROM pages
             WHERE id = ? AND parent_id IS ? AND workspace_id = ? AND deleted_at IS NULL AND id != ?",
        )
        .bind(after)
        .bind(parent)
        .bind(&workspace_id)
        .bind(&id)
        .fetch_optional(&state.db)
        .await?;
        if sibling.is_none() {
            return Err(ApiError::BadRequest(
                "after_id must be a sibling under the new parent".into(),
            ));
        }
    }

    let position = position_for(&state.db, parent, body.after_id.as_deref(), Some(&id)).await?;
    let now = db::now_ms();
    // A move does not bump `version`: it is not a content edit and must not
    // make an open editor's next autosave look like a conflict. It also does not
    // change updated_at for "recent pages" purposes... it does move the page,
    // which is worth reflecting in the sidebar order only.
    let mut tx = state.db.begin().await?;
    if workspace_id != source_workspace {
        // The whole subtree moves, trashed descendants included, so a later
        // restore never puts a child under a parent in another workspace. The
        // EXISTS guard turns a workspace deleted since the check into a 404.
        let result = sqlx::query(
            "WITH RECURSIVE sub(id) AS (
                 SELECT id FROM pages WHERE id = ?1
                 UNION ALL
                 SELECT p.id FROM pages p JOIN sub ON p.parent_id = sub.id
             )
             UPDATE pages SET workspace_id = ?2
             WHERE id IN (SELECT id FROM sub)
               AND EXISTS (SELECT 1 FROM workspaces WHERE id = ?2)",
        )
        .bind(&id)
        .bind(&workspace_id)
        .execute(&mut *tx)
        .await?;
        if result.rows_affected() == 0 {
            return Err(ApiError::NotFound);
        }
    }
    sqlx::query("UPDATE pages SET parent_id = ?, position = ?, updated_at = ? WHERE id = ?")
        .bind(parent)
        .bind(&position)
        .bind(now)
        .bind(&id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;

    let summary = load_summary(&state.db, &id).await?;
    Ok(Json(summary))
}

pub async fn trash(
    State(state): State<AppState>,
    Extension(user): Extension<UserId>,
    Path(id): Path<String>,
) -> ApiResult<StatusCode> {
    ensure_owned(&state.db, &user, &id).await?;
    ensure_live_page(&state.db, &id).await?;
    let now = db::now_ms();
    let group = Uuid::new_v4().to_string();
    // One delete operation = one trash group, so restoring never resurrects a
    // child that was already trashed earlier.
    sqlx::query(
        "WITH RECURSIVE sub(id) AS (
             SELECT id FROM pages WHERE id = ?
             UNION ALL
             SELECT p.id FROM pages p JOIN sub ON p.parent_id = sub.id
         )
         UPDATE pages SET deleted_at = ?, trash_group = ?
         WHERE id IN (SELECT id FROM sub) AND deleted_at IS NULL",
    )
    .bind(&id)
    .bind(now)
    .bind(&group)
    .execute(&state.db)
    .await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn trash_list(
    State(state): State<AppState>,
    Extension(user): Extension<UserId>,
    Query(filter): Query<WorkspaceFilter>,
) -> ApiResult<Json<Vec<TrashItem>>> {
    let rows: Vec<TrashRow> = sqlx::query_as(
        "SELECT p.id, p.parent_id, p.title, p.icon, p.deleted_at,
                p.kind
         FROM pages p
         LEFT JOIN pages parent ON parent.id = p.parent_id
         WHERE p.deleted_at IS NOT NULL
           AND (?1 IS NULL OR p.workspace_id = ?1)
           AND p.workspace_id IN (SELECT id FROM workspaces WHERE user_id = ?2)
           AND (parent.id IS NULL OR parent.deleted_at IS NULL OR parent.trash_group IS NOT p.trash_group)
         ORDER BY p.deleted_at DESC",
    )
    .bind(filter.workspace)
    .bind(&user.0)
    .fetch_all(&state.db)
    .await?;
    Ok(Json(
        rows.into_iter()
            .map(|(id, parent_id, title, icon, deleted_at, kind)| TrashItem {
                id,
                parent_id,
                title,
                icon,
                deleted_at,
                kind,
            })
            .collect(),
    ))
}

pub async fn restore(
    State(state): State<AppState>,
    Extension(user): Extension<UserId>,
    Path(id): Path<String>,
) -> ApiResult<Json<Page>> {
    ensure_owned(&state.db, &user, &id).await?;
    let row: Option<(Option<String>, Option<String>)> = sqlx::query_as(
        "SELECT parent_id, trash_group FROM pages WHERE id = ? AND deleted_at IS NOT NULL",
    )
    .bind(&id)
    .fetch_optional(&state.db)
    .await?;
    let Some((parent_id, group)) = row else {
        return Err(ApiError::NotFound);
    };

    // A restored page whose parent is still in the trash becomes a root page.
    let new_parent = match parent_id {
        Some(parent_id) => {
            let live: Option<(i64,)> =
                sqlx::query_as("SELECT 1 FROM pages WHERE id = ? AND deleted_at IS NULL")
                    .bind(&parent_id)
                    .fetch_optional(&state.db)
                    .await?;
            live.map(|_| parent_id)
        }
        None => None,
    };
    let position = position_for(&state.db, new_parent.as_deref(), None, Some(&id)).await?;

    sqlx::query("UPDATE pages SET parent_id = ?, position = ? WHERE id = ?")
        .bind(new_parent.as_deref())
        .bind(&position)
        .bind(&id)
        .execute(&state.db)
        .await?;

    sqlx::query(
        "WITH RECURSIVE sub(id) AS (
             SELECT id FROM pages WHERE id = ?
             UNION ALL
             SELECT p.id FROM pages p JOIN sub ON p.parent_id = sub.id
         )
         UPDATE pages SET deleted_at = NULL, trash_group = NULL
         WHERE id IN (SELECT id FROM sub) AND trash_group IS ?",
    )
    .bind(&id)
    .bind(group.as_deref())
    .execute(&state.db)
    .await?;

    let page = load_page(&state.db, &id).await?;
    Ok(Json(page))
}

pub async fn permanent(
    State(state): State<AppState>,
    Extension(user): Extension<UserId>,
    Path(id): Path<String>,
) -> ApiResult<StatusCode> {
    ensure_owned(&state.db, &user, &id).await?;
    // Delete the whole subtree, including descendants that were trashed earlier.
    sqlx::query(
        "WITH RECURSIVE sub(id) AS (
             SELECT id FROM pages WHERE id = ?
             UNION ALL
             SELECT p.id FROM pages p JOIN sub ON p.parent_id = sub.id
         )
         DELETE FROM pages WHERE id IN (SELECT id FROM sub)",
    )
    .bind(&id)
    .execute(&state.db)
    .await?;
    Ok(StatusCode::NO_CONTENT)
}

// ---------- helpers ----------

/// 404 unless the page, live or trashed, sits in one of the user's workspaces;
/// somebody else's page looks exactly like a missing one. Every handler that
/// takes a page id calls this before anything else. A subtree never spans
/// workspaces, so checking its root covers the descendants too.
async fn ensure_owned(pool: &SqlitePool, user: &UserId, id: &str) -> ApiResult<()> {
    let row: Option<(i64,)> = sqlx::query_as(
        "SELECT 1 FROM pages p JOIN workspaces w ON w.id = p.workspace_id
         WHERE p.id = ? AND w.user_id = ?",
    )
    .bind(id)
    .bind(&user.0)
    .fetch_optional(pool)
    .await?;
    row.map(|_| ()).ok_or(ApiError::NotFound)
}

pub async fn load_page(pool: &SqlitePool, id: &str) -> ApiResult<Page> {
    let row: Option<PageRow> = sqlx::query_as(
        "SELECT id, parent_id, title, icon, content, position, version, created_at, updated_at,
                workspace_id
             FROM pages WHERE id = ? AND deleted_at IS NULL",
    )
    .bind(id)
    .fetch_optional(pool)
    .await?;
    let Some((
        id,
        parent_id,
        title,
        icon,
        content,
        position,
        version,
        created_at,
        updated_at,
        workspace_id,
    )) = row
    else {
        return Err(ApiError::NotFound);
    };
    let content =
        serde_json::from_str(&content).unwrap_or_else(|_| json!({"type":"doc","content":[]}));
    Ok(Page {
        id,
        parent_id,
        title,
        icon,
        content,
        position,
        version,
        created_at,
        updated_at,
        workspace_id,
    })
}

async fn load_summary(pool: &SqlitePool, id: &str) -> ApiResult<PageSummary> {
    let row: Option<SummaryRow> = sqlx::query_as(
        "SELECT id, parent_id, title, icon, position, updated_at,
                kind, workspace_id
         FROM pages WHERE id = ? AND deleted_at IS NULL",
    )
    .bind(id)
    .fetch_optional(pool)
    .await?;
    let Some((id, parent_id, title, icon, position, updated_at, kind, workspace_id)) = row else {
        return Err(ApiError::NotFound);
    };
    Ok(PageSummary {
        id,
        parent_id,
        title,
        icon,
        position,
        updated_at,
        kind,
        workspace_id,
    })
}

async fn load_page_version(pool: &SqlitePool, id: &str) -> ApiResult<Option<i64>> {
    let row: Option<(i64,)> =
        sqlx::query_as("SELECT version FROM pages WHERE id = ? AND deleted_at IS NULL")
            .bind(id)
            .fetch_optional(pool)
            .await?;
    Ok(row.map(|(version,)| version))
}

async fn ensure_live_page(pool: &SqlitePool, id: &str) -> ApiResult<()> {
    live_page_workspace(pool, id).await.map(|_| ())
}

async fn live_page_workspace(pool: &SqlitePool, id: &str) -> ApiResult<String> {
    let row: Option<(String,)> =
        sqlx::query_as("SELECT workspace_id FROM pages WHERE id = ? AND deleted_at IS NULL")
            .bind(id)
            .fetch_optional(pool)
            .await?;
    row.map(|(workspace_id,)| workspace_id)
        .ok_or(ApiError::NotFound)
}

async fn is_descendant(pool: &SqlitePool, node: &str, ancestor: &str) -> ApiResult<bool> {
    let row: Option<(i64,)> = sqlx::query_as(
        "WITH RECURSIVE chain(id, parent_id) AS (
             SELECT id, parent_id FROM pages WHERE id = ?
             UNION ALL
             SELECT p.id, p.parent_id FROM pages p JOIN chain ON p.id = chain.parent_id
         )
         SELECT 1 FROM chain WHERE id = ? LIMIT 1",
    )
    .bind(node)
    .bind(ancestor)
    .fetch_optional(pool)
    .await?;
    Ok(row.is_some())
}

async fn siblings(
    pool: &SqlitePool,
    parent: Option<&str>,
    exclude: Option<&str>,
) -> ApiResult<Vec<String>> {
    let rows: Vec<(String,)> = sqlx::query_as(
        "SELECT id FROM pages
         WHERE parent_id IS ? AND deleted_at IS NULL AND (? IS NULL OR id != ?)
         ORDER BY position",
    )
    .bind(parent)
    .bind(exclude)
    .bind(exclude)
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(|(id,)| id).collect())
}

/// Position for a new/reordered row among its siblings, resequencing in the
/// (never in practice) case that two neighbours are adjacent.
async fn position_for(
    pool: &SqlitePool,
    parent: Option<&str>,
    after: Option<&str>,
    exclude: Option<&str>,
) -> ApiResult<String> {
    if let Some(key) = try_position(pool, parent, after, exclude).await? {
        return Ok(key);
    }
    resequence(pool, parent, exclude).await?;
    try_position(pool, parent, after, exclude)
        .await?
        .ok_or_else(|| {
            ApiError::internal(anyhow::anyhow!("could not place page after resequencing"))
        })
}

async fn try_position(
    pool: &SqlitePool,
    parent: Option<&str>,
    after: Option<&str>,
    exclude: Option<&str>,
) -> ApiResult<Option<String>> {
    let rows: Vec<(String, String)> = sqlx::query_as(
        "SELECT id, position FROM pages
         WHERE parent_id IS ? AND deleted_at IS NULL AND (? IS NULL OR id != ?)
         ORDER BY position",
    )
    .bind(parent)
    .bind(exclude)
    .bind(exclude)
    .fetch_all(pool)
    .await?;

    let index = match after {
        Some(after) => rows
            .iter()
            .position(|(id, _)| id == after)
            .map(|i| i + 1)
            .unwrap_or(rows.len()),
        None => rows.len(),
    };
    let prev = index.checked_sub(1).and_then(|i| rows.get(i));
    let next = rows.get(index);
    Ok(position::between(
        prev.map(|(_, position)| position.as_str()),
        next.map(|(_, position)| position.as_str()),
    ))
}

async fn resequence(
    pool: &SqlitePool,
    parent: Option<&str>,
    exclude: Option<&str>,
) -> ApiResult<()> {
    let ids = siblings(pool, parent, exclude).await?;
    let keys = position::spaced(ids.len());
    let mut tx = pool.begin().await?;
    for (id, key) in ids.iter().zip(keys) {
        sqlx::query("UPDATE pages SET position = ? WHERE id = ?")
            .bind(key)
            .bind(id)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    Ok(())
}

/// Truncate on a char boundary so we never store invalid UTF-8 or split an emoji.
fn clip(value: String, max_chars: usize) -> String {
    if value.chars().count() <= max_chars {
        return value;
    }
    value.chars().take(max_chars).collect()
}
