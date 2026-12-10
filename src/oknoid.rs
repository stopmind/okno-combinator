use crate::config::Config;
use reqwest::{
    Client, header,
    header::{HeaderMap, HeaderValue},
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use thiserror::Error;
use url::Url;

#[derive(Deserialize, PartialOrd, Ord, Eq, PartialEq, Copy, Clone)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    SuperAdmin,
    Admin,
    OknoUnit,
    SubmitModerator,
}

pub type UserId = i64;

#[derive(Deserialize)]
#[expect(dead_code)]
pub struct UserInfo {
    pub id: UserId,
    pub username: Option<String>,
    pub first_name: String,
    pub roles: BTreeSet<Role>,
    pub is_banned: bool,
    pub reputation: i32,
    pub bio: Option<String>,
}

#[derive(Error, Debug)]
pub enum AuthError {
    #[error("unauthorized")]
    Unauthorized,
    #[error(transparent)]
    Url(#[from] url::ParseError),
    #[error(transparent)]
    Client(#[from] reqwest::Error),
    #[error(transparent)]
    InvalidHeader(#[from] header::InvalidHeaderValue),
}

pub type AuthResult<T> = Result<T, AuthError>;
pub struct Oknoid {
    client: Client,
    base: Url,
}

impl Oknoid {
    pub fn new(config: &Config) -> AuthResult<Oknoid> {
        let mut headers = HeaderMap::new();
        let header = HeaderValue::from_str(&format!("Bearer {}", &config.internal_api_token))?;
        headers.append(header::AUTHORIZATION, header);

        Ok(Oknoid {
            client: Client::builder().default_headers(headers).build()?,
            base: config.oknoid_base.clone(),
        })
    }

    pub async fn auth_user(&self, token: &str) -> AuthResult<UserInfo> {
        let url = self.base.join("v1/auth/")?.join(token)?;
        let response = self.client.get(url.as_str()).send().await?;
        if response.status() == reqwest::StatusCode::UNAUTHORIZED {
            Err(AuthError::Unauthorized)
        } else {
            response.json().await.map_err(Into::into)
        }
    }

    pub async fn send_notification(
        &self,
        user_id: UserId,
        title: &str,
        body: &str,
    ) -> AuthResult<()> {
        #[derive(Serialize)]
        struct Request<'s> {
            title: &'s str,
            body: &'s str,
        }

        let url = self
            .base
            .join(&format!("v1/user/{user_id}/notifications"))?;

        self.client
            .post(url.as_str())
            .json(&Request { title, body })
            .send()
            .await?
            .error_for_status()?;

        Ok(())
    }
}
