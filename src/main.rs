extern crate core;

pub mod api;
mod config;
mod db;
pub mod model;

use crate::{config::Config, db::Database, model::users::Users};
use log::LevelFilter;
use crate::model::submissions::Submissions;

pub type AResult<T> = anyhow::Result<T>;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    stop_log::init(None, LevelFilter::Info);

    let config = Config::load()?;
    let db = Database::connect(&config.database_url).await?;
    let users = Users::new(db.clone());
    let subs = Submissions::new(db.clone());

    tokio::spawn(users.clear_token_worker());

    api::serve(db, config, users, subs).await;

    Ok(())
}
