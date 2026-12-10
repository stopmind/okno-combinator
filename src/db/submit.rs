use super::{Database, DbResult, convert_result};
use crate::{oknoid::UserId, query_as_all, query_as_one, query_scalar_all, query_scalar_one};
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use sqlx::Type;
use std::str::FromStr;
use thiserror::Error;

#[derive(Copy, Clone, Eq, PartialEq, Debug, Type, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[sqlx(rename_all = "camelCase", type_name = "submission_status")]
pub enum SubmissionStatus {
    Unverified,
    Verified,
    Rejected,
}

#[derive(Error, Debug)]
#[error("invalid submission status: {0}")]
pub struct UnknownStatus(String);

impl FromStr for SubmissionStatus {
    type Err = UnknownStatus;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "unverified" => Ok(SubmissionStatus::Unverified),
            "verified" => Ok(SubmissionStatus::Verified),
            "rejected" => Ok(SubmissionStatus::Rejected),
            _ => Err(UnknownStatus(s.to_owned())),
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Submission {
    pub id: i32,
    pub user_id: Option<UserId>,
    pub status: SubmissionStatus,
    pub name: String,
    pub link: String,
    pub date: NaiveDate,
    pub author: String,
    pub additional_info: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SubmissionWithTags {
    #[serde(flatten)]
    pub base: Submission,
    pub tags: Vec<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Review {
    pub id: i32,
    pub submission_id: i32,
    pub author: String,
    pub link: String,
    pub rating: i32,
}

#[derive(Debug, Serialize)]
pub struct Tag {
    pub tag: String,
    pub category: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TagCategory {
    #[serde(rename = "category")]
    pub title: String,
    pub panel_only: bool,
    pub order: i32,
}

pub enum Order {
    Asc,
    Desc,
}

impl Database {
    pub async fn create_submission(
        &self,
        status: SubmissionStatus,
        name: &str,
        link: &str,
        author: &str,
        additional_info: Option<&str>,
        user_id: Option<UserId>,
    ) -> DbResult<(i32, NaiveDate)> {
        struct Return {
            id: i32,
            date: NaiveDate,
        }
        query_as_one!(
            self, Return,
            "INSERT INTO submissions (status, name, link, author, additional_info, user_id) VALUES ($1, $2, $3, $4, $5, $6) RETURNING id, date",
            status, name, link, author, additional_info, user_id
        ).map(|r| (r.id, r.date))
    }

    pub async fn delete_submission(&self, sub_id: i32) -> DbResult<()> {
        convert_result(
            sqlx::query!("DELETE FROM submissions WHERE id = $1", sub_id)
                .execute(&self.pool)
                .await
                .map(|_| ()),
        )
    }

    pub async fn set_submission_status(
        &self,
        sub_id: i32,
        status: SubmissionStatus,
    ) -> DbResult<()> {
        convert_result(
            sqlx::query!(
                "UPDATE submissions SET status = $1 WHERE id = $2",
                status,
                sub_id
            )
            .execute(&self.pool)
            .await
            .map(|_| ()),
        )
    }

    pub async fn add_submission_tags(&self, sub_id: i32, tags: &[i32]) -> DbResult<()> {
        convert_result(
            sqlx::query!("INSERT INTO submission_tag (submission_id, tag_id) SELECT $1, x FROM UNNEST($2::INT[]) x", sub_id, tags)
                .execute(&self.pool)
                .await
                .map(|_| ())
        )
    }

    pub async fn edit_submission(
        &self,
        sub_id: i32,
        name: &str,
        link: &str,
        author: &str,
        additional_info: Option<&str>,
        date: NaiveDate,
    ) -> DbResult<()> {
        convert_result(
            sqlx::query!("UPDATE submissions SET name = $2, link = $3, author = $4, additional_info = $5, date = $6 WHERE id = $1",
                sub_id, name, link, author, additional_info, date
            )
                .execute(&self.pool)
                .await
                .map(|_| ())
        )
    }

    pub async fn remove_all_submission_tags(&self, sub_id: i32) -> DbResult<()> {
        convert_result(
            sqlx::query!(
                "DELETE FROM submission_tag WHERE submission_id = $1",
                sub_id
            )
            .execute(&self.pool)
            .await
            .map(|_| ()),
        )
    }

    pub async fn get_tag_id_by_title(&self, title: &str) -> DbResult<i32> {
        query_scalar_one!(self, "SELECT id FROM tags WHERE title = $1", title)
    }

    pub async fn get_all_submissions(&self) -> DbResult<Vec<Submission>> {
        query_as_all!(self, Submission, "SELECT * FROM submissions")
    }

    pub async fn get_submissions_with_tags(&self) -> DbResult<Vec<SubmissionWithTags>> {
        struct Inner {
            id: i32,
            user_id: Option<UserId>,
            status: SubmissionStatus,
            name: String,
            link: String,
            date: NaiveDate,
            author: String,
            additional_info: Option<String>,
            tags: Option<Vec<String>>,
        }

        let data = query_as_all!(
            self,
            Inner,
            "SELECT *, ARRAY(
    SELECT title
    FROM tags
    INNER JOIN submission_tag ON tags.id = tag_id
    WHERE submission_id = submissions.id
) AS tags
FROM submissions"
        )?;

        Ok(data
            .into_iter()
            .map(|i| SubmissionWithTags {
                base: Submission {
                    id: i.id,
                    user_id: i.user_id,
                    status: i.status,
                    name: i.name,
                    link: i.link,
                    date: i.date,
                    author: i.author,
                    additional_info: i.additional_info,
                },
                tags: i.tags.unwrap_or_default(),
            })
            .collect())
    }

    pub async fn get_submission(&self, sub_id: i32) -> DbResult<Submission> {
        query_as_one!(
            self,
            Submission,
            "SELECT * FROM submissions WHERE id = $1",
            sub_id
        )
    }

    pub async fn get_submission_tags_titles(&self, sub_id: i32) -> DbResult<Vec<String>> {
        query_scalar_all!(
            self,
            "SELECT title FROM tags INNER JOIN submission_tag ON tags.id = tag_id WHERE submission_id = $1",
            sub_id
        )
    }

    pub async fn count_submissions_with_status(&self, status: SubmissionStatus) -> DbResult<u32> {
        query_scalar_one!(
            self,
            "SELECT COUNT(*) FROM submissions WHERE status = $1",
            status
        )
        .map(|count| count.unwrap_or(0) as u32)
    }

    pub async fn count_submissions_without_status(
        &self,
        status: SubmissionStatus,
    ) -> DbResult<u32> {
        query_scalar_one!(
            self,
            "SELECT COUNT(*) FROM submissions WHERE status != $1",
            status
        )
        .map(|count| count.unwrap_or(0) as u32)
    }

    pub async fn get_submissions_with_status(
        &self,
        status: SubmissionStatus,
    ) -> DbResult<Vec<Submission>> {
        query_as_all!(
            self,
            Submission,
            "SELECT * FROM submissions WHERE status = $1",
            status
        )
    }

    pub async fn get_submissions_with_tags_without_status(
        &self,
        status: SubmissionStatus,
    ) -> DbResult<Vec<SubmissionWithTags>> {
        struct Inner {
            id: i32,
            user_id: Option<UserId>,
            status: SubmissionStatus,
            name: String,
            link: String,
            date: NaiveDate,
            author: String,
            additional_info: Option<String>,
            tags: Option<Vec<String>>,
        }

        let data = query_as_all!(
            self,
            Inner,
            "SELECT *, ARRAY(
    SELECT title
    FROM tags
    INNER JOIN submission_tag ON tags.id = tag_id
    WHERE submission_id = submissions.id
) AS tags
FROM submissions WHERE status != $1",
            status
        )?;

        Ok(data
            .into_iter()
            .map(|i| SubmissionWithTags {
                base: Submission {
                    id: i.id,
                    user_id: i.user_id,
                    status: i.status,
                    name: i.name,
                    link: i.link,
                    date: i.date,
                    author: i.author,
                    additional_info: i.additional_info,
                },
                tags: i.tags.unwrap_or_default(),
            })
            .collect())
    }

    pub async fn get_submission_reviews(&self, sub_id: i32) -> DbResult<Vec<Review>> {
        query_as_all!(
            self,
            Review,
            "SELECT * FROM reviews WHERE submission_id = $1",
            sub_id
        )
    }

    pub async fn submission_exists(&self, sub_id: i32) -> DbResult<bool> {
        query_scalar_one!(
            self,
            "SELECT EXISTS(SELECT 1 FROM submissions WHERE id = $1)",
            sub_id
        )
        .map(Option::unwrap_or_default)
    }

    pub async fn get_tags(&self) -> DbResult<Vec<Tag>> {
        query_as_all!(
            self,
            Tag,
            "SELECT tags.title AS tag, tag_categories.title AS category FROM tag_categories JOIN tags on tag_categories.id = tags.category_id"
        )
    }

    pub async fn get_submissions_with_tag(&self, tag_id: i32) -> DbResult<Vec<Submission>> {
        query_as_all!(
            self,
            Submission,
            "SELECT id, user_id, status, name, link, date, author, additional_info FROM submissions INNER JOIN submission_tag ON submission_id = submissions.id WHERE tag_id = $1",
            tag_id
        )
    }

    pub async fn get_tags_categories(&self) -> DbResult<Vec<TagCategory>> {
        query_as_all!(
            self,
            TagCategory,
            "SELECT title, panel_only, \"order\" FROM tag_categories"
        )
    }

    pub async fn get_tags_categories_no_panel(&self) -> DbResult<Vec<TagCategory>> {
        query_as_all!(
            self,
            TagCategory,
            "SELECT title, panel_only, \"order\" FROM tag_categories WHERE panel_only = false"
        )
    }

    pub async fn get_tags_category_by_title(&self, title: &str) -> DbResult<TagCategory> {
        query_as_one!(
            self,
            TagCategory,
            "SELECT title, panel_only, \"order\" FROM tag_categories WHERE title = $1",
            title
        )
    }

    pub async fn create_submission_review(
        &self,
        sub_id: i32,
        author: &str,
        link: &str,
        rating: i32,
    ) -> DbResult<i32> {
        query_scalar_one!(
            self,
            "INSERT INTO reviews (submission_id, author, link, rating) VALUES ($1, $2, $3, $4) RETURNING id",
            sub_id,
            author,
            link,
            rating
        )
    }

    pub async fn delete_submission_review(&self, review_id: i32) -> DbResult<()> {
        convert_result(
            sqlx::query!("DELETE FROM reviews WHERE id = $1", review_id)
                .execute(&self.pool)
                .await
                .map(|_| ()),
        )
    }

    pub async fn create_tag(&self, name: &str, category: &str) -> DbResult<()> {
        convert_result(
            sqlx::query!("INSERT INTO tags (title, category_id) SELECT $1, tag_categories.id FROM tag_categories WHERE tag_categories.title = $2", name, category)
                .execute(&self.pool)
                .await
                .map(|_| ())
        )
    }

    pub async fn edit_tag(&self, name: &str, new_name: &str, category: &str) -> DbResult<()> {
        convert_result(
            sqlx::query!(
                "
                UPDATE tags
                SET title = $2, category_id = (SELECT id FROM tag_categories WHERE title = $3)
                WHERE title = $1
                ",
                name,
                new_name,
                category
            )
            .execute(&self.pool)
            .await
            .map(|_| ()),
        )
    }

    pub async fn delete_tag(&self, name: &str) -> DbResult<()> {
        convert_result(
            sqlx::query!("DELETE FROM tags WHERE title = $1", name)
                .execute(&self.pool)
                .await
                .map(|_| ()),
        )
    }

    pub async fn create_tag_category(
        &self,
        name: &str,
        panel_only: bool,
        order: i32,
    ) -> DbResult<()> {
        convert_result(
            sqlx::query!(
                "INSERT INTO tag_categories (title, panel_only, \"order\") VALUES ($1, $2, $3)",
                name,
                panel_only,
                order
            )
            .execute(&self.pool)
            .await
            .map(|_| ()),
        )
    }

    pub async fn edit_tag_category(
        &self,
        name: &str,
        new_name: &str,
        panel_only: bool,
        order: i32,
    ) -> DbResult<()> {
        convert_result(
            sqlx::query!(
                "
                UPDATE tag_categories
                SET title = $2, panel_only = $3, \"order\" = $4
                WHERE title = $1
                ",
                name,
                new_name,
                panel_only,
                order
            )
            .execute(&self.pool)
            .await
            .map(|_| ()),
        )
    }

    pub async fn delete_tag_category(&self, name: &str) -> DbResult<()> {
        convert_result(
            sqlx::query!("DELETE FROM tag_categories WHERE title = $1", name)
                .execute(&self.pool)
                .await
                .map(|_| ()),
        )
    }

    pub async fn get_tags_names_in_category_by_name(
        &self,
        category: &str,
    ) -> DbResult<Vec<String>> {
        query_scalar_all!(
            self,
            "SELECT tags.title FROM tags JOIN tag_categories ON tag_categories.id = tags.category_id WHERE tag_categories.title = $1",
            category
        )
    }

    pub async fn query_submissions_with_tags(
        &self,
        limit: Option<u32>,
        offset: u32,
        status: &[SubmissionStatus],
        date_order: Option<Order>,
    ) -> DbResult<Vec<SubmissionWithTags>> {
        struct Inner {
            id: i32,
            user_id: Option<UserId>,
            status: SubmissionStatus,
            name: String,
            link: String,
            date: NaiveDate,
            author: String,
            additional_info: Option<String>,
            tags: Option<Vec<String>>,
        }

        let limit = limit.map(|v| v as i64);

        let data = match date_order {
            Some(Order::Asc) => query_as_all!(
                self,
                Inner,
                "SELECT *, ARRAY(
                    SELECT title
                    FROM tags
                    INNER JOIN submission_tag ON tags.id = tag_id
                    WHERE submission_id = submissions.id
                ) AS tags
                FROM submissions
                WHERE status = ANY($1::submission_status[])
                ORDER BY date, id
                LIMIT $2 OFFSET $3
                ",
                status,
                limit,
                offset as i64
            )?,
            Some(Order::Desc) => query_as_all!(
                self,
                Inner,
                "SELECT *, ARRAY(
                    SELECT title
                    FROM tags
                    INNER JOIN submission_tag ON tags.id = tag_id
                    WHERE submission_id = submissions.id
                ) AS tags
                FROM submissions
                WHERE status = ANY($1::submission_status[])
                ORDER BY date DESC, id DESC
                LIMIT $2 OFFSET $3
                ",
                status,
                limit,
                offset as i64
            )?,
            None => query_as_all!(
                self,
                Inner,
                "SELECT *, ARRAY(
                    SELECT title
                    FROM tags
                    INNER JOIN submission_tag ON tags.id = tag_id
                    WHERE submission_id = submissions.id
                ) AS tags
                FROM submissions
                WHERE status = ANY($1::submission_status[])
                LIMIT $2 OFFSET $3
                ",
                status,
                limit,
                offset as i64
            )?,
        };

        Ok(data
            .into_iter()
            .map(|i| SubmissionWithTags {
                base: Submission {
                    id: i.id,
                    user_id: i.user_id,
                    status: i.status,
                    name: i.name,
                    link: i.link,
                    date: i.date,
                    author: i.author,
                    additional_info: i.additional_info,
                },
                tags: i.tags.unwrap_or_default(),
            })
            .collect())
    }

    pub async fn query_submissions_count(&self, status: &[SubmissionStatus]) -> DbResult<u32> {
        let count = query_scalar_one!(
            self,
            "SELECT COUNT(*)
            FROM submissions
            WHERE status = ANY($1::submission_status[])
            ",
            status
        )?;

        Ok(count.unwrap_or(0) as u32)
    }
}
