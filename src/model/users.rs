use crate::{AResult, db::Database};
use anyhow::{anyhow, bail};
use base64::{Engine, prelude::BASE64_URL_SAFE_NO_PAD};
use rand::{RngExt, SeedableRng, rngs::SysRng};
use rand_chacha::ChaCha20Rng;
use serde::Serialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use tokio::{sync::broadcast::Sender, time::sleep};

pub type UserId = i64;

#[derive(Clone)]
pub struct Notification {
    pub id: i32,
    pub user_id: UserId,
    pub title: String,
    pub body: String,
}

#[derive(Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Serialize)]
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
    tokens: Arc<Mutex<Tokens>>,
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

impl Users {
    pub fn new(db: Database) -> Self {
        Self {
            db,
            notification: Sender::new(20),
            tokens: Mutex::new(Tokens {
                rng: ChaCha20Rng::try_from_rng(&mut SysRng).unwrap(),
                tokens_users: Default::default(),
                users_tokens: Default::default(),
            })
            .into(),
        }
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

    pub fn clear_token_worker(&self) -> impl Future<Output = !> + Send + Sync + 'static {
        let tokens = Arc::clone(&self.tokens);
        async move {
            loop {
                sleep(TOKEN_LIVE_DURATION).await;
                tokens.lock().unwrap().clear_tokens();
            }
        }
    }

    /// true if token successfully removed
    pub fn remove(&self, user_id: UserId) -> bool {
        let mut this = self.tokens.lock().unwrap();
        let token = this.users_tokens.remove(&user_id);
        if let Some(token) = token {
            this.tokens_users.remove(&token);
        }

        token.is_some()
    }
}
