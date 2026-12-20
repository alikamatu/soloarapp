use std::str::FromStr;
use std::time::Duration;

use log::LevelFilter;
use sqlx::migrate::Migrator;
use sqlx::postgres::{PgConnectOptions, PgPoolOptions};
use sqlx::{ConnectOptions, Connection, PgConnection, PgPool, Postgres, Transaction};

use super::DatabaseSettings;

/// Compile-time embedded SQLx migrator pointing at `backend/migrations`.
pub static MIGRATOR: Migrator = sqlx::migrate!("./migrations");

/// Shared PostgreSQL connection pool alias for repositories and services.
pub type DbPool = PgPool;

/// PostgreSQL transaction alias for multi-record atomic operations (e.g., bidding, imports).
pub type DbTransaction<'a> = Transaction<'a, Postgres>;

/// Parse and configure PostgreSQL connection options with application tagging and query logging.
pub fn build_connect_options(settings: &DatabaseSettings) -> Result<PgConnectOptions, sqlx::Error> {
    let statement_level = if settings.log_statements {
        LevelFilter::Debug
    } else {
        LevelFilter::Off
    };

    let options = PgConnectOptions::from_str(&settings.url)?
        .application_name(env!("CARGO_PKG_NAME"))
        .log_statements(statement_level)
        .log_slow_statements(
            LevelFilter::Warn,
            Duration::from_millis(settings.slow_query_threshold_ms),
        );

    Ok(options)
}

fn pool_options(settings: &DatabaseSettings) -> PgPoolOptions {
    PgPoolOptions::new()
        .max_connections(settings.max_connections)
        .min_connections(settings.min_connections)
        .acquire_timeout(Duration::from_secs(settings.acquire_timeout_secs))
        .idle_timeout(Duration::from_secs(settings.idle_timeout_secs))
        .max_lifetime(Duration::from_secs(settings.max_lifetime_secs))
        .test_before_acquire(true)
}

/// Establish an active PostgreSQL connection pool.
/// If `PoolTimedOut` occurs, attempts a direct single connection to surface the underlying
/// TCP, TLS, authentication, or server-limit error that SQLx's pool otherwise masks.
pub async fn create_pool(settings: &DatabaseSettings) -> Result<DbPool, sqlx::Error> {
    let connect_options = build_connect_options(settings)?;
    match pool_options(settings)
        .connect_with(connect_options.clone())
        .await
    {
        Ok(pool) => Ok(pool),
        Err(sqlx::Error::PoolTimedOut) => {
            tracing::error!(
                acquire_timeout_secs = settings.acquire_timeout_secs,
                "PostgreSQL pool timed out while connecting; probing direct connection for root cause"
            );
            match tokio::time::timeout(
                Duration::from_secs(settings.acquire_timeout_secs.max(10)),
                PgConnection::connect_with(&connect_options),
            )
            .await
            {
                Ok(Ok(conn)) => {
                    let _ = conn.close().await;
                    Err(sqlx::Error::PoolTimedOut)
                }
                Ok(Err(underlying)) => {
                    tracing::error!(error = %underlying, "direct PostgreSQL connection failed");
                    Err(underlying)
                }
                Err(_) => {
                    tracing::error!("direct PostgreSQL connection also timed out (check host, port, firewall, or database status)");
                    Err(sqlx::Error::PoolTimedOut)
                }
            }
        }
        Err(err) => Err(err),
    }
}

/// Create a lazy PostgreSQL connection pool that establishes connections on first query.
/// Useful for router/unit tests that do not require a live PostgreSQL instance.
pub fn create_lazy_pool(settings: &DatabaseSettings) -> Result<DbPool, sqlx::Error> {
    let connect_options = build_connect_options(settings)?;
    Ok(PgPoolOptions::new()
        .max_connections(settings.max_connections)
        .acquire_timeout(Duration::from_secs(settings.acquire_timeout_secs))
        .idle_timeout(Duration::from_secs(settings.idle_timeout_secs))
        .max_lifetime(Duration::from_secs(settings.max_lifetime_secs))
        .connect_lazy_with(connect_options))
}

/// Begin a new PostgreSQL transaction.
pub async fn begin_tx(pool: &DbPool) -> Result<DbTransaction<'_>, sqlx::Error> {
    pool.begin().await
}

/// Apply all pending SQLx migrations embedded from `./migrations`.
pub async fn run_migrations(pool: &DbPool) -> Result<(), sqlx::migrate::MigrateError> {
    MIGRATOR.run(pool).await
}

/// Revert applied SQLx migrations down to `target_version` (use `0` to revert all).
pub async fn revert_migrations(
    pool: &DbPool,
    target_version: i64,
) -> Result<(), sqlx::migrate::MigrateError> {
    MIGRATOR.undo(pool, target_version).await
}

/// Verify PostgreSQL connectivity for readiness probes.
pub async fn check_connection(pool: &DbPool) -> Result<(), sqlx::Error> {
    sqlx::query_scalar::<_, i32>("SELECT 1")
        .fetch_one(pool)
        .await
        .map(|_| ())
}
