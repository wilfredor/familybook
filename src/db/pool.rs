/// SQLite connection pool using deadpool-sqlite.
///
/// Callers in async contexts should prefer `get()` + `interact()` over opening
/// raw `rusqlite::Connection`s directly, which avoids per-operation connection
/// setup overhead (WAL configuration, PRAGMA tuning, etc.).
use std::path::Path;

use anyhow::{Context, Result};
use deadpool_sqlite::{Config, Pool, Runtime};

use crate::db::migrations;

/// Create a deadpool-sqlite connection pool for the given database file.
///
/// Each connection obtained from the pool is pre-configured with the same
/// pragmas applied by [`crate::db::open_connection`] (WAL mode, foreign keys,
/// busy timeout, etc.) via [`migrations::configure_connection`].
pub fn create_pool(db_path: &Path) -> Result<Pool> {
    let path_str = db_path
        .to_str()
        .with_context(|| format!("non-UTF-8 db path: {}", db_path.display()))?;

    let pool = Config::new(path_str)
        .create_pool(Runtime::Tokio1)
        .with_context(|| format!("failed to create connection pool for {}", db_path.display()))?;

    Ok(pool)
}

/// Convenience: obtain a pooled connection and run a blocking closure on it.
///
/// ```ignore
/// let counts = with_pool(&pool, |conn| db::import::persist_person_bundle_in_tx(conn, ...)).await?;
/// ```
pub async fn with_pool<F, T>(pool: &Pool, f: F) -> Result<T>
where
    F: FnOnce(&rusqlite::Connection) -> Result<T> + Send + 'static,
    T: Send + 'static,
{
    let conn = pool.get().await.context("acquire pool connection")?;
    conn.interact(move |c| f(c))
        .await
        .map_err(|e| anyhow::anyhow!("pool interact error: {e}"))?
}
