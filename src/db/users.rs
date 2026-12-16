use super::schema::*;
use crate::{
    AResult,
    db::{Database, DbError, DbResult},
    model::users::{Notification, Role, TopRecord, User, UserId},
};
use diesel::{BoolExpressionMethods, ExpressionMethods, HasQuery, Insertable, QueryDsl, update};
use diesel_async::{RunQueryDsl, futures_util::TryStreamExt};
use futures::StreamExt;

#[derive(Insertable)]
#[diesel(table_name = notifications)]
struct NewNotification<'s> {
    user_id: UserId,
    title: &'s str,
    body: &'s str,
}

#[derive(HasQuery)]
#[diesel(table_name = users)]
struct UserData {
    pub username: Option<String>,
    pub firstname: String,
    pub banned: bool,
    pub reputation: i32,
    pub bio: Option<String>,
}

#[derive(HasQuery)]
#[diesel(table_name = notifications)]
struct NotificationData {
    id: i32,
    user_id: UserId,
    title: String,
    body: String,
}

impl From<NotificationData> for Notification {
    fn from(value: NotificationData) -> Self {
        Notification {
            id: value.id,
            user_id: value.user_id,
            title: value.title,
            body: value.body,
        }
    }
}

const fn role_from_db(val: i32) -> DbResult<Role> {
    macro_rules! chk {
            ($($i:ident),*) => {
                match val {
                    $(x if x == $i as i32 => Ok($i),)*
                    x => Err(DbError::InvalidRole(x))
                }
            };
        }

    use Role::*;
    chk!(Admin, OknoUnit, SubmitModerator)
}

impl Database {
    pub async fn create_notification(
        &self,
        user_id: UserId,
        title: &str,
        body: &str,
    ) -> DbResult<i32> {
        let mut conn = self.pool.get().await?;
        let record = NewNotification {
            user_id,
            title,
            body,
        };

        record
            .insert_into(notifications::table)
            .returning(notifications::id)
            .get_result(&mut conn)
            .await
            .map_err(Into::into)
    }

    pub async fn get_user(&self, id: UserId) -> DbResult<User> {
        let mut conn = self.pool.get().await?;
        let user = UserData::query()
            .filter(users::id.eq(id))
            .first(&mut conn)
            .await?;

        let roles = users_roles::table
            .select(users_roles::role)
            .filter(users_roles::user_id.eq(id))
            .load_stream(&mut conn)
            .await?
            .map(|i| {
                let i = i?;
                role_from_db(i)
            })
            .try_collect()
            .await?;

        Ok(User {
            username: user.username,
            first_name: user.firstname,
            roles,
            is_banned: user.banned,
            reputation: user.reputation,
            bio: user.bio,
        })
    }

    pub async fn get_all_notifications(&self, user: UserId) -> DbResult<Vec<Notification>> {
        let mut conn = self.pool.get().await?;
        NotificationData::query()
            .filter(notifications::user_id.eq(user))
            .load_stream(&mut conn)
            .await?
            .map_ok(Into::into)
            .try_collect()
            .await
            .map_err(Into::into)
    }

    pub async fn get_no_seen_notifications(&self, user: UserId) -> DbResult<Vec<Notification>> {
        let mut conn = self.pool.get().await?;
        NotificationData::query()
            .filter(
                notifications::user_id
                    .eq(user)
                    .and(notifications::seen.eq(false)),
            )
            .load_stream(&mut conn)
            .await?
            .map_ok(Into::into)
            .try_collect()
            .await
            .map_err(Into::into)
    }

    pub async fn mark_all_notifications_seen(&self, user: UserId) -> DbResult<()> {
        let mut conn = self.pool.get().await?;
        update(notifications::table)
            .filter(notifications::user_id.eq(user))
            .set(notifications::seen.eq(true))
            .execute(&mut conn)
            .await?;
        Ok(())
    }

    pub async fn user_exists(&self, id: UserId) -> DbResult<bool> {
        todo!()
    }

    pub async fn create_user(
        &self,
        id: UserId,
        username: Option<&str>,
        first_name: &str,
    ) -> DbResult<()> {
        todo!()
    }

    pub async fn delete_user(&self, id: UserId) -> DbResult<()> {
        todo!()
    }

    pub async fn update_user_names(
        &self,
        user_id: UserId,
        usernames: Option<&str>,
        first_name: &str,
    ) -> DbResult<()> {
        todo!()
    }

    pub async fn set_user_bio(&self, user_id: UserId, bio: Option<&str>) -> DbResult<()> {
        todo!()
    }

    pub async fn set_user_banned(&self, user_id: UserId, banned: bool) -> DbResult<bool> {
        todo!()
    }

    pub async fn add_user_rep(&self, user_id: UserId, points: i32) -> DbResult<i32> {
        todo!()
    }

    pub async fn get_user_count(&self) -> DbResult<u32> {
        todo!()
    }

    pub async fn give_user_role(&self, user_id: UserId, role: Role) -> DbResult<bool> {
        todo!()
    }

    pub async fn take_user_role(&self, user_id: UserId, role: Role) -> DbResult<bool> {
        todo!()
    }

    pub async fn resolve_username(&self, username: &str) -> DbResult<Option<UserId>> {
        todo!()
    }

    pub async fn resolve_first_name(&self, first_name: &str) -> DbResult<Vec<UserId>> {
        todo!()
    }

    pub async fn get_users_with_role(&self, role: Role) -> DbResult<Vec<UserId>> {
        todo!()
    }

    pub async fn get_users_top(&self, offset: u32, count: u32) -> DbResult<Vec<TopRecord>> {
        todo!()
    }
}
