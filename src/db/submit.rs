use super::{Database, DbResult, schema::*};
use crate::service::{submissions::Rate, users::UserId};
use chrono::NaiveDate;
use diesel::{
    AsChangeset, BoolExpressionMethods, ExpressionMethods, HasQuery, Insertable,
    NullableExpressionMethods, OptionalExtension, QueryDsl, SelectableHelper, delete,
    dsl::{array, count, exists},
    expression::array_comparison::AsInExpression,
    insert_into,
    pg::returning::old,
    select, update,
};
use diesel_async::{RunQueryDsl, futures_util::TryStreamExt};
use diesel_enums::pg_enum;
use rand::random_range;
use serde::{Deserialize, Serialize};
use std::str::FromStr;
use thiserror::Error;

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[pg_enum]
#[db(sql_type=sql_types::SubmissionStatus)]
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

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
#[derive(HasQuery)]
#[diesel(table_name = submissions)]
pub struct Submission {
    pub id: i32,
    pub user_id: Option<UserId>,
    pub status: SubmissionStatus,
    pub name: String,
    pub link: String,
    pub date: NaiveDate,
    pub author: String,
    pub additional_info: Option<String>,
    pub rating: i32,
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
#[derive(HasQuery)]
#[diesel(table_name = reviews)]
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
#[derive(HasQuery)]
#[diesel(table_name = tag_categories)]
pub struct TagCategory {
    #[serde(rename = "category")]
    pub title: String,
    pub panel_only: bool,
    pub order: i32,
}

#[derive(Insertable)]
#[diesel(table_name = submissions)]
struct NewSubmission<'a> {
    status: SubmissionStatus,
    name: &'a str,
    link: &'a str,
    author: &'a str,
    additional_info: Option<&'a str>,
    user_id: Option<UserId>,
}

#[derive(Insertable)]
#[diesel(table_name = submission_tag)]
struct NewSubmissionTagPair {
    submission_id: i32,
    tag_id: i32,
}

#[derive(AsChangeset)]
#[diesel(table_name = submissions)]
struct UpdateSubmission<'a> {
    name: &'a str,
    link: &'a str,
    author: &'a str,
    additional_info: Option<&'a str>,
    date: NaiveDate,
    user_id: Option<UserId>,
}

#[derive(Insertable)]
#[diesel(table_name = reviews)]
struct NewReview<'a> {
    submission_id: i32,
    author: &'a str,
    link: &'a str,
    rating: i32,
}

#[derive(Insertable, AsChangeset)]
#[diesel(table_name = tag_categories)]
struct NewTagCategory<'a> {
    title: &'a str,
    panel_only: bool,
    order: i32,
}

#[derive(Insertable, AsChangeset)]
#[diesel(table_name = user_submission_rate)]
struct NewUserSubmissionRate {
    user_id: UserId,
    submission_id: i32,
    rate: Option<Rate>,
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
        let mut conn = self.pool.get().await?;
        let record = NewSubmission {
            status,
            name,
            link,
            author,
            additional_info,
            user_id,
        };

        record
            .insert_into(submissions::table)
            .returning((submissions::id, submissions::date))
            .get_result::<(i32, NaiveDate)>(&mut conn)
            .await
            .map_err(Into::into)
    }

    pub async fn delete_submission(&self, id: i32) -> DbResult<()> {
        let mut conn = self.pool.get().await?;
        delete(submissions::table)
            .filter(submissions::id.eq(id))
            .execute(&mut conn)
            .await?;
        Ok(())
    }

    pub async fn set_submission_status(&self, id: i32, status: SubmissionStatus) -> DbResult<()> {
        let mut conn = self.pool.get().await?;
        update(submissions::table)
            .filter(submissions::id.eq(id))
            .set(submissions::status.eq(status))
            .execute(&mut conn)
            .await?;
        Ok(())
    }

    pub async fn add_submission_tags(
        &self,
        id: i32,
        tags: impl IntoIterator<Item = i32>,
    ) -> DbResult<()> {
        let mut conn = self.pool.get().await?;
        let records: Vec<_> = tags
            .into_iter()
            .map(|tag_id| NewSubmissionTagPair {
                submission_id: id,
                tag_id,
            })
            .collect();

        records
            .insert_into(submission_tag::table)
            .execute(&mut conn)
            .await?;
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn edit_submission(
        &self,
        sub_id: i32,
        name: &str,
        link: &str,
        author: &str,
        additional_info: Option<&str>,
        date: NaiveDate,
        user_id: Option<UserId>,
    ) -> DbResult<()> {
        let mut conn = self.pool.get().await?;
        let record = UpdateSubmission {
            name,
            link,
            author,
            additional_info,
            date,
            user_id,
        };

        update(submissions::table)
            .filter(submissions::id.eq(sub_id))
            .set(record)
            .execute(&mut conn)
            .await?;
        Ok(())
    }

    pub async fn remove_all_submission_tags(&self, sub_id: i32) -> DbResult<()> {
        let mut conn = self.pool.get().await?;
        delete(submission_tag::table)
            .filter(submission_tag::submission_id.eq(sub_id))
            .execute(&mut conn)
            .await?;
        Ok(())
    }

    pub async fn get_tag_id_by_title(&self, title: &str) -> DbResult<i32> {
        let mut conn = self.pool.get().await?;
        tags::table
            .select(tags::id)
            .filter(tags::title.eq(title))
            .first(&mut conn)
            .await
            .map_err(Into::into)
    }

    pub async fn get_all_submissions(&self) -> DbResult<Vec<Submission>> {
        let mut conn = self.pool.get().await?;
        Submission::query()
            .load(&mut conn)
            .await
            .map_err(Into::into)
    }

    pub async fn get_submissions_with_tags(&self) -> DbResult<Vec<SubmissionWithTags>> {
        let mut conn = self.pool.get().await?;
        submissions::table
            .select((
                Submission::as_select(),
                array(
                    tags::table
                        .select(tags::title)
                        .inner_join(submission_tag::table)
                        .filter(submission_tag::submission_id.eq(submissions::id)),
                ),
            ))
            .load_stream(&mut conn)
            .await?
            .map_ok(|(base, tags)| SubmissionWithTags { base, tags })
            .try_collect()
            .await
            .map_err(Into::into)
    }

    pub async fn get_submission(&self, sub_id: i32) -> DbResult<Submission> {
        let mut conn = self.pool.get().await?;
        Submission::query()
            .filter(submissions::id.eq(sub_id))
            .first(&mut conn)
            .await
            .map_err(Into::into)
    }

    pub async fn get_submission_with_tags(&self, sub_id: i32) -> DbResult<SubmissionWithTags> {
        let mut conn = self.pool.get().await?;
        submissions::table
            .select((
                Submission::as_select(),
                array(
                    tags::table
                        .select(tags::title)
                        .inner_join(submission_tag::table)
                        .filter(submission_tag::submission_id.eq(submissions::id)),
                ),
            ))
            .filter(submissions::id.eq(sub_id))
            .first(&mut conn)
            .await
            .map(|(base, tags)| SubmissionWithTags { base, tags })
            .map_err(Into::into)
    }

    pub async fn get_submission_tags_titles(&self, sub_id: i32) -> DbResult<Vec<String>> {
        let mut conn = self.pool.get().await?;
        tags::table
            .select(tags::title)
            .inner_join(submission_tag::table)
            .filter(submission_tag::submission_id.eq(sub_id))
            .load(&mut conn)
            .await
            .map_err(Into::into)
    }

    pub async fn count_submissions_with_status(&self, status: SubmissionStatus) -> DbResult<u32> {
        let mut conn = self.pool.get().await?;
        submissions::table
            .count()
            .filter(submissions::status.eq(status))
            .first(&mut conn)
            .await
            .map_err(Into::into)
            .map(|count: i64| count as u32)
    }

    pub async fn count_submissions_without_status(
        &self,
        status: SubmissionStatus,
    ) -> DbResult<u32> {
        let mut conn = self.pool.get().await?;
        submissions::table
            .count()
            .filter(submissions::status.ne(status))
            .first(&mut conn)
            .await
            .map_err(Into::into)
            .map(|count: i64| count as u32)
    }

    pub async fn get_submissions_with_status(
        &self,
        status: SubmissionStatus,
    ) -> DbResult<Vec<Submission>> {
        let mut conn = self.pool.get().await?;
        Submission::query()
            .filter(submissions::status.eq(status))
            .load(&mut conn)
            .await
            .map_err(Into::into)
    }

    pub async fn get_submissions_with_tags_without_status(
        &self,
        status: SubmissionStatus,
    ) -> DbResult<Vec<SubmissionWithTags>> {
        let mut conn = self.pool.get().await?;
        submissions::table
            .select((
                Submission::as_select(),
                array(
                    tags::table
                        .select(tags::title)
                        .inner_join(submission_tag::table)
                        .filter(submission_tag::submission_id.eq(submissions::id)),
                ),
            ))
            .filter(submissions::status.ne(status))
            .load_stream(&mut conn)
            .await?
            .map_ok(|(base, tags)| SubmissionWithTags { base, tags })
            .try_collect()
            .await
            .map_err(Into::into)
    }

    pub async fn get_submission_reviews(&self, sub_id: i32) -> DbResult<Vec<Review>> {
        let mut conn = self.pool.get().await?;
        Review::query()
            .filter(reviews::submission_id.eq(sub_id))
            .load(&mut conn)
            .await
            .map_err(Into::into)
    }

    pub async fn submission_exists(&self, sub_id: i32) -> DbResult<bool> {
        let mut conn = self.pool.get().await?;
        select(exists(
            submissions::table.filter(submissions::id.eq(sub_id)),
        ))
        .first(&mut conn)
        .await
        .map_err(Into::into)
    }

    pub async fn get_all_tags(&self) -> DbResult<Vec<Tag>> {
        let mut conn = self.pool.get().await?;
        tags::table
            .inner_join(tag_categories::table)
            .select((tags::title, tag_categories::title))
            .load_stream(&mut conn)
            .await?
            .map_ok(|(tag, category)| Tag { tag, category })
            .try_collect()
            .await
            .map_err(Into::into)
    }

    pub async fn get_submissions_with_tag(&self, tag_id: i32) -> DbResult<Vec<Submission>> {
        let mut conn = self.pool.get().await?;
        Submission::query()
            .inner_join(submission_tag::table)
            .filter(submission_tag::tag_id.eq(tag_id))
            .load(&mut conn)
            .await
            .map_err(Into::into)
    }

    pub async fn get_tags_categories(&self) -> DbResult<Vec<TagCategory>> {
        let mut conn = self.pool.get().await?;
        TagCategory::query()
            .load(&mut conn)
            .await
            .map_err(Into::into)
    }

    pub async fn get_tags_categories_no_panel(&self) -> DbResult<Vec<TagCategory>> {
        let mut conn = self.pool.get().await?;
        TagCategory::query()
            .filter(tag_categories::panel_only.eq(false))
            .load(&mut conn)
            .await
            .map_err(Into::into)
    }

    pub async fn get_tags_category_by_title(&self, title: &str) -> DbResult<TagCategory> {
        let mut conn = self.pool.get().await?;
        TagCategory::query()
            .filter(tag_categories::title.eq(title))
            .first(&mut conn)
            .await
            .map_err(Into::into)
    }

    pub async fn create_submission_review(
        &self,
        sub_id: i32,
        author: &str,
        link: &str,
        rating: i32,
    ) -> DbResult<i32> {
        let mut conn = self.pool.get().await?;
        let record = NewReview {
            submission_id: sub_id,
            author,
            link,
            rating,
        };

        record
            .insert_into(reviews::table)
            .returning(reviews::id)
            .get_result(&mut conn)
            .await
            .map_err(Into::into)
    }

    pub async fn delete_submission_review(&self, review_id: i32) -> DbResult<()> {
        let mut conn = self.pool.get().await?;
        delete(reviews::table)
            .filter(reviews::id.eq(review_id))
            .execute(&mut conn)
            .await?;
        Ok(())
    }

    pub async fn create_tag(&self, name: &str, category: &str) -> DbResult<()> {
        let mut conn = self.pool.get().await?;
        insert_into(tags::table)
            .values((
                tags::title.eq(name),
                tags::category_id.eq(tag_categories::table
                    .select(tag_categories::id)
                    .filter(tag_categories::title.eq(category))
                    .single_value()
                    .assume_not_null()),
            ))
            .execute(&mut conn)
            .await?;
        Ok(())
    }

    pub async fn edit_tag(&self, name: &str, new_name: &str, category: &str) -> DbResult<()> {
        let mut conn = self.pool.get().await?;
        update(tags::table)
            .filter(tags::title.eq(name))
            .set((
                tags::title.eq(new_name),
                tags::category_id.eq(tag_categories::table
                    .select(tag_categories::id)
                    .filter(tag_categories::title.eq(category))
                    .as_in_expression()),
            ))
            .execute(&mut conn)
            .await?;
        Ok(())
    }

    pub async fn delete_tag(&self, name: &str) -> DbResult<()> {
        let mut conn = self.pool.get().await?;
        delete(tags::table)
            .filter(tags::title.eq(name))
            .execute(&mut conn)
            .await?;
        Ok(())
    }

    pub async fn create_tag_category(
        &self,
        title: &str,
        panel_only: bool,
        order: i32,
    ) -> DbResult<()> {
        let mut conn = self.pool.get().await?;
        let record = NewTagCategory {
            title,
            panel_only,
            order,
        };

        record
            .insert_into(tag_categories::table)
            .execute(&mut conn)
            .await?;
        Ok(())
    }

    pub async fn edit_tag_category(
        &self,
        title: &str,
        new_title: &str,
        panel_only: bool,
        order: i32,
    ) -> DbResult<()> {
        let mut conn = self.pool.get().await?;
        let values = NewTagCategory {
            title: new_title,
            panel_only,
            order,
        };
        update(tag_categories::table)
            .filter(tag_categories::title.eq(title))
            .set(values)
            .execute(&mut conn)
            .await?;
        Ok(())
    }

    pub async fn delete_tag_category(&self, name: &str) -> DbResult<()> {
        let mut conn = self.pool.get().await?;
        delete(tag_categories::table)
            .filter(tag_categories::title.eq(name))
            .execute(&mut conn)
            .await?;
        Ok(())
    }

    pub async fn get_tags_names_in_category_by_name(
        &self,
        category: &str,
    ) -> DbResult<Vec<String>> {
        let mut conn = self.pool.get().await?;
        tags::table
            .select(tags::title)
            .inner_join(tag_categories::table)
            .filter(tag_categories::title.eq(category))
            .load(&mut conn)
            .await
            .map_err(Into::into)
    }

    pub async fn query_submissions_with_tags(
        &self,
        limit: Option<u32>,
        offset: u32,
        status: &[SubmissionStatus],
        user_id: Option<UserId>,
        date_order: Option<Order>,
    ) -> DbResult<Vec<SubmissionWithTags>> {
        let mut conn = self.pool.get().await?;
        let mut query = submissions::table
            .select((
                Submission::as_select(),
                array(
                    tags::table
                        .select(tags::title)
                        .inner_join(submission_tag::table)
                        .filter(submission_tag::submission_id.eq(submissions::id)),
                ),
            ))
            .filter(submissions::status.eq_any(status))
            .offset(offset as _)
            .into_boxed();

        if let Some(limit) = limit {
            query = query.limit(limit as _);
        }

        if let Some(user_id) = user_id {
            query = query.filter(submissions::user_id.eq(user_id));
        }

        match date_order {
            Some(Order::Desc) => query = query.order(submissions::date.desc()),
            Some(Order::Asc) => query = query.order(submissions::date.asc()),
            None => query = query.order(submissions::id.desc()),
        }

        query
            .load_stream(&mut conn)
            .await?
            .map_ok(|(base, tags)| SubmissionWithTags { base, tags })
            .try_collect()
            .await
            .map_err(Into::into)
    }

    pub async fn query_submissions_count(
        &self,
        status: &[SubmissionStatus],
        user_id: Option<UserId>,
    ) -> DbResult<u32> {
        let mut conn = self.pool.get().await?;
        let mut query = submissions::table
            .count()
            .filter(submissions::status.eq_any(status))
            .into_boxed();

        if let Some(user_id) = user_id {
            query = query.filter(submissions::user_id.eq(user_id));
        }

        query
            .first(&mut conn)
            .await
            .map_err(Into::into)
            .map(|count: i64| count as u32)
    }

    pub async fn random_submission(&self) -> DbResult<Submission> {
        let mut conn = self.pool.get().await?;
        let count = self
            .count_submissions_with_status(SubmissionStatus::Verified)
            .await?;
        let idx = random_range(0..count);

        Submission::query()
            .filter(submissions::status.eq(SubmissionStatus::Verified))
            .limit(1)
            .offset(idx as i64)
            .first(&mut conn)
            .await
            .map_err(Into::into)
    }

    pub async fn set_user_submission_rate(
        &self,
        user_id: UserId,
        sub_id: i32,
        rate: Rate,
    ) -> DbResult<Option<Rate>> {
        let mut conn = self.pool.get().await?;
        let res = update(user_submission_rate::table)
            .filter(
                user_submission_rate::user_id
                    .eq(user_id)
                    .and(user_submission_rate::submission_id.eq(sub_id)),
            )
            .set(user_submission_rate::rate.eq(rate))
            .returning(old(user_submission_rate::rate))
            .get_result(&mut conn)
            .await;

        match res {
            Ok(val) => Ok(val),
            Err(diesel::result::Error::NotFound) => {
                let record = NewUserSubmissionRate {
                    user_id,
                    submission_id: sub_id,
                    rate: Some(rate),
                };

                record
                    .insert_into(user_submission_rate::table)
                    .execute(&mut conn)
                    .await?;

                Ok(None)
            }
            Err(err) => Err(err.into()),
        }
    }

    pub async fn delete_user_submission_rate(
        &self,
        user_id: UserId,
        sub_id: i32,
    ) -> DbResult<Option<Rate>> {
        let mut conn = self.pool.get().await?;
        delete(user_submission_rate::table)
            .filter(
                user_submission_rate::user_id
                    .eq(user_id)
                    .and(user_submission_rate::submission_id.eq(sub_id)),
            )
            .returning(user_submission_rate::rate)
            .get_result(&mut conn)
            .await
            .optional()
            .map_err(Into::into)
            .map(Option::flatten)
    }

    pub async fn add_submission_rating(&self, sub_id: i32, points: i32) -> DbResult<()> {
        let mut conn = self.pool.get().await?;
        update(submissions::table)
            .set(submissions::rating.eq(submissions::rating + points))
            .filter(submissions::id.eq(sub_id))
            .execute(&mut conn)
            .await?;
        Ok(())
    }

    pub async fn get_user_submission_rate(
        &self,
        sub_id: i32,
        user_id: UserId,
    ) -> DbResult<Option<Rate>> {
        let mut conn = self.pool.get().await?;
        user_submission_rate::table
            .select(user_submission_rate::rate)
            .filter(
                user_submission_rate::user_id
                    .eq(user_id)
                    .and(user_submission_rate::submission_id.eq(sub_id)),
            )
            .first(&mut conn)
            .await
            .optional()
            .map_err(Into::into)
            .map(Option::flatten)
    }

    pub async fn get_user_submissions_count(&self, user: UserId) -> DbResult<u32> {
        let mut conn = self.pool.get().await?;
        submissions::table
            .select(count(submissions::id))
            .filter(submissions::user_id.eq(user))
            .first(&mut conn)
            .await
            .map_err(Into::into)
            .map(|v: i64| v as _)
    }
}
