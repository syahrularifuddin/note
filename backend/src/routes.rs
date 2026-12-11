use axum::extract::DefaultBodyLimit;
use axum::routing::{delete, get, patch, post};
use axum::{middleware, Router};

use crate::auth;
use crate::error::ApiError;
use crate::pages;
use crate::search;
use crate::uploads;
use crate::workspaces;
use crate::AppState;

pub fn router(state: AppState) -> Router {
    // Everything except /health, login and the Google sign-in hops requires a
    // session cookie.
    let protected = Router::new()
        .route("/api/auth/logout", post(auth::logout))
        .route("/api/auth/me", get(auth::me))
        .route(
            "/api/workspaces",
            get(workspaces::list).post(workspaces::create),
        )
        .route(
            "/api/workspaces/{id}",
            patch(workspaces::rename).delete(workspaces::delete),
        )
        .route("/api/pages", get(pages::list).post(pages::create))
        .route(
            "/api/pages/{id}",
            get(pages::get).patch(pages::patch).delete(pages::trash),
        )
        .route("/api/pages/{id}/move", post(pages::move_page))
        .route("/api/pages/{id}/restore", post(pages::restore))
        .route("/api/pages/{id}/permanent", delete(pages::permanent))
        .route("/api/trash", get(pages::trash_list))
        .route("/api/search", get(search::search))
        .route(
            "/api/uploads",
            post(uploads::upload).layer(DefaultBodyLimit::max(uploads::body_limit())),
        )
        .route("/api/uploads/{id}", get(uploads::file))
        .route_layer(middleware::from_fn_with_state(
            state.clone(),
            auth::require_session,
        ));

    Router::new()
        .route("/health", get(health))
        .route(
            "/api/auth/login",
            post(auth::login).layer(DefaultBodyLimit::max(16 * 1024)),
        )
        .route("/api/auth/providers", get(auth::providers))
        .route("/api/auth/google", get(auth::google_start))
        .route("/api/auth/google/callback", get(auth::google_callback))
        .merge(protected)
        .fallback(not_found)
        // Runs for every mutating request, including login.
        .layer(middleware::from_fn(auth::check_origin))
        .with_state(state)
}

async fn health() -> &'static str {
    "ok"
}

async fn not_found() -> ApiError {
    ApiError::NotFound
}
