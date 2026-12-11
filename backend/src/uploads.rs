use axum::extract::{Multipart, Path, State};
use axum::http::{header, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::{Extension, Json};
use serde::Serialize;
use uuid::Uuid;

use crate::auth::UserId;
use crate::db;
use crate::error::{ApiError, ApiResult};
use crate::AppState;

pub const MAX_UPLOAD_BYTES: usize = 10 * 1024 * 1024;
const MAX_MULTIPART_BYTES: usize = MAX_UPLOAD_BYTES + 1024 * 1024;

pub fn body_limit() -> usize {
    MAX_MULTIPART_BYTES
}

#[derive(Debug, Serialize)]
pub struct UploadResponse {
    pub id: String,
    pub url: String,
    pub mime: String,
    pub size: usize,
}

pub async fn upload(
    State(state): State<AppState>,
    Extension(user): Extension<UserId>,
    mut multipart: Multipart,
) -> ApiResult<Json<UploadResponse>> {
    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|err| ApiError::BadRequest(format!("invalid upload: {err}")))?
    {
        if field.name() != Some("file") {
            continue;
        }
        let data = field
            .bytes()
            .await
            .map_err(|err| ApiError::BadRequest(format!("invalid upload: {err}")))?;
        if data.len() > MAX_UPLOAD_BYTES {
            return Err(ApiError::PayloadTooLarge);
        }
        // Trust the bytes, not the extension or the browser's Content-Type.
        let Some((mime, ext)) = sniff(&data) else {
            return Err(ApiError::UnsupportedMediaType(
                "Only PNG, JPEG, GIF and WebP images are allowed.".into(),
            ));
        };

        let id = Uuid::new_v4().to_string();
        let filename = format!("{id}.{ext}");
        tokio::fs::write(state.uploads_dir.join(&filename), &data).await?;
        sqlx::query(
            "INSERT INTO uploads (id, filename, mime, size, created_at, user_id)
             VALUES (?, ?, ?, ?, ?, ?)",
        )
        .bind(&id)
        .bind(&filename)
        .bind(mime)
        .bind(data.len() as i64)
        .bind(db::now_ms())
        .bind(&user.0)
        .execute(&state.db)
        .await?;

        return Ok(Json(UploadResponse {
            url: format!("/api/uploads/{id}"),
            id,
            mime: mime.to_string(),
            size: data.len(),
        }));
    }
    Err(ApiError::BadRequest("missing `file` field".into()))
}

pub async fn file(
    State(state): State<AppState>,
    Extension(user): Extension<UserId>,
    Path(id): Path<String>,
) -> ApiResult<Response> {
    let row: Option<(String, String)> =
        sqlx::query_as("SELECT filename, mime FROM uploads WHERE id = ? AND user_id = ?")
            .bind(&id)
            .bind(&user.0)
            .fetch_optional(&state.db)
            .await?;
    let Some((filename, mime)) = row else {
        return Err(ApiError::NotFound);
    };
    let bytes = match tokio::fs::read(state.uploads_dir.join(&filename)).await {
        Ok(bytes) => bytes,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Err(ApiError::NotFound),
        Err(err) => return Err(ApiError::from(err)),
    };

    let mut response = (StatusCode::OK, bytes).into_response();
    let headers = response.headers_mut();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_str(&mime).map_err(ApiError::internal)?,
    );
    headers.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("private, max-age=31536000, immutable"),
    );
    headers.insert(
        "x-content-type-options",
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(
        header::CONTENT_DISPOSITION,
        HeaderValue::from_static("inline"),
    );
    Ok(response)
}

fn sniff(bytes: &[u8]) -> Option<(&'static str, &'static str)> {
    if bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a]) {
        Some(("image/png", "png"))
    } else if bytes.starts_with(&[0xff, 0xd8, 0xff]) {
        Some(("image/jpeg", "jpg"))
    } else if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        Some(("image/gif", "gif"))
    } else if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Some(("image/webp", "webp"))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sniffs_images_by_content() {
        assert_eq!(
            sniff(&[0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a, 0, 0]).map(|t| t.1),
            Some("png")
        );
        assert_eq!(sniff(&[0xff, 0xd8, 0xff, 0xe0]).map(|t| t.1), Some("jpg"));
        assert_eq!(sniff(b"GIF89a....").map(|t| t.1), Some("gif"));
        assert_eq!(sniff(b"RIFF\0\0\0\0WEBPVP8 ").map(|t| t.1), Some("webp"));
        assert_eq!(sniff(b"<svg xmlns=\"http://www.w3.org/2000/svg\"/>"), None);
        assert_eq!(sniff(b"not an image"), None);
    }
}
