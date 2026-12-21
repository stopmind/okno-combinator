use crate::AResult;
use anyhow::anyhow;
use reqwest::{Client, IntoUrl};
use serde::Deserialize;
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};
use url::Url;

#[derive(Deserialize)]
pub struct GameData {
    pub screenshots: Vec<Url>,
}

#[derive(Default)]
struct Inner {
    cache: HashMap<Url, Arc<GameData>>,
}

#[derive(Default)]
pub struct ItchData {
    inner: Mutex<Inner>,
    client: Client,
}

impl ItchData {
    pub async fn get_game_data(&self, url: impl IntoUrl) -> AResult<Arc<GameData>> {
        let url = url.into_url()?;
        {
            let inner = self.inner.lock().unwrap();
            let cache = inner.cache.get(&url);
            if let Some(cache) = cache {
                return Ok(cache.clone());
            };
        }

        let mut data_url = url.clone();
        data_url
            .path_segments_mut()
            .map_err(|_| anyhow!("Invalid URL"))?
            .push("data.json");

        let data: GameData = self
            .client
            .get(data_url)
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;

        let data = Arc::new(data);
        self.inner.lock().unwrap().cache.insert(url, data.clone());

        Ok(data)
    }
}

pub fn is_itch_url(url: &Url) -> bool {
    url.domain()
        .is_some_and(|domain| domain.ends_with(".itch.io"))
}
