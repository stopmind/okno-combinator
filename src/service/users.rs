use crate::{
    AResult,
    config::Config,
    db::{
        Database, DbResultExt,
        users::{EditField, EditRequest, UserLinks},
    },
    service::user_card::{CardGenerationRequester, CardImage},
};
use anyhow::{anyhow, bail};
use base64::{Engine, prelude::BASE64_URL_SAFE_NO_PAD};
use chrono::{Days, FixedOffset, NaiveTime, Utc};
use log::error;
use rand::{RngExt, SeedableRng, rngs::SysRng};
use rand_chacha::ChaCha20Rng;
use serde::{Deserialize, Serialize};
use skia_safe::{Data, EncodedImageFormat, IRect, Image, image::RequiredProperties};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::PathBuf,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use thiserror::Error;
use tokio::{
    fs,
    sync::broadcast::{Receiver, Sender},
    time::sleep,
};

pub const MAX_AVATAR_SIZE: i32 = 800;
const MAX_RESPECT_USAGE: i32 = 3;

pub type UserId = i64;

#[derive(Debug, Error)]
#[error("user id not found")]
pub struct UserIdNotFound;

#[derive(Clone, Serialize)]
pub struct Notification {
    pub id: i32,
    pub user_id: UserId,
    pub title: String,
    pub body: String,
}

#[derive(Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    Admin = 1,
    SuperAdmin = 2,
    OknoUnit = 3,
    SubmitModerator = 4,
}

pub struct User {
    pub username: Option<String>,
    pub first_name: String,
    pub roles: BTreeSet<Role>,
    pub is_banned: bool,
    pub reputation: i32,
    pub bio: Option<String>,
    pub itch: Option<String>,
    pub youtube: Option<String>,
    pub tg_channel: Option<String>,
    pub soundcloud: Option<String>,
    pub bandcamp: Option<String>,
    pub github: Option<String>,
    pub boosty: Option<String>,
    pub site: Option<String>,
    pub respect: i32,
}

pub struct EditUser {
    pub bio: Option<String>,
    pub itch: Option<String>,
    pub youtube: Option<String>,
    pub tg_channel: Option<String>,
    pub soundcloud: Option<String>,
    pub bandcamp: Option<String>,
    pub github: Option<String>,
    pub boosty: Option<String>,
    pub site: Option<String>,
}

#[derive(Serialize)]
pub struct TopRecord {
    pub id: UserId,
    pub rep: i32,
    pub username: Option<String>,
    pub first_name: String,
}

#[derive(Clone)]
pub struct AvatarImage {
    /// jpeg image
    pub inner: Vec<u8>,
}

const TOKEN_LIVE_DURATION: Duration = Duration::from_hours(24);

type TokenBase = [u8; 9];

struct Tokens {
    rng: ChaCha20Rng,
    tokens_users: BTreeMap<TokenBase, (UserId, Instant)>,
    users_tokens: BTreeMap<UserId, TokenBase>,
}

pub struct Users {
    db: Database,
    notification: Sender<Notification>,
    tokens: Mutex<Tokens>,
    config: Arc<Config>,
    card: CardGenerationRequester,
    default_avatar: AvatarImage,
}

impl Tokens {
    fn clear_tokens(&mut self) {
        let now = Instant::now();
        self.tokens_users.retain(|_, (user, expiration_time)| {
            let is_ok = *expiration_time < now;

            if !is_ok {
                self.users_tokens.remove(user);
            }

            is_ok
        })
    }
}

#[derive(Debug, Error)]
#[error("invalid avatar image")]
pub struct InvalidAvatarImage;

impl Users {
    pub fn new(db: Database, config: Arc<Config>, card: CardGenerationRequester) -> AResult<Self> {
        std::fs::create_dir_all(config.storage_path.join("avatars"))?;
        let default_avatar = AvatarImage {
            inner: std::fs::read(config.assets_path.join("default_avatar.jpg"))?,
        };

        Ok(Self {
            db,
            config,
            notification: Sender::new(20),
            tokens: Mutex::new(Tokens {
                rng: ChaCha20Rng::try_from_rng(&mut SysRng)?,
                tokens_users: Default::default(),
                users_tokens: Default::default(),
            }),
            card,
            default_avatar,
        })
    }

    pub fn get_notifications_receiver(&self) -> Receiver<Notification> {
        self.notification.subscribe()
    }

    pub async fn send_notification(&self, user_id: UserId, title: &str, body: &str) -> AResult<()> {
        let id = self.db.create_notification(user_id, title, body).await?;
        let msg = Notification {
            id,
            user_id,
            title: title.to_owned(),
            body: body.to_owned(),
        };

        let _ = self.notification.send(msg);
        Ok(())
    }

    pub fn create_token(&self, id: UserId) -> AResult<String> {
        let mut inner = self.tokens.lock().unwrap();

        let token_val = if let Some(token_val) = inner.users_tokens.get(&id) {
            let token_val = *token_val;
            if let Some((_, expiration_time)) = inner.tokens_users.get_mut(&token_val) {
                *expiration_time = Instant::now() + TOKEN_LIVE_DURATION;
            }
            token_val
        } else {
            let mut token_val: TokenBase = [0; _];
            let mut remain_attempts = 20;

            loop {
                inner.rng.fill(&mut token_val);
                if !inner.tokens_users.contains_key(&token_val) {
                    break;
                }
                remain_attempts -= 1;
                if remain_attempts == 0 {
                    bail!("all attempts failed")
                }
            }

            inner
                .tokens_users
                .insert(token_val, (id, Instant::now() + TOKEN_LIVE_DURATION));
            inner.users_tokens.insert(id, token_val);
            token_val
        };

        Ok(BASE64_URL_SAFE_NO_PAD.encode(token_val))
    }

    pub fn auth_user(&self, token: &str) -> AResult<UserId> {
        let token_val = BASE64_URL_SAFE_NO_PAD.decode(token)?;
        let chunk = token_val
            .first_chunk()
            .ok_or_else(|| anyhow!("invalid token"))?;

        let this = self.tokens.lock().unwrap();
        let (id, instant) = this
            .tokens_users
            .get(chunk)
            .ok_or_else(|| anyhow!("unknown token"))?;

        if instant > &Instant::now() {
            Ok(*id)
        } else {
            bail!("token expired")
        }
    }

    pub async fn clear_token_worker(self: Arc<Self>) -> ! {
        loop {
            sleep(TOKEN_LIVE_DURATION).await;
            self.tokens.lock().unwrap().clear_tokens();
        }
    }

    pub async fn reset_limits_worker(self: Arc<Self>) -> ! {
        const MOSCOW_TIME: FixedOffset = FixedOffset::east_opt(3 * 3600).unwrap();
        const TIME: NaiveTime = NaiveTime::from_hms_opt(0, 0, 0).unwrap();

        loop {
            let now = Utc::now().with_timezone(&MOSCOW_TIME);
            let target = (now + Days::new(1)).with_time(TIME).unwrap();

            let duration = Duration::from_millis((target - now).num_milliseconds() as u64);
            sleep(duration).await;
            if let Err(err) = self.db.reset_usages().await {
                error!("failed to reset usage: {err}")
            }
        }
    }

    pub fn revoke_token(&self, user_id: UserId) {
        let mut this = self.tokens.lock().unwrap();
        let token = this.users_tokens.remove(&user_id);
        if let Some(token) = token {
            this.tokens_users.remove(&token);
        }
    }

    pub async fn user_exists(&self, user_id: UserId) -> AResult<bool> {
        self.db.user_exists(user_id).await.map_err(Into::into)
    }

    pub async fn create_user(
        &self,
        id: UserId,
        username: Option<&str>,
        first_name: &str,
    ) -> AResult<()> {
        self.db
            .create_user(id, username, first_name)
            .await
            .map_err(Into::into)
    }

    pub async fn delete_user(&self, user_id: UserId) -> AResult<()> {
        self.db.delete_user(user_id).await.into_model_result()
    }

    pub async fn get_user(&self, user_id: UserId) -> AResult<User> {
        self.db
            .get_user(user_id)
            .await
            .into_model_result()
            .map(|mut user| {
                if self.config.super_admins.contains(&user_id) {
                    user.roles.insert(Role::SuperAdmin);
                }
                user
            })
    }

    pub async fn update_user_names(
        &self,
        user_id: UserId,
        username: Option<&str>,
        first_name: &str,
    ) -> AResult<()> {
        self.db
            .update_user_names(user_id, username, first_name)
            .await
            .into_model_result()
    }

    pub async fn set_user_bio(&self, user_id: UserId, bio: Option<&str>) -> AResult<()> {
        self.db.set_user_bio(user_id, bio).await.map_err(Into::into)
    }

    pub async fn set_user_banned(&self, user_id: UserId, banned: bool) -> AResult<bool> {
        self.db
            .set_user_banned(user_id, banned)
            .await
            .into_model_result()
    }

    pub async fn add_user_rep(&self, user_id: UserId, points: i32) -> AResult<i32> {
        self.db
            .add_user_rep(user_id, points)
            .await
            .into_model_result()
    }

    pub async fn get_users_count(&self) -> AResult<u32> {
        self.db.get_users_count().await.map_err(Into::into)
    }

    pub async fn give_user_role(&self, user_id: UserId, role: Role) -> AResult<bool> {
        self.db
            .give_user_role(user_id, role)
            .await
            .into_model_result()
    }

    pub async fn take_user_role(&self, user_id: UserId, role: Role) -> AResult<bool> {
        self.db
            .take_user_role(user_id, role)
            .await
            .into_model_result()
    }

    pub async fn resolve_username(&self, username: &str) -> AResult<Option<UserId>> {
        self.db.resolve_username(username).await.map_err(Into::into)
    }

    pub async fn resolve_first_name(&self, first_name: &str) -> AResult<Vec<UserId>> {
        self.db
            .resolve_first_name(first_name)
            .await
            .map_err(Into::into)
    }

    pub async fn get_users_with_role(&self, role: Role) -> AResult<Vec<UserId>> {
        self.db.get_users_with_role(role).await.map_err(Into::into)
    }

    pub async fn get_users_top(&self, offset: u32, count: u32) -> AResult<Vec<TopRecord>> {
        self.db
            .get_users_top(offset, count)
            .await
            .map_err(Into::into)
    }

    async fn create_edit_request(
        &self,
        user_id: UserId,
        field: EditField,
        value: Option<&str>,
    ) -> AResult<()> {
        self.db
            .create_edit_request(user_id, field, value)
            .await
            .map_err(Into::into)
    }

    pub async fn get_all_edit_requests(&self) -> AResult<Vec<EditRequest>> {
        self.db.get_edit_requests().await.map_err(Into::into)
    }

    pub async fn reject_edit_request(&self, id: i32) -> AResult<()> {
        self.db.delete_edit_request(id).await.map_err(Into::into)
    }

    pub async fn approve_edit_request(&self, id: i32) -> AResult<()> {
        let request = self.db.get_edit_request(id).await?;
        self.db.delete_edit_request(id).await?;

        match request.field {
            EditField::Bio => {
                self.db
                    .set_user_bio(request.user_id, request.value.as_deref())
                    .await?
            }
            EditField::Site => {
                self.db
                    .set_user_site(request.user_id, request.value.as_deref())
                    .await?
            }
        };

        Ok(())
    }

    pub async fn update_user(&self, user_id: UserId, edit: EditUser) -> AResult<()> {
        self.db
            .set_user_links(
                user_id,
                UserLinks {
                    itch: edit.itch,
                    youtube: edit.youtube,
                    tg_channel: edit.tg_channel,
                    soundcloud: edit.soundcloud,
                    bandcamp: edit.bandcamp,
                    github: edit.github,
                    boosty: edit.boosty,
                },
            )
            .await
            .into_model_result()?;

        if edit.bio.is_none() {
            self.db.set_user_bio(user_id, None).await?;
        } else if edit.bio != self.db.get_user_bio(user_id).await? {
            self.create_edit_request(user_id, EditField::Bio, edit.bio.as_deref())
                .await?;
        }

        if edit.site.is_none() {
            self.db.set_user_site(user_id, None).await?;
        } else if edit.site != self.db.get_user_site(user_id).await? {
            self.create_edit_request(user_id, EditField::Site, edit.site.as_deref())
                .await?;
        }

        Ok(())
    }

    pub async fn get_user_card(&self, id: UserId) -> AResult<CardImage> {
        let user = self.get_user(id).await?;
        let name = user.username.unwrap_or(user.first_name);
        let subs_count = self.db.get_user_submissions_count(id).await?;
        let avatar = self.get_user_avatar(id).await?;

        self.card
            .request_image(id, name, user.reputation, user.respect, subs_count, avatar)
            .await
    }

    fn get_avatar_path(&self, id: UserId) -> PathBuf {
        self.config.storage_path.join(format!("avatars/{id}.jpeg"))
    }

    pub async fn get_user_avatar(&self, id: UserId) -> AResult<AvatarImage> {
        match fs::read(self.get_avatar_path(id)).await {
            Ok(inner) => Ok(AvatarImage { inner }),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
                Ok(self.default_avatar.clone())
            }
            Err(err) => Err(err.into()),
        }
    }

    pub async fn set_user_avatar(&self, id: UserId, avatar: AvatarImage) -> AResult<()> {
        let avatar = check_avatar(avatar).ok_or(InvalidAvatarImage)?;

        fs::write(self.get_avatar_path(id), &avatar.inner)
            .await
            .map_err(Into::into)
    }

    pub async fn delete_user_avatar(&self, id: UserId) -> AResult<()> {
        match fs::remove_file(self.get_avatar_path(id)).await {
            Ok(_) => Ok(()),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(err) => Err(err.into()),
        }
    }

    pub async fn add_respect(&self, id: UserId, points: i32) -> AResult<()> {
        self.db
            .add_user_respect(id, points)
            .await
            .into_model_result()
    }

    pub async fn add_respect_usage(&self, id: UserId) -> AResult<bool> {
        self.db
            .try_add_respect_usage(id, MAX_RESPECT_USAGE)
            .await
            .into_model_result()
    }

    pub async fn add_disrespect_usage(&self, id: UserId) -> AResult<bool> {
        self.db
            .try_add_disrespect_usage(id, MAX_RESPECT_USAGE)
            .await
            .into_model_result()
    }
}

fn check_avatar(avatar: AvatarImage) -> Option<AvatarImage> {
    let data = Data::new_copy(&avatar.inner);
    let image = Image::from_encoded(data)?;

    if image.width() > MAX_AVATAR_SIZE || image.height() > MAX_AVATAR_SIZE {
        let image = image.make_subset(
            None,
            IRect::new(
                0,
                0,
                image.width().min(MAX_AVATAR_SIZE as _),
                image.height().min(MAX_AVATAR_SIZE as _),
            ),
            RequiredProperties::default(),
        )?;

        let data = image.encode(None, EncodedImageFormat::JPEG, None)?;
        Some(AvatarImage {
            inner: data.to_vec(),
        })
    } else {
        Some(avatar)
    }
}
