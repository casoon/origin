use crate::{Secret, SecretKey, SecretStore};
use async_trait::async_trait;
use origin_domain::Result;
use std::collections::HashMap;
use std::fmt;
use std::sync::Arc;
use tokio::sync::RwLock;

/// In-memory caching decorator for any [`SecretStore`].
///
/// Periodic sync loops and API calls read credentials frequently. Without a cache,
/// every read hits the operating system credential store — which is slow and, on macOS,
/// can trigger repeated authorization prompts when a user selects "Allow" once.
///
/// Reads are served from process memory after the first lookup (including negative
/// lookups). Writes and deletes write through to the inner store before updating the
/// cache, serialized under the write lock so the cache and backend cannot drift apart.
pub struct CachedSecretStore {
    inner: Arc<dyn SecretStore>,
    cache: RwLock<HashMap<SecretKey, Option<Secret>>>,
}

impl fmt::Debug for CachedSecretStore {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CachedSecretStore")
            .field("inner", &self.inner)
            .finish_non_exhaustive()
    }
}

impl CachedSecretStore {
    pub fn new(inner: Arc<dyn SecretStore>) -> Self {
        Self {
            inner,
            cache: RwLock::new(HashMap::new()),
        }
    }

    /// Drop a single cached entry so the next [`SecretStore::get`] reads from the
    /// underlying store again.
    pub async fn invalidate(&self, key: &SecretKey) {
        self.cache.write().await.remove(key);
    }

    /// Drop all cached entries.
    pub async fn clear_cache(&self) {
        self.cache.write().await.clear();
    }
}

#[async_trait]
impl SecretStore for CachedSecretStore {
    async fn get(&self, key: &SecretKey) -> Result<Option<Secret>> {
        if let Some(cached) = self.cache.read().await.get(key) {
            return Ok(cached.clone());
        }

        let mut cache = self.cache.write().await;
        if let Some(cached) = cache.get(key) {
            return Ok(cached.clone());
        }

        let value = self.inner.get(key).await?;
        cache.insert(key.clone(), value.clone());
        Ok(value)
    }

    async fn set(&self, key: &SecretKey, value: Secret) -> Result<()> {
        let mut cache = self.cache.write().await;
        self.inner.set(key, value.clone()).await?;
        cache.insert(key.clone(), Some(value));
        Ok(())
    }

    async fn delete(&self, key: &SecretKey) -> Result<()> {
        let mut cache = self.cache.write().await;
        self.inner.delete(key).await?;
        cache.insert(key.clone(), None);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::MemorySecretStore;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[derive(Debug)]
    struct CountingStore {
        inner: MemorySecretStore,
        gets: AtomicUsize,
        sets: AtomicUsize,
        deletes: AtomicUsize,
    }

    impl CountingStore {
        fn new() -> Self {
            Self {
                inner: MemorySecretStore::new(),
                gets: AtomicUsize::new(0),
                sets: AtomicUsize::new(0),
                deletes: AtomicUsize::new(0),
            }
        }
    }

    #[async_trait]
    impl SecretStore for CountingStore {
        async fn get(&self, key: &SecretKey) -> Result<Option<Secret>> {
            self.gets.fetch_add(1, Ordering::SeqCst);
            self.inner.get(key).await
        }

        async fn set(&self, key: &SecretKey, value: Secret) -> Result<()> {
            self.sets.fetch_add(1, Ordering::SeqCst);
            self.inner.set(key, value).await
        }

        async fn delete(&self, key: &SecretKey) -> Result<()> {
            self.deletes.fetch_add(1, Ordering::SeqCst);
            self.inner.delete(key).await
        }
    }

    #[tokio::test]
    async fn repeated_reads_hit_inner_store_only_once() {
        let backing = Arc::new(CountingStore::new());
        let key = SecretKey::new("app", "token");
        backing
            .set(&key, Secret::new("secret-value"))
            .await
            .expect("seed");

        let cached = CachedSecretStore::new(backing.clone());

        assert_eq!(
            cached
                .get(&key)
                .await
                .expect("first")
                .expect("present")
                .expose(),
            "secret-value"
        );
        assert_eq!(
            cached
                .get(&key)
                .await
                .expect("second")
                .expect("present")
                .expose(),
            "secret-value"
        );
        assert_eq!(backing.gets.load(Ordering::SeqCst), 1);

        cached.invalidate(&key).await;
        assert_eq!(
            cached
                .get(&key)
                .await
                .expect("after invalidate")
                .expect("present")
                .expose(),
            "secret-value"
        );
        assert_eq!(backing.gets.load(Ordering::SeqCst), 2);
    }

    #[tokio::test]
    async fn negative_lookups_are_cached_until_written() {
        let backing = Arc::new(CountingStore::new());
        let key = SecretKey::new("app", "missing");
        let cached = CachedSecretStore::new(backing.clone());

        assert!(cached.get(&key).await.expect("first").is_none());
        assert!(cached.get(&key).await.expect("second").is_none());
        assert_eq!(backing.gets.load(Ordering::SeqCst), 1);

        cached
            .set(&key, Secret::new("now-present"))
            .await
            .expect("set");
        assert_eq!(
            cached
                .get(&key)
                .await
                .expect("after set")
                .expect("present")
                .expose(),
            "now-present"
        );
        assert_eq!(backing.gets.load(Ordering::SeqCst), 1);
    }
}
