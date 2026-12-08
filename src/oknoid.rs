use crate::config::Config;
use serde::Deserialize;
use std::collections::BTreeSet;
use thiserror::Error;

#[derive(Deserialize, PartialOrd, Ord, Eq, PartialEq, Copy, Clone)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    SuperAdmin,
    Admin,
    OknoUnit,
    SubmitModerator,
}

#[derive(Deserialize)]
#[expect(dead_code)]
pub struct UserInfo {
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
}

pub type AuthResult<T> = Result<T, AuthError>;

pub async fn auth_user(
    config: &Config,
    client: &reqwest::Client,
    token: &str,
) -> AuthResult<UserInfo> {
    let url = config.oknoid_base.join("v1/auth/")?.join(token)?;
    let response = client.get(url.as_str()).send().await?;
    if response.status() == reqwest::StatusCode::UNAUTHORIZED {
        Err(AuthError::Unauthorized)
    } else {
        response.json().await.map_err(Into::into)
    }
}
