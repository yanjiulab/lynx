//! Redis-backed [`super::ItemStore`] with JSON-serialized values.
//!
//! # Key layout
//!
//! ```text
//! lynx:items:index  →  SET { id1, id2, ... }
//! lynx:items:{id}   →  JSON string
//! ```
//!
//! Pagination filters in memory after fetching all IDs (acceptable for a demo).

use async_trait::async_trait;
use redis::aio::ConnectionManager;
use redis::AsyncCommands;
use tracing::info;

use super::{
    CreateItemRequest, Item, ItemStore, ListQuery, PagedItems, StoreError, UpdateItemRequest,
};

const ITEMS_INDEX_KEY: &str = "lynx:items:index";
const ITEM_KEY_PREFIX: &str = "lynx:items:";

/// Async Redis client implementing [`ItemStore`].
pub struct RedisStore {
    conn: ConnectionManager,
}

impl RedisStore {
    /// Connects using a Redis URL such as `redis://127.0.0.1:6379`.
    pub async fn connect(url: &str) -> anyhow::Result<Self> {
        let client = redis::Client::open(url).map_err(|e| StoreError::Database(e.to_string()))?;
        let conn = ConnectionManager::new(client)
            .await
            .map_err(|e| StoreError::Database(e.to_string()))?;
        info!(url, "connected to redis");
        Ok(Self { conn })
    }

    fn item_key(id: &str) -> String {
        format!("{ITEM_KEY_PREFIX}{id}")
    }

    async fn all_items(&self) -> Result<Vec<Item>, StoreError> {
        let mut conn = self.conn.clone();
        let ids: Vec<String> = conn
            .smembers(ITEMS_INDEX_KEY)
            .await
            .map_err(|e| StoreError::Database(e.to_string()))?;

        let mut items = Vec::new();
        for id in ids {
            if let Some(item) = self.get_item(&id).await? {
                items.push(item);
            }
        }
        items.sort_by(|a, b| a.created_at.cmp(&b.created_at));
        Ok(items)
    }
}

#[async_trait]
impl ItemStore for RedisStore {
    async fn list_items(&self, query: &ListQuery) -> Result<PagedItems, StoreError> {
        let mut items = self.all_items().await?;

        if let Some(name) = &query.name {
            let needle = name.to_lowercase();
            items.retain(|item| item.name.to_lowercase().contains(&needle));
        }

        let total = items.len() as u64;
        let offset = query.offset() as usize;
        let limit = query.limit() as usize;
        let page_items = items
            .into_iter()
            .skip(offset)
            .take(limit)
            .collect();

        Ok(PagedItems {
            items: page_items,
            page: query.page(),
            limit: query.limit(),
            total,
        })
    }

    async fn get_item(&self, id: &str) -> Result<Option<Item>, StoreError> {
        let mut conn = self.conn.clone();
        let key = Self::item_key(id);
        let raw: Option<String> = conn
            .get(&key)
            .await
            .map_err(|e| StoreError::Database(e.to_string()))?;

        raw.map(|json| {
            serde_json::from_str(&json).map_err(|e| StoreError::Serialization(e.to_string()))
        })
        .transpose()
    }

    async fn create_item(&self, req: CreateItemRequest) -> Result<Item, StoreError> {
        let mut conn = self.conn.clone();
        let now = chrono::Utc::now().to_rfc3339();
        let item = Item {
            id: uuid::Uuid::new_v4().to_string(),
            name: req.name,
            description: req.description,
            created_at: now.clone(),
            updated_at: now,
        };

        let key = Self::item_key(&item.id);
        let json = serde_json::to_string(&item)
            .map_err(|e| StoreError::Serialization(e.to_string()))?;

        conn.set::<_, _, ()>(&key, &json)
            .await
            .map_err(|e| StoreError::Database(e.to_string()))?;
        conn.sadd::<_, _, ()>(ITEMS_INDEX_KEY, &item.id)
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

        let mut conn = self.conn.clone();
        let key = Self::item_key(id);
        let json = serde_json::to_string(&item)
            .map_err(|e| StoreError::Serialization(e.to_string()))?;
        conn.set::<_, _, ()>(&key, &json)
            .await
            .map_err(|e| StoreError::Database(e.to_string()))?;

        Ok(Some(item))
    }

    async fn delete_item(&self, id: &str) -> Result<bool, StoreError> {
        let mut conn = self.conn.clone();
        let key = Self::item_key(id);
        let removed: i32 = conn
            .del(&key)
            .await
            .map_err(|e| StoreError::Database(e.to_string()))?;
        conn.srem::<_, _, ()>(ITEMS_INDEX_KEY, id)
            .await
            .map_err(|e| StoreError::Database(e.to_string()))?;
        Ok(removed > 0)
    }
}
