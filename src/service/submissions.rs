use crate::{
    AResult, db,
    db::{Database, Submission, SubmissionStatus},
    service::users::{UserId, Users},
};
use chrono::NaiveDate;
use diesel_async::futures_util::stream;
use diesel_enums::pg_enum;
use futures::{StreamExt, TryStreamExt};
use serde::Serialize;
use std::sync::Arc;
use tokio::sync::broadcast::{Receiver, Sender};

pub struct Submissions {
    db: Database,
    users: Arc<Users>,
    new_submissions: Sender<Submission>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
#[pg_enum]
#[db(sql_type=db::schema::sql_types::SubmissionRate)]
pub enum Rate {
    Up,
    Down,
}

impl Submissions {
    pub fn new(db: Database, users: Arc<Users>) -> Self {
        Self {
            db,
            users,
            new_submissions: Sender::new(10),
        }
    }

    pub fn get_new_submissions_receiver(&self) -> Receiver<Submission> {
        self.new_submissions.subscribe()
    }

    pub async fn get_submission(&self, id: i32) -> AResult<Submission> {
        self.db.get_submission(id).await.map_err(Into::into)
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn edit_submission(
        &self,
        id: i32,
        name: &str,
        link: &str,
        author: &str,
        additional_info: Option<&str>,
        date: NaiveDate,
        tags: impl IntoIterator<Item = &str>,
        author_id: Option<UserId>,
    ) -> AResult<()> {
        let tags_id: Vec<_> = stream::iter(tags)
            .then(|title| self.db.get_tag_id_by_title(title))
            .try_collect()
            .await?;

        self.db
            .edit_submission(id, name, link, author, additional_info, date, author_id)
            .await?;
        self.db.remove_all_submission_tags(id).await?;
        self.db.add_submission_tags(id, tags_id).await?;

        Ok(())
    }

    pub async fn approve_submission(&self, id: i32) -> AResult<()> {
        self.db
            .set_submission_status(id, SubmissionStatus::Verified)
            .await?;

        let sub = self.db.get_submission(id).await?;
        if let Some(owner) = sub.user_id {
            let title = format!("Сабмит {} был одобрен!", sub.name);
            let body = "Поздравляем, ваш сабмит был одобрен!";
            self.users.send_notification(owner, &title, body).await?;
        }

        let _ = self.new_submissions.send(sub);
        Ok(())
    }

    pub async fn reject_submission(&self, id: i32, reason: &str) -> AResult<()> {
        self.db
            .set_submission_status(id, SubmissionStatus::Rejected)
            .await?;
        let sub = self.db.get_submission(id).await?;

        if let Some(owner) = sub.user_id {
            let title = format!("Сабмит {} отклонен.", sub.name);
            self.users.send_notification(owner, &title, reason).await?;
        }

        Ok(())
    }

    pub async fn delete_submission(&self, id: i32) -> AResult<()> {
        self.db.delete_submission(id).await.map_err(Into::into)
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn create_submission(
        &self,
        status: SubmissionStatus,
        name: &str,
        link: &str,
        author: &str,
        additional_info: Option<&str>,
        user_id: Option<UserId>,
        tags: impl IntoIterator<Item = &str>,
    ) -> AResult<(i32, NaiveDate)> {
        let res = self
            .db
            .create_submission(status, name, link, author, additional_info, user_id)
            .await?;

        let tags_id: Vec<_> = stream::iter(tags)
            .then(|title| self.db.get_tag_id_by_title(title))
            .try_collect()
            .await?;

        self.db.add_submission_tags(res.0, tags_id).await?;

        Ok(res)
    }

    pub async fn random_submission(&self) -> AResult<Submission> {
        self.db.random_submission().await.map_err(Into::into)
    }

    pub async fn rate_submission(
        &self,
        user_id: UserId,
        sub_id: i32,
        rate: Option<Rate>,
    ) -> AResult<()> {
        let mut val = 0;
        let old = if let Some(rate) = rate {
            match rate {
                Rate::Down => val -= 1,
                Rate::Up => val += 1,
            }

            self.db
                .set_user_submission_rate(user_id, sub_id, rate)
                .await?
        } else {
            self.db.delete_user_submission_rate(user_id, sub_id).await?
        };

        match old {
            None => {}
            Some(Rate::Down) => val += 1,
            Some(Rate::Up) => val -= 1,
        }

        if val != 0 {
            self.db.add_submission_rating(sub_id, val).await?;
        }

        Ok(())
    }

    pub async fn get_user_submission_rate(
        &self,
        sub_id: i32,
        user_id: UserId,
    ) -> AResult<Option<Rate>> {
        self.db
            .get_user_submission_rate(sub_id, user_id)
            .await
            .map_err(Into::into)
    }
}
