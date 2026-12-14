use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde_json::json;

#[derive(Debug)]
pub enum ApiError {
    Unauthorized,
    Forbidden,
    /// A reveal of a passphrase-protected secret presented the wrong proof.
    WrongPassphrase {
        attempts_left: i64,
    },
    NotFound,
    BadRequest(String),
    Conflict {
        current_version: i64,
    },
    PayloadTooLarge,
    UnsupportedMediaType(String),
    Internal(anyhow::Error),
}

impl ApiError {
    pub fn internal(err: impl Into<anyhow::Error>) -> Self {
        let err = err.into();
        tracing::error!("internal error: {err:#}");
        Self::Internal(err)
    }
}

impl From<sqlx::Error> for ApiError {
    fn from(err: sqlx::Error) -> Self {
        Self::internal(err)
    }
}

impl From<std::io::Error> for ApiError {
    fn from(err: std::io::Error) -> Self {
        Self::internal(err)
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        match self {
            Self::Unauthorized => (
                StatusCode::UNAUTHORIZED,
                Json(json!({ "error": "unauthorized", "message": "Log in first." })),
            )
                .into_response(),
            Self::Forbidden => (
                StatusCode::FORBIDDEN,
                Json(json!({ "error": "forbidden", "message": "This request is not allowed." })),
            )
                .into_response(),
            Self::WrongPassphrase { attempts_left } => (
                StatusCode::FORBIDDEN,
                Json(json!({
                    "error": "wrong_passphrase",
                    "message": "Wrong passphrase.",
                    "attempts_left": attempts_left,
                })),
            )
                .into_response(),
            Self::NotFound => (
                StatusCode::NOT_FOUND,
                Json(json!({ "error": "not_found", "message": "Not found." })),
            )
                .into_response(),
            Self::BadRequest(message) => (
                StatusCode::BAD_REQUEST,
                Json(json!({ "error": "bad_request", "message": message })),
            )
                .into_response(),
            // The version in the payload is what the UI needs to offer
            // "reload or overwrite without losing what I typed".
            Self::Conflict { current_version } => (
                StatusCode::CONFLICT,
                Json(json!({
                    "error": "version_conflict",
                    "message": "This page changed in another tab.",
                    "current_version": current_version,
                })),
            )
                .into_response(),
            Self::PayloadTooLarge => (
                StatusCode::PAYLOAD_TOO_LARGE,
                Json(json!({
                    "error": "payload_too_large",
                    "message": "That file is too large (max 10 MB).",
                })),
            )
                .into_response(),
            Self::UnsupportedMediaType(message) => (
                StatusCode::UNSUPPORTED_MEDIA_TYPE,
                Json(json!({ "error": "unsupported_media_type", "message": message })),
            )
                .into_response(),
            Self::Internal(err) => {
                let _ = err;
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(json!({
                        "error": "internal_error",
                        "message": "Something went wrong on the server.",
                    })),
                )
                    .into_response()
            }
        }
    }
}

pub type ApiResult<T> = Result<T, ApiError>;
