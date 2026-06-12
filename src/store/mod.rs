//! Storage abstraction: [`ItemStore`] trait with SQLite and Redis backends.
//!
//! # Backends
//!
//! | Backend | Type | Config |
//! |---------|------|--------|
//! | SQLite (default) | [`SqliteStore`] | `[sqlite] path` |
//! | Redis | [`RedisStore`] | `[redis] url` |
//!
//! Select via `[storage] backend = "sqlite" | "redis"` or `--storage-backend`.
//!
//! # Pagination
//!
//! [`ListQuery`] supports `page`, `limit`, and `name` filter. Responses wrap
//! items in [`PagedItems`] with a total count.

mod redis;
mod sqlite;

use std::sync::Arc;

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use thiserror::Error;
use utoipa::ToSchema;

pub use redis::RedisStore;
pub use sqlite::SqliteStore;

use crate::config::{AppConfig, StorageBackend};

/// Errors from storage operations, converted to [`crate::error::AppError::Store`].
#[derive(Debug, Error)]
pub enum StoreError {
    #[error("database error: {0}")]
    Database(String),
    #[error("serialization error: {0}")]
    Serialization(String),
}

/// A record exposed by the HTTP REST API.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct Item {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

/// Request body for `POST /api/items`.
#[derive(Debug, Deserialize, ToSchema)]
pub struct CreateItemRequest {
    pub name: String,
    pub description: Option<String>,
}

/// Request body for `PUT /api/items/{id}` (partial update).
#[derive(Debug, Deserialize, ToSchema)]
pub struct UpdateItemRequest {
    pub name: Option<String>,
    pub description: Option<String>,
}

/// Query parameters for `GET /api/items`.
///
/// # Examples
///
/// ```text
/// GET /api/items?page=2&limit=10&name=demo
/// ```
#[derive(Debug, Clone, Default, Deserialize, ToSchema, utoipa::IntoParams)]
pub struct ListQuery {
    /// Page number (1-based). Defaults to 1.
    #[param(minimum = 1)]
    pub page: Option<u32>,
    /// Items per page (1–100). Defaults to 20.
    #[param(minimum = 1, maximum = 100)]
    pub limit: Option<u32>,
    /// Case-insensitive substring filter on `name`.
    pub name: Option<String>,
}

impl ListQuery {
    /// Resolved page number (minimum 1).
    pub fn page(&self) -> u32 {
        self.page.unwrap_or(1).max(1)
    }

    /// Resolved page size (clamped to 1–100).
    pub fn limit(&self) -> u32 {
        self.limit.unwrap_or(20).clamp(1, 100)
    }

    /// SQL/ slice offset derived from page and limit.
    pub fn offset(&self) -> u64 {
        ((self.page() - 1) * self.limit()) as u64
    }
}

/// Paginated list response for `GET /api/items`.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct PagedItems {
    pub items: Vec<Item>,
    pub page: u32,
    pub limit: u32,
    pub total: u64,
}

/// Async CRUD interface shared by SQLite and Redis implementations.
#[async_trait]
pub trait ItemStore: Send + Sync {
    async fn list_items(&self, query: &ListQuery) -> Result<PagedItems, StoreError>;
    async fn get_item(&self, id: &str) -> Result<Option<Item>, StoreError>;
    async fn create_item(&self, req: CreateItemRequest) -> Result<Item, StoreError>;
    async fn update_item(&self, id: &str, req: UpdateItemRequest) -> Result<Option<Item>, StoreError>;
    async fn delete_item(&self, id: &str) -> Result<bool, StoreError>;
}

/// Instantiates the configured [`StorageBackend`].
pub async fn create_store(config: &AppConfig) -> anyhow::Result<Arc<dyn ItemStore>> {
    let store: Arc<dyn ItemStore> = match config.storage.backend {
        StorageBackend::Sqlite => Arc::new(SqliteStore::connect(&config.sqlite.path).await?),
        StorageBackend::Redis => Arc::new(RedisStore::connect(&config.redis.url).await?),
    };
    Ok(store)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn sqlite_pagination_and_filter() {
        let store = SqliteStore::connect("sqlite::memory:").await.unwrap();
        store
            .create_item(CreateItemRequest {
                name: "alpha".into(),
                description: None,
            })
            .await
            .unwrap();
        store
            .create_item(CreateItemRequest {
                name: "beta".into(),
                description: Some("second".into()),
            })
            .await
            .unwrap();

        let page = store
            .list_items(&ListQuery {
                page: Some(1),
                limit: Some(1),
                name: None,
            })
            .await
            .unwrap();
        assert_eq!(page.items.len(), 1);
        assert_eq!(page.total, 2);

        let filtered = store
            .list_items(&ListQuery {
                page: None,
                limit: None,
                name: Some("alp".into()),
            })
            .await
            .unwrap();
        assert_eq!(filtered.total, 1);
        assert_eq!(filtered.items[0].name, "alpha");
    }
}
