use chrono::NaiveDate;
use diesel_async::futures_util::stream;
use futures::{StreamExt, TryStreamExt};
use crate::AResult;
use crate::db::Database;
use crate::model::users::UserId;

pub struct Submissions {
    db: Database
}

impl Submissions {
    pub fn new(db: Database) -> Self {
        Self { db }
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
        author_id: Option<UserId>
    ) -> AResult<()> {
        let tags_id: Vec<_> = stream::iter(tags)
            .then(|title| self.db.get_tag_id_by_title(title))
            .try_collect()
            .await?;

        self.db
            .edit_submission(
                id,
                name,
                link,
                author,
                additional_info,
                date,
                author_id
            )
            .await?;
        self.db.remove_all_submission_tags(id).await?;self.db.add_submission_tags(id, tags_id).await?;

        Ok(())
    }
}