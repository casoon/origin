use origin_secrets::{CachedSecretStore, FileSecretStore, MemorySecretStore};
use std::sync::Arc;

#[tokio::test]
async fn memory_store_satisfies_the_secret_store_contract() {
    origin_secrets::contract::run_all(&MemorySecretStore::new(), "origin-memory-test").await;
}

#[tokio::test]
async fn cached_store_satisfies_the_secret_store_contract() {
    let store = CachedSecretStore::new(Arc::new(MemorySecretStore::new()));
    origin_secrets::contract::run_all(&store, "origin-cached-test").await;
}

#[tokio::test]
async fn file_store_satisfies_the_secret_store_contract() {
    let dir = std::env::temp_dir().join(format!(
        "origin-file-secret-contract-{}",
        std::process::id()
    ));
    let store = FileSecretStore::new(dir.join("credentials.json"));
    origin_secrets::contract::run_all(&store, "origin-file-test").await;
    let _ = std::fs::remove_dir_all(&dir);
}
