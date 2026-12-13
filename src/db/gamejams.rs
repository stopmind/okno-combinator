use super::{Database, DbResult, schema::*};
use chrono::NaiveDate;
use diesel::{
    ExpressionMethods, HasQuery, Insertable, IntoSql, QueryDsl, dsl::delete, sql_types::Int4,
};
use diesel_async::RunQueryDsl;
use serde::Serialize;

#[derive(HasQuery)]
#[diesel(table_name = gamejams)]
pub struct Gamejam {
    pub id: i32,
    pub name: String,
    pub start_date: NaiveDate,
    pub end_date: NaiveDate,
    pub link: String,
    pub title: String,
}

#[derive(Insertable)]
#[diesel(table_name = gamejams)]
struct NewGamejam<'s> {
    name: &'s str,
    start_date: NaiveDate,
    end_date: NaiveDate,
    link: &'s str,
    title: &'s str,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
#[derive(HasQuery)]
#[diesel(table_name = community_content)]
pub struct CommunityContent {
    pub id: i32,
    pub name: String,
    pub link: String,
    pub author: String,
    pub label: String,
    pub description: String,
}

#[derive(Insertable)]
#[diesel(table_name = community_content)]
pub struct NewCommunityContent<'s> {
    pub name: &'s str,
    pub link: &'s str,
    pub author: &'s str,
    pub label: &'s str,
    pub description: &'s str,
}

impl Database {
    pub async fn get_gamejams(&self) -> DbResult<Vec<Gamejam>> {
        let mut conn = self.pool.get().await?;
        Gamejam::query().load(&mut conn).await.map_err(Into::into)
    }

    pub async fn get_all_gamejam_content(
        &self,
        gamejam_id: i32,
    ) -> DbResult<Vec<CommunityContent>> {
        let mut conn = self.pool.get().await?;
        CommunityContent::query()
            .inner_join(gamejam_content::table)
            .filter(gamejam_content::gamejam_id.eq(gamejam_id))
            .load(&mut conn)
            .await
            .map_err(Into::into)
    }

    pub async fn get_all_community_content(&self) -> DbResult<Vec<CommunityContent>> {
        let mut conn = self.pool.get().await?;
        CommunityContent::query()
            .load(&mut conn)
            .await
            .map_err(Into::into)
    }

    pub async fn get_gamejam_by_name(&self, name: &str) -> DbResult<Gamejam> {
        let mut conn = self.pool.get().await?;
        Gamejam::query()
            .filter(gamejams::name.eq(name))
            .first(&mut conn)
            .await
            .map_err(Into::into)
    }

    pub async fn get_community_content_by_name(&self, name: &str) -> DbResult<CommunityContent> {
        let mut conn = self.pool.get().await?;
        CommunityContent::query()
            .filter(community_content::name.eq(name))
            .first(&mut conn)
            .await
            .map_err(Into::into)
    }

    pub async fn create_gamejam(
        &self,
        name: &str,
        title: &str,
        link: &str,
        start_date: NaiveDate,
        end_date: NaiveDate,
    ) -> DbResult<i32> {
        let mut conn = self.pool.get().await?;
        let record = NewGamejam {
            name,
            start_date,
            end_date,
            link,
            title,
        };

        record
            .insert_into(gamejams::table)
            .returning(gamejams::id)
            .get_result(&mut conn)
            .await
            .map_err(Into::into)
    }

    pub async fn get_gamejam_id_from_name(&self, name: &str) -> DbResult<i32> {
        let mut conn = self.pool.get().await?;
        gamejams::table
            .select(gamejams::id)
            .filter(gamejams::name.eq(name))
            .first(&mut conn)
            .await
            .map_err(Into::into)
    }

    pub async fn set_gamejam_content<'a, I, S>(&self, id: i32, content: I) -> DbResult<()>
    where
        I: IntoIterator<Item = &'a S>,
        S: AsRef<str> + 'a,
    {
        use super::schema::gamejam_content::dsl::*;
        let mut conn = self.pool.get().await?;
        delete(gamejam_content)
            .filter(gamejam_id.eq(id))
            .execute(&mut conn)
            .await?;

        community_content::table
            .select((id.into_sql::<Int4>(), community_content::id))
            .filter(community_content::name.eq_any(content.into_iter().map(AsRef::as_ref)))
            .insert_into(gamejam_content)
            .into_columns((gamejam_id, content_id))
            .execute(&mut conn)
            .await?;
        Ok(())
    }

    pub async fn remove_community_content(&self, name: &str) -> DbResult<()> {
        let mut conn = self.pool.get().await?;
        delete(community_content::table)
            .filter(community_content::name.eq(name))
            .execute(&mut conn)
            .await?;
        Ok(())
    }

    pub async fn add_community_content(
        &self,
        name: &str,
        link: &str,
        author: &str,
        label: &str,
        description: &str,
    ) -> DbResult<()> {
        let mut conn = self.pool.get().await?;
        let record = NewCommunityContent {
            name,
            link,
            author,
            label,
            description,
        };

        record
            .insert_into(community_content::table)
            .execute(&mut conn)
            .await?;
        Ok(())
    }
}
