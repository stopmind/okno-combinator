mod gamejams;
mod schema;
mod submit;

use diesel_async::{
    AsyncMigrationHarness, AsyncPgConnection,
    pooled_connection::{AsyncDieselConnectionManager, PoolError, mobc::Pool},
};
use diesel_migrations::{EmbeddedMigrations, MigrationHarness, embed_migrations};
use std::error::Error;
use thiserror::Error;

pub use gamejams::*;
pub use submit::*;

#[derive(Debug, Error)]
#[error("failed to connect to database: {0}")]
pub enum DbConnectionError {
    ConnectionError(#[from] mobc::Error<PoolError>),
    MigrationError(#[from] Box<dyn Error + Send + Sync>),
}

#[derive(Debug, Error)]
#[error(transparent)]
pub enum DbError {
    ConnectionError(#[from] mobc::Error<PoolError>),
    QueryError(#[from] diesel::result::Error),
}

impl DbError {
    pub fn is_not_found(&self) -> bool {
        false
    }
}

pub type DbResult<T> = Result<T, DbError>;

pub struct Database {
    pool: Pool<AsyncPgConnection>,
}

const MIGRATIONS: EmbeddedMigrations = embed_migrations!("migrations");

impl Database {
    pub async fn connect(url: &str) -> Result<Self, DbConnectionError> {
        let pool = Pool::new(AsyncDieselConnectionManager::new(url));
        let mut harness = AsyncMigrationHarness::new(pool.get().await?);
        harness.run_pending_migrations(MIGRATIONS)?;

        Ok(Self { pool })
    }
}
