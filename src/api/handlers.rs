//! HTTP handler functions with utoipa path annotations and [`crate::error::AppError`].
//!
//! Handlers return `Result<_, AppError>` so axum produces unified JSON errors.
//! List endpoints demonstrate axum's [`Query`] extractor for pagination.

use std::sync::Arc;

use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
};
use tokio::sync::broadcast;
use tracing::instrument;
use utoipa::ToSchema;

use crate::error::AppError;
use crate::store::{
    CreateItemRequest, Item, ItemStore, ListQuery, PagedItems, UpdateItemRequest,
};

/// Shared state injected into every HTTP / WebSocket handler.
#[derive(Clone)]
pub struct AppState {
    /// Pluggable storage (SQLite or Redis).
    pub store: Arc<dyn ItemStore>,
    /// Broadcast channel for timer ticks consumed by WebSocket clients.
    pub events: broadcast::Sender<String>,
}

/// JSON body for `GET /health`.
#[derive(Debug, serde::Serialize, ToSchema)]
pub struct HealthResponse {
    pub status: String,
    pub service: String,
}

/// `GET /health` — liveness probe (does not touch storage).
#[utoipa::path(
    get,
    path = "/health",
    tag = "lynx",
    responses(
        (status = 200, description = "Service is alive", body = HealthResponse)
    )
)]
pub async fn health() -> Json<HealthResponse> {
    Json(HealthResponse {
        status: "ok".into(),
        service: "lynx".into(),
    })
}

/// `GET /api/items` — paginated list with optional `name` filter.
#[utoipa::path(
    get,
    path = "/api/items",
    tag = "lynx",
    params(ListQuery),
    responses(
        (status = 200, description = "Paged item list", body = PagedItems),
        (status = 400, description = "Validation error", body = crate::error::ErrorBody),
        (status = 500, description = "Store error", body = crate::error::ErrorBody),
    )
)]
#[instrument(skip(state))]
pub async fn list_items(
    State(state): State<AppState>,
    Query(query): Query<ListQuery>,
) -> Result<Json<PagedItems>, AppError> {
    if query.page == Some(0) {
        return Err(AppError::validation("page must be >= 1"));
    }
    let page = state.store.list_items(&query).await?;
    Ok(Json(page))
}

/// `GET /api/items/{id}` — fetch one item by UUID.
#[utoipa::path(
    get,
    path = "/api/items/{id}",
    tag = "lynx",
    params(("id" = String, Path, description = "Item UUID")),
    responses(
        (status = 200, description = "Item found", body = Item),
        (status = 404, description = "Not found", body = crate::error::ErrorBody),
    )
)]
#[instrument(skip(state))]
pub async fn get_item(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<Item>, AppError> {
    match state.store.get_item(&id).await? {
        Some(item) => Ok(Json(item)),
        None => Err(AppError::not_found(format!("item '{id}' not found"))),
    }
}

/// `POST /api/items` — create a new item.
#[utoipa::path(
    post,
    path = "/api/items",
    tag = "lynx",
    request_body = CreateItemRequest,
    responses(
        (status = 201, description = "Created", body = Item),
        (status = 400, description = "Validation error", body = crate::error::ErrorBody),
    )
)]
#[instrument(skip(state, req))]
pub async fn create_item(
    State(state): State<AppState>,
    Json(req): Json<CreateItemRequest>,
) -> Result<(StatusCode, Json<Item>), AppError> {
    if req.name.trim().is_empty() {
        return Err(AppError::validation("name must not be empty"));
    }
    let item = state.store.create_item(req).await?;
    Ok((StatusCode::CREATED, Json(item)))
}

/// `PUT /api/items/{id}` — partial update.
#[utoipa::path(
    put,
    path = "/api/items/{id}",
    tag = "lynx",
    params(("id" = String, Path, description = "Item UUID")),
    request_body = UpdateItemRequest,
    responses(
        (status = 200, description = "Updated", body = Item),
        (status = 404, description = "Not found", body = crate::error::ErrorBody),
    )
)]
#[instrument(skip(state, req))]
pub async fn update_item(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(req): Json<UpdateItemRequest>,
) -> Result<Json<Item>, AppError> {
    match state.store.update_item(&id, req).await? {
        Some(item) => Ok(Json(item)),
        None => Err(AppError::not_found(format!("item '{id}' not found"))),
    }
}

/// `DELETE /api/items/{id}` — remove an item (`204 No Content` on success).
#[utoipa::path(
    delete,
    path = "/api/items/{id}",
    tag = "lynx",
    params(("id" = String, Path, description = "Item UUID")),
    responses(
        (status = 204, description = "Deleted"),
        (status = 404, description = "Not found", body = crate::error::ErrorBody),
    )
)]
#[instrument(skip(state))]
pub async fn delete_item(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<StatusCode, AppError> {
    if state.store.delete_item(&id).await? {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(AppError::not_found(format!("item '{id}' not found")))
    }
}
