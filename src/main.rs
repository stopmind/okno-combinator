pub mod api;
mod config;
mod db;
pub mod service;

use crate::{
    config::Config,
    db::Database,
    service::{
        itch_data::ItchData, submissions::Submissions, user_card::start_cards_generation_worker,
        users::Users,
    },
};
use log::LevelFilter;
use std::sync::Arc;

pub type AResult<T> = anyhow::Result<T>;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    stop_log::init(None, LevelFilter::Info);

    let config = Arc::new(Config::load()?);
    let requester = start_cards_generation_worker(&config);

    let db = Database::connect(&config.database_url).await?;
    let users = Arc::new(Users::new(db.clone(), config.clone(), requester)?);
    let subs = Submissions::new(db.clone(), users.clone());
    let itch_data = ItchData::default();

    tokio::spawn(users.clone().clear_token_worker());
    tokio::spawn(users.clone().reset_limits_worker());

    api::serve(db, config, users, subs, itch_data).await;

    Ok(())
}
