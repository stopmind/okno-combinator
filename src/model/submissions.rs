use crate::{
    AResult,
    db::{Database, Submission, SubmissionStatus},
    model::users::UserId,
};
use chrono::NaiveDate;
use diesel_async::futures_util::stream;
use futures::{StreamExt, TryStreamExt};
use tokio::sync::broadcast::{Receiver, Sender};

pub struct Submissions {
    db: Database,
    new_submissions: Sender<Submission>,
}

impl Submissions {
    pub fn new(db: Database) -> Self {
        Self {
            db,
            new_submissions: Sender::new(10),
        }
    }

    pub fn get_new_submissions_receiver(&self) -> Receiver<Submission> {
        self.new_submissions.subscribe()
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

        let _ = self.new_submissions.send(Submission {
            id: res.0,
            user_id,
            status,
            name: name.to_string(),
            link: link.to_string(),
            date: res.1,
            author: author.to_string(),
            additional_info: additional_info.map(|s| s.to_string()),
        });

        Ok(res)
    }

    pub async fn random_submission(&self) -> AResult<Submission> {
        self.db.random_submission().await.map_err(Into::into)
    }
}
