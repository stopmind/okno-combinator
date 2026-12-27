use super::schema::*;
use crate::{
    db::{Database, DbError, DbResult, DbResultExt},
    service::users::{Notification, Role, TopRecord, User, UserId},
};
use diesel::{
    AsChangeset, BoolExpressionMethods, ExpressionMethods, HasQuery, Insertable, OptionalExtension,
    QueryDsl, define_sql_function, delete,
    dsl::{count, exists},
    insert_into,
    pg::returning::old,
    select,
    sql_types::Integer,
    update,
};
use diesel_async::{RunQueryDsl, futures_util::TryStreamExt};
use diesel_enums::pg_enum;
use futures::StreamExt;
use serde::Serialize;
use std::ops::Add;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
#[pg_enum]
#[db(sql_type=sql_types::EditField)]
pub enum EditField {
    Bio,
    Site,
}

#[derive(HasQuery)]
#[diesel(table_name = edit_requests)]
pub struct EditRequest {
    pub id: i32,
    pub user_id: UserId,
    pub field: EditField,
    pub value: Option<String>,
}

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

#[derive(AsChangeset)]
#[diesel(table_name = users)]
pub struct UserLinks {
    pub itch: Option<String>,
    pub youtube: Option<String>,
    pub tg_channel: Option<String>,
    pub soundcloud: Option<String>,
    pub bandcamp: Option<String>,
    pub github: Option<String>,
    pub boosty: Option<String>,
}

#[derive(Insertable)]
#[diesel(table_name = users)]
struct NewUser<'s> {
    id: UserId,
    username: Option<&'s str>,
    firstname: &'s str,
}

#[derive(Insertable)]
#[diesel(table_name = users_roles)]
struct UserRole {
    user_id: UserId,
    role: i32,
}

#[derive(HasQuery)]
#[diesel(table_name = notifications)]
struct NotificationData {
    id: i32,
    user_id: UserId,
    title: String,
    body: String,
}

define_sql_function! {
    fn least(a: Integer, b: Integer) -> Integer;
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
            .await
            .map_err(Into::into)
            .user_not_found()?;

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
            itch: user.itch,
            youtube: user.youtube,
            tg_channel: user.tg_channel,
            soundcloud: user.soundcloud,
            bandcamp: user.bandcamp,
            github: user.github,
            boosty: user.boosty,
            site: user.site,
            respect: user.respect,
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
        let mut conn = self.pool.get().await?;
        select(exists(users::table.filter(users::id.eq(id))))
            .first(&mut conn)
            .await
            .map_err(Into::into)
    }

    pub async fn create_user(
        &self,
        id: UserId,
        username: Option<&str>,
        first_name: &str,
    ) -> DbResult<()> {
        let mut conn = self.pool.get().await?;
        let record = NewUser {
            id,
            username,
            firstname: first_name,
        };
        record.insert_into(users::table).execute(&mut conn).await?;
        Ok(())
    }

    pub async fn delete_user(&self, id: UserId) -> DbResult<()> {
        let mut conn = self.pool.get().await?;
        let count = delete(users::table)
            .filter(users::id.eq(id))
            .execute(&mut conn)
            .await?;

        if count == 0 {
            return Err(DbError::UserNotFound);
        }
        Ok(())
    }

    pub async fn update_user_names(
        &self,
        user_id: UserId,
        username: Option<&str>,
        first_name: &str,
    ) -> DbResult<()> {
        let mut conn = self.pool.get().await?;
        let count = update(users::table)
            .filter(users::id.eq(user_id))
            .set((
                users::username.eq(username),
                users::firstname.eq(first_name),
            ))
            .execute(&mut conn)
            .await?;

        if count == 0 {
            return Err(DbError::UserNotFound);
        }
        Ok(())
    }

    pub async fn set_user_bio(&self, user_id: UserId, bio: Option<&str>) -> DbResult<()> {
        let mut conn = self.pool.get().await?;
        let count = update(users::table)
            .filter(users::id.eq(user_id))
            .set(users::bio.eq(bio))
            .execute(&mut conn)
            .await?;

        if count == 0 {
            return Err(DbError::UserNotFound);
        }
        Ok(())
    }

    pub async fn set_user_site(&self, user_id: UserId, site: Option<&str>) -> DbResult<()> {
        let mut conn = self.pool.get().await?;
        let count = update(users::table)
            .filter(users::id.eq(user_id))
            .set(users::site.eq(site))
            .execute(&mut conn)
            .await?;

        if count == 0 {
            return Err(DbError::UserNotFound);
        }
        Ok(())
    }

    pub async fn get_user_bio(&self, user_id: UserId) -> DbResult<Option<String>> {
        let mut conn = self.pool.get().await?;
        users::table
            .select(users::bio)
            .filter(users::id.eq(user_id))
            .first(&mut conn)
            .await
            .map_err(Into::into)
            .user_not_found()
    }

    pub async fn get_user_site(&self, user_id: UserId) -> DbResult<Option<String>> {
        let mut conn = self.pool.get().await?;
        users::table
            .select(users::site)
            .filter(users::id.eq(user_id))
            .first(&mut conn)
            .await
            .map_err(Into::into)
            .user_not_found()
    }

    pub async fn set_user_banned(&self, user_id: UserId, banned: bool) -> DbResult<bool> {
        let mut conn = self.pool.get().await?;
        let old_val: bool = update(users::table)
            .filter(users::id.eq(user_id))
            .set(users::banned.eq(banned))
            .returning(old(users::banned))
            .get_result(&mut conn)
            .await
            .map_err(Into::into)
            .user_not_found()?;
        Ok(old_val != banned)
    }

    pub async fn add_user_rep(&self, user_id: UserId, points: i32) -> DbResult<i32> {
        let mut conn = self.pool.get().await?;
        update(users::table)
            .filter(users::id.eq(user_id))
            .set(users::reputation.eq(users::reputation + points))
            .returning(users::reputation)
            .get_result(&mut conn)
            .await
            .map_err(Into::into)
            .user_not_found()
    }

    pub async fn get_users_count(&self) -> DbResult<u32> {
        let mut conn = self.pool.get().await?;
        users::table
            .select(count(users::id))
            .first(&mut conn)
            .await
            .map_err(Into::into)
            .map(|v: i64| v as _)
    }

    pub async fn give_user_role(&self, user_id: UserId, role: Role) -> DbResult<bool> {
        let mut conn = self.pool.get().await?;
        let entry = UserRole {
            user_id,
            role: role as i32,
        };

        entry
            .insert_into(users_roles::table)
            .on_conflict_do_nothing()
            .execute(&mut conn)
            .await
            .map_err(Into::into)
            .map(|c| c != 0)
    }

    pub async fn take_user_role(&self, user_id: UserId, role: Role) -> DbResult<bool> {
        let mut conn = self.pool.get().await?;
        delete(users_roles::table)
            .filter(
                users_roles::user_id
                    .eq(user_id)
                    .and(users_roles::role.eq(role as i32)),
            )
            .execute(&mut conn)
            .await
            .map_err(Into::into)
            .map(|c| c != 0)
    }

    pub async fn resolve_username(&self, username: &str) -> DbResult<Option<UserId>> {
        let mut conn = self.pool.get().await?;
        users::table
            .select(users::id)
            .filter(users::username.eq(username))
            .first(&mut conn)
            .await
            .optional()
            .map_err(Into::into)
    }

    pub async fn resolve_first_name(&self, first_name: &str) -> DbResult<Vec<UserId>> {
        let mut conn = self.pool.get().await?;
        users::table
            .select(users::id)
            .filter(users::firstname.eq(first_name))
            .load(&mut conn)
            .await
            .map_err(Into::into)
    }

    pub async fn get_users_with_role(&self, role: Role) -> DbResult<Vec<UserId>> {
        let mut conn = self.pool.get().await?;
        users_roles::table
            .select(users_roles::user_id)
            .filter(users_roles::role.eq(role as i32))
            .load(&mut conn)
            .await
            .map_err(Into::into)
    }

    pub async fn get_users_top(&self, offset: u32, count: u32) -> DbResult<Vec<TopRecord>> {
        let mut conn = self.pool.get().await?;
        users::table
            .select((
                users::id,
                users::reputation,
                users::username,
                users::firstname,
            ))
            .offset(offset as i64)
            .limit(count as i64)
            .order(users::reputation.desc())
            .load_stream(&mut conn)
            .await?
            .map_ok(|(id, rep, username, first_name)| TopRecord {
                id,
                rep,
                username,
                first_name,
            })
            .try_collect()
            .await
            .map_err(Into::into)
    }

    pub async fn set_user_links(&self, user_id: UserId, edit: UserLinks) -> DbResult<()> {
        let mut conn = self.pool.get().await?;
        let count = update(users::table)
            .filter(users::id.eq(user_id))
            .set(edit)
            .execute(&mut conn)
            .await?;

        if count == 0 {
            return Err(DbError::UserNotFound);
        }

        Ok(())
    }

    pub async fn create_edit_request(
        &self,
        user_id: UserId,
        field: EditField,
        value: Option<&str>,
    ) -> DbResult<()> {
        let mut conn = self.pool.get().await?;
        insert_into(edit_requests::table)
            .values((
                edit_requests::user_id.eq(user_id),
                edit_requests::field.eq(field),
                edit_requests::value.eq(value),
            ))
            .execute(&mut conn)
            .await?;
        Ok(())
    }

    pub async fn get_edit_requests(&self) -> DbResult<Vec<EditRequest>> {
        let mut conn = self.pool.get().await?;
        EditRequest::query()
            .load(&mut conn)
            .await
            .map_err(Into::into)
    }

    pub async fn get_edit_request(&self, id: i32) -> DbResult<EditRequest> {
        let mut conn = self.pool.get().await?;
        EditRequest::query()
            .filter(edit_requests::id.eq(id))
            .first(&mut conn)
            .await
            .map_err(Into::into)
    }

    pub async fn delete_edit_request(&self, id: i32) -> DbResult<()> {
        let mut conn = self.pool.get().await?;
        delete(edit_requests::table)
            .filter(edit_requests::id.eq(id))
            .execute(&mut conn)
            .await?;
        Ok(())
    }

    /// returns true if max already was reached
    pub async fn try_add_respect_usage(&self, id: UserId, max: i32) -> DbResult<bool> {
        let mut conn = self.pool.get().await?;
        update(users::table)
            .set(users::respect_usage.eq(least(max, users::respect_usage + 1)))
            .filter(users::id.eq(id))
            .returning(old(users::respect_usage))
            .get_result(&mut conn)
            .await
            .map_err(Into::into)
            .user_not_found()
            .map(|usage: i32| usage == max)
    }

    /// returns true if max already was reached
    pub async fn try_add_disrespect_usage(&self, id: UserId, max: i32) -> DbResult<bool> {
        let mut conn = self.pool.get().await?;
        update(users::table)
            .set(users::disrespect_usage.eq(least(max, users::disrespect_usage + 1)))
            .filter(users::id.eq(id))
            .returning(old(users::disrespect_usage))
            .get_result(&mut conn)
            .await
            .map_err(Into::into)
            .user_not_found()
            .map(|usage: i32| usage == max)
    }

    pub async fn reset_usages(&self) -> DbResult<()> {
        let mut conn = self.pool.get().await?;
        update(users::table)
            .set((users::disrespect_usage.eq(0), users::respect_usage.eq(0)))
            .execute(&mut conn)
            .await
            .map_err(Into::into)
            .user_not_found()?;
        Ok(())
    }

    pub async fn add_user_respect(&self, id: UserId, points: i32) -> DbResult<()> {
        let mut conn = self.pool.get().await?;
        update(users::table)
            .set(users::respect.eq(users::respect.add(points)))
            .filter(users::id.eq(id))
            .execute(&mut conn)
            .await
            .map_err(Into::into)
            .user_not_found()?;
        Ok(())
    }
}
