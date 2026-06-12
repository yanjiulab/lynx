//! SQLite-backed [`super::ItemStore`] with sqlx.
//!
//! Uses a single `items` table. Pagination and name filtering are done in SQL
//! via `LIMIT` / `OFFSET` / `LIKE`.

use async_trait::async_trait;
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
use sqlx::{QueryBuilder, Row, SqlitePool};
use tracing::info;

use super::{
    CreateItemRequest, Item, ItemStore, ListQuery, PagedItems, StoreError, UpdateItemRequest,
};

/// Async SQLite client implementing [`ItemStore`].
pub struct SqliteStore {
    pool: SqlitePool,
}

impl SqliteStore {
    /// Opens or creates a SQLite database at `path`.
    ///
    /// Use `"sqlite::memory:"` for in-memory databases (tests).
    pub async fn connect(path: &str) -> anyhow::Result<Self> {
        let options: SqliteConnectOptions = path.parse()?;
        let options = options.create_if_missing(true);

        let pool = SqlitePoolOptions::new()
            .max_connections(5)
            .connect_with(options)
            .await?;

        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS items (
                id TEXT PRIMARY KEY NOT NULL,
                name TEXT NOT NULL,
                description TEXT,
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL
            )
            "#,
        )
        .execute(&pool)
        .await?;

        info!(path, "connected to sqlite");
        Ok(Self { pool })
    }

    fn map_row(row: &sqlx::sqlite::SqliteRow) -> Item {
        Item {
            id: row.get("id"),
            name: row.get("name"),
            description: row.get("description"),
            created_at: row.get("created_at"),
            updated_at: row.get("updated_at"),
        }
    }
}

#[async_trait]
impl ItemStore for SqliteStore {
    async fn list_items(&self, query: &ListQuery) -> Result<PagedItems, StoreError> {
        let limit = query.limit();
        let offset = query.offset();

        let mut count_builder = QueryBuilder::<sqlx::Sqlite>::new("SELECT COUNT(*) FROM items");
        if let Some(name) = &query.name {
            count_builder
                .push(" WHERE name LIKE ")
                .push_bind(format!("%{name}%"));
        }
        let total: i64 = count_builder
            .build_query_scalar()
            .fetch_one(&self.pool)
            .await
            .map_err(|e| StoreError::Database(e.to_string()))?;

        let mut list_builder =
            QueryBuilder::<sqlx::Sqlite>::new("SELECT id, name, description, created_at, updated_at FROM items");
        if let Some(name) = &query.name {
            list_builder
                .push(" WHERE name LIKE ")
                .push_bind(format!("%{name}%"));
        }
        list_builder
            .push(" ORDER BY created_at ASC LIMIT ")
            .push_bind(limit as i64)
            .push(" OFFSET ")
            .push_bind(offset as i64);

        let rows = list_builder
            .build()
            .fetch_all(&self.pool)
            .await
            .map_err(|e| StoreError::Database(e.to_string()))?;

        Ok(PagedItems {
            items: rows.iter().map(Self::map_row).collect(),
            page: query.page(),
            limit,
            total: total as u64,
        })
    }

    async fn get_item(&self, id: &str) -> Result<Option<Item>, StoreError> {
        let row = sqlx::query(
            "SELECT id, name, description, created_at, updated_at FROM items WHERE id = ?",
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| StoreError::Database(e.to_string()))?;

        Ok(row.as_ref().map(Self::map_row))
    }

    async fn create_item(&self, req: CreateItemRequest) -> Result<Item, StoreError> {
        let now = chrono::Utc::now().to_rfc3339();
        let item = Item {
            id: uuid::Uuid::new_v4().to_string(),
            name: req.name,
            description: req.description,
            created_at: now.clone(),
            updated_at: now,
        };

        sqlx::query(
            "INSERT INTO items (id, name, description, created_at, updated_at) VALUES (?, ?, ?, ?, ?)",
        )
        .bind(&item.id)
        .bind(&item.name)
        .bind(&item.description)
        .bind(&item.created_at)
        .bind(&item.updated_at)
        .execute(&self.pool)
        .await
        .map_err(|e| StoreError::Database(e.to_string()))?;

        Ok(item)
    }

    async fn update_item(&self, id: &str, req: UpdateItemRequest) -> Result<Option<Item>, StoreError> {
        let mut item = match self.get_item(id).await? {
            Some(item) => item,
            None => return Ok(None),
        };

        if let Some(name) = req.name {
            item.name = name;
        }
        if req.description.is_some() {
            item.description = req.description;
        }
        item.updated_at = chrono::Utc::now().to_rfc3339();

        sqlx::query(
            "UPDATE items SET name = ?, description = ?, updated_at = ? WHERE id = ?",
        )
        .bind(&item.name)
        .bind(&item.description)
        .bind(&item.updated_at)
        .bind(id)
        .execute(&self.pool)
        .await
        .map_err(|e| StoreError::Database(e.to_string()))?;

        Ok(Some(item))
    }

    async fn delete_item(&self, id: &str) -> Result<bool, StoreError> {
        let result = sqlx::query("DELETE FROM items WHERE id = ?")
            .bind(id)
            .execute(&self.pool)
            .await
            .map_err(|e| StoreError::Database(e.to_string()))?;

        Ok(result.rows_affected() > 0)
    }
}
