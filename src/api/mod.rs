//! HTTP REST API: axum router, utoipa OpenAPI, Swagger UI, and CORS.
//!
//! # Routes
//!
//! | Method | Path | Handler |
//! |--------|------|---------|
//! | GET | `/health` | `health` |
//! | GET | `/api/items` | `list_items` (paginated) |
//! | POST | `/api/items` | `create_item` |
//! | GET | `/api/items/{id}` | `get_item` |
//! | PUT | `/api/items/{id}` | `update_item` |
//! | DELETE | `/api/items/{id}` | `delete_item` |
//! | GET | `/swagger-ui` | Swagger UI |
//! | GET | `/api-docs/openapi.json` | OpenAPI spec |
//! | GET | `/ws` | WebSocket (when enabled) |
//!
//! # Testing without a port
//!
//! Use [`router`] with `tower::ServiceExt::oneshot` — see unit tests below and
//! `tests/api_integration.rs`.

mod docs;
mod handlers;

use axum::{Router, routing::get};
use tower_http::cors::{Any, CorsLayer};
use tower_http::trace::TraceLayer;
use tracing::info;
use utoipa::OpenApi;
use utoipa_swagger_ui::SwaggerUi;

use anyhow::Context;
use crate::config::AppConfig;

use docs::ApiDoc;

pub use handlers::AppState;

/// Builds the axum [`Router`] (usable in tests without binding TCP).
pub fn router(state: AppState, config: &AppConfig) -> Router {
    let mut router = Router::new()
        .merge(SwaggerUi::new("/swagger-ui").url("/api-docs/openapi.json", ApiDoc::openapi()))
        .route("/health", get(handlers::health))
        .route("/api/items", get(handlers::list_items).post(handlers::create_item))
        .route(
            "/api/items/{id}",
            get(handlers::get_item)
                .put(handlers::update_item)
                .delete(handlers::delete_item),
        );

    if config.server.websocket_enabled {
        router = router.route("/ws", get(crate::network::websocket::handler));
    }

    router
        .layer(cors_layer(&config.server.cors_allow_origins))
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}

fn cors_layer(origins: &[String]) -> CorsLayer {
    if origins.iter().any(|o| o == "*") {
        CorsLayer::new()
            .allow_origin(Any)
            .allow_methods(Any)
            .allow_headers(Any)
    } else {
        use axum::http::HeaderValue;

        let allowed = origins
            .iter()
            .filter_map(|o| HeaderValue::from_str(o).ok())
            .collect::<Vec<_>>();
        CorsLayer::new()
            .allow_origin(allowed)
            .allow_methods(Any)
            .allow_headers(Any)
    }
}

/// Binds the HTTP listener. Call before spawning [`serve`].
pub async fn bind(port: u16) -> anyhow::Result<tokio::net::TcpListener> {
    let addr = format!("0.0.0.0:{port}");
    tokio::net::TcpListener::bind(&addr)
        .await
        .with_context(|| format!("failed to bind http api on {addr}"))
}

/// Serves HTTP on a pre-bound listener until the task is aborted.
pub async fn serve(
    listener: tokio::net::TcpListener,
    state: AppState,
    config: AppConfig,
) -> anyhow::Result<()> {
    let app = router(state, &config);
    info!(
        addr = %listener.local_addr()?,
        swagger = "/swagger-ui",
        "http rest api listening"
    );

    axum::serve(listener, app).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use http_body_util::BodyExt;
    use tokio::sync::broadcast;
    use tower::ServiceExt;

    use super::*;
    use crate::config::AppConfig;
    use crate::store::SqliteStore;

    async fn test_state() -> AppState {
        let store = Arc::new(
            SqliteStore::connect("sqlite::memory:")
                .await
                .expect("sqlite"),
        ) as Arc<dyn crate::store::ItemStore>;
        let (events, _) = broadcast::channel(4);
        AppState { store, events }
    }

    #[tokio::test]
    async fn health_endpoint() {
        let app = router(test_state().await, &AppConfig::default());
        let response = app
            .oneshot(
                Request::builder()
                    .uri("/health")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn openapi_json_available() {
        let app = router(test_state().await, &AppConfig::default());
        let response = app
            .oneshot(
                Request::builder()
                    .uri("/api-docs/openapi.json")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = response.into_body().collect().await.unwrap().to_bytes();
        assert!(body.starts_with(b"{"));
    }
}
