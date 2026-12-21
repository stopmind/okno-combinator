mod gamejams;
pub mod schema;
mod submit;
pub mod users;

use diesel_async::{
    AsyncMigrationHarness, AsyncPgConnection,
    pooled_connection::{AsyncDieselConnectionManager, PoolError, mobc::Pool},
};
use diesel_migrations::{EmbeddedMigrations, MigrationHarness, embed_migrations};
use std::error::Error;
use thiserror::Error;

use crate::{AResult, service};
pub use gamejams::*;
pub use submit::*;

#[derive(Debug, Error)]
#[error("failed to connect to database: {0}")]
pub enum DbConnectionError {
    ConnectionError(#[from] mobc::Error<PoolError>),
    MigrationError(#[from] Box<dyn Error + Send + Sync>),
}

#[derive(Debug, Error)]
pub enum DbError {
    #[error(transparent)]
    ConnectionError(#[from] mobc::Error<PoolError>),
    #[error(transparent)]
    QueryError(#[from] diesel::result::Error),
    #[error("invalid role: {0}")]
    InvalidRole(i32),
    #[error("user not found")]
    UserNotFound,
}

impl DbError {
    pub fn is_not_found(&self) -> bool {
        matches!(self, DbError::UserNotFound)
    }
}

pub type DbResult<T> = Result<T, DbError>;

pub trait DbResultExt<T> {
    fn user_not_found(self) -> DbResult<T>;
    fn into_model_result(self) -> AResult<T>;
}

impl<T> DbResultExt<T> for DbResult<T> {
    fn user_not_found(self) -> DbResult<T> {
        if let Err(DbError::QueryError(diesel::result::Error::NotFound)) = self {
            Err(DbError::UserNotFound)
        } else {
            self
        }
    }

    fn into_model_result(self) -> AResult<T> {
        match self {
            Err(DbError::UserNotFound) => Err(service::users::UserIdNotFound.into()),
            Err(err) => Err(err.into()),
            Ok(val) => Ok(val),
        }
    }
}

#[derive(Clone)]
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
