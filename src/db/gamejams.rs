use super::{Database, DbResult, convert_result};
use crate::{query_as_all, query_as_one, query_scalar_one};
use chrono::NaiveDate;
use serde::Serialize;

#[derive(Debug)]
pub struct Gamejam {
    pub id: i32,
    pub name: String,
    pub start_date: NaiveDate,
    pub end_date: NaiveDate,
    pub link: String,
    pub title: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommunityContent {
    pub id: i32,
    pub name: String,
    pub link: String,
    pub author: String,
    pub label: String,
    pub description: String,
}

impl Database {
    pub async fn get_gamejams(&self) -> DbResult<Vec<Gamejam>> {
        query_as_all!(self, Gamejam, "SELECT * FROM gamejams",)
    }

    pub async fn get_all_gamejam_content(
        &self,
        gamejam_id: i32,
    ) -> DbResult<Vec<CommunityContent>> {
        query_as_all!(
            self,
            CommunityContent,
            "SELECT community_content.id, name, link, author, label, description FROM community_content INNER JOIN gamejam_content ON community_content.id = content_id WHERE gamejam_id = $1",
            gamejam_id
        )
    }

    pub async fn get_all_community_content(&self) -> DbResult<Vec<CommunityContent>> {
        query_as_all!(self, CommunityContent, "SELECT * FROM community_content")
    }

    pub async fn get_gamejam_by_name(&self, name: &str) -> DbResult<Gamejam> {
        query_as_one!(
            self,
            Gamejam,
            "SELECT * FROM gamejams WHERE name = $1",
            name
        )
    }

    pub async fn get_community_content_by_name(&self, name: &str) -> DbResult<CommunityContent> {
        query_as_one!(
            self,
            CommunityContent,
            "SELECT * FROM community_content WHERE name = $1",
            name,
        )
    }

    pub async fn create_gamejam(
        &self,
        name: &str,
        title: &str,
        link: &str,
        start_date: NaiveDate,
        end_date: NaiveDate,
    ) -> DbResult<i32> {
        query_scalar_one!(
            self,
            "INSERT INTO gamejams (name, title, link, start_date, end_date) values($1, $2, $3, $4, $5) RETURNING id",
            name,
            title,
            link,
            start_date,
            end_date
        )
    }

    pub async fn get_gamejam_id_from_name(&self, name: &str) -> DbResult<i32> {
        query_scalar_one!(self, "SELECT id FROM gamejams WHERE name = $1", name,)
    }

    pub async fn set_gamejam_content(&self, id: i32, content: &[String]) -> DbResult<()> {
        sqlx::query!("DELETE FROM gamejam_content WHERE gamejam_id = $1;", id)
            .execute(&self.pool)
            .await?;

        convert_result(
            sqlx::query!(
                "
                INSERT INTO gamejam_content (gamejam_id, content_id)
                SELECT $1, id FROM community_content
                WHERE name IN (SELECT * FROM UNNEST($2::TEXT[]))",
                id,
                content
            )
            .execute(&self.pool)
            .await
            .map(|_| ()),
        )
    }

    pub async fn remove_community_content(&self, name: &str) -> DbResult<()> {
        convert_result(
            sqlx::query!("DELETE FROM community_content WHERE name = $1;", name)
                .execute(&self.pool)
                .await
                .map(|_| ()),
        )
    }

    pub async fn add_community_content(
        &self,
        name: &str,
        link: &str,
        author: &str,
        label: &str,
        description: &str,
    ) -> DbResult<()> {
        convert_result(
            sqlx::query!(
                "INSERT INTO community_content (name, link, author, label, description) VALUES ($1, $2, $3, $4, $5)",
                name, link, author, label, description
            )
                .execute(&self.pool)
                .await
                .map(|_| ())
        )
    }
}
