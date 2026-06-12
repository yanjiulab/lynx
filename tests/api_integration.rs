//! Integration tests for the HTTP API.

use std::sync::Arc;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use lynx::api::{self, AppState};
use lynx::config::AppConfig;
use lynx::store::{ItemStore, SqliteStore};
use tokio::sync::broadcast;
use tower::ServiceExt;

async fn test_app() -> axum::Router {
    let store = Arc::new(
        SqliteStore::connect("sqlite::memory:")
            .await
            .expect("sqlite"),
    ) as Arc<dyn ItemStore>;
    let (events, _) = broadcast::channel(4);
    let state = AppState { store, events };
    api::router(state, &AppConfig::default())
}

#[tokio::test]
async fn create_and_list_with_pagination() {
    let app = test_app().await;

    let create = Request::builder()
        .method("POST")
        .uri("/api/items")
        .header("content-type", "application/json")
        .body(Body::from(r#"{"name":"alpha","description":"first"}"#))
        .unwrap();

    let response = app.clone().oneshot(create).await.unwrap();
    assert_eq!(response.status(), StatusCode::CREATED);

    let list = Request::builder()
        .uri("/api/items?page=1&limit=10&name=alp")
        .body(Body::empty())
        .unwrap();

    let response = app.oneshot(list).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);

    let body = response.into_body().collect().await.unwrap().to_bytes();
    let json: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(json["total"], 1);
    assert_eq!(json["items"][0]["name"], "alpha");
}

#[tokio::test]
async fn validation_error_on_empty_name() {
    let app = test_app().await;

    let create = Request::builder()
        .method("POST")
        .uri("/api/items")
        .header("content-type", "application/json")
        .body(Body::from(r#"{"name":"  "}"#))
        .unwrap();

    let response = app.oneshot(create).await.unwrap();
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);

    let body = response.into_body().collect().await.unwrap().to_bytes();
    let json: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(json["code"], "VALIDATION");
}

#[tokio::test]
async fn not_found_returns_unified_error() {
    let app = test_app().await;

    let get = Request::builder()
        .uri("/api/items/missing-id")
        .body(Body::empty())
        .unwrap();

    let response = app.oneshot(get).await.unwrap();
    assert_eq!(response.status(), StatusCode::NOT_FOUND);

    let body = response.into_body().collect().await.unwrap().to_bytes();
    let json: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(json["code"], "NOT_FOUND");
}
