// @generated automatically by Diesel CLI.

pub mod sql_types {
    #[derive(Clone, diesel::query_builder::QueryId, diesel::sql_types::SqlType)]
    #[diesel(postgres_type(name = "edit_field"))]
    #[diesel(enum_type)]
    pub struct EditField;

    #[derive(Clone, diesel::query_builder::QueryId, diesel::sql_types::SqlType)]
    #[diesel(postgres_type(name = "submission_rate"))]
    #[diesel(enum_type)]
    pub struct SubmissionRate;

    #[derive(Clone, diesel::query_builder::QueryId, diesel::sql_types::SqlType)]
    #[diesel(postgres_type(name = "submission_status"))]
    #[diesel(enum_type)]
    pub struct SubmissionStatus;
}

pub mod rust_types {
    #[derive(Clone, Copy, Debug, Eq, PartialEq, diesel::types::Enum)]
    #[diesel(sql_type = super::sql_types::EditField)]
    pub enum EditField {
        #[diesel(rename = "bio")]
        Bio,
        #[diesel(rename = "site")]
        Site,
    }

    #[derive(Clone, Copy, Debug, Eq, PartialEq, diesel::types::Enum)]
    #[diesel(sql_type = super::sql_types::SubmissionRate)]
    pub enum SubmissionRate {
        #[diesel(rename = "down")]
        Down,
        #[diesel(rename = "up")]
        Up,
    }

    #[derive(Clone, Copy, Debug, Eq, PartialEq, diesel::types::Enum)]
    #[diesel(sql_type = super::sql_types::SubmissionStatus)]
    pub enum SubmissionStatus {
        #[diesel(rename = "unverified")]
        Unverified,
        #[diesel(rename = "verified")]
        Verified,
        #[diesel(rename = "rejected")]
        Rejected,
    }
}

diesel::table! {
    community_content (id) {
        id -> Int4,
        name -> Text,
        link -> Text,
        author -> Text,
        label -> Text,
        description -> Text,
    }
}

diesel::table! {
    use diesel::sql_types::*;
    use super::sql_types::EditField;

    edit_requests (id) {
        id -> Int4,
        user_id -> Int8,
        field -> EditField,
        value -> Nullable<Text>,
    }
}

diesel::table! {
    gamejam_content (gamejam_id, content_id) {
        gamejam_id -> Int4,
        content_id -> Int4,
    }
}

diesel::table! {
    gamejams (id) {
        id -> Int4,
        name -> Text,
        title -> Text,
        start_date -> Date,
        end_date -> Date,
        link -> Text,
    }
}

diesel::table! {
    notifications (id) {
        id -> Int4,
        user_id -> Int8,
        title -> Text,
        body -> Text,
        seen -> Bool,
    }
}

diesel::table! {
    reviews (id) {
        id -> Int4,
        submission_id -> Int4,
        author -> Text,
        link -> Text,
        rating -> Int4,
    }
}

diesel::table! {
    submission_tag (submission_id, tag_id) {
        submission_id -> Int4,
        tag_id -> Int4,
    }
}

diesel::table! {
    use diesel::sql_types::*;
    use super::sql_types::SubmissionStatus;

    submissions (id) {
        id -> Int4,
        status -> SubmissionStatus,
        name -> Text,
        link -> Text,
        date -> Date,
        author -> Text,
        additional_info -> Nullable<Text>,
        user_id -> Nullable<Int8>,
        rating -> Int4,
    }
}

diesel::table! {
    tag_categories (id) {
        id -> Int4,
        title -> Text,
        panel_only -> Bool,
        order -> Int4,
    }
}

diesel::table! {
    tags (id) {
        id -> Int4,
        category_id -> Int4,
        title -> Text,
    }
}

diesel::table! {
    use diesel::sql_types::*;
    use super::sql_types::SubmissionRate;

    user_submission_rate (submission_id, user_id) {
        submission_id -> Int4,
        user_id -> Int8,
        rate -> Nullable<SubmissionRate>,
    }
}

diesel::table! {
    users (id) {
        id -> Int8,
        username -> Nullable<Text>,
        firstname -> Text,
        reputation -> Int4,
        bio -> Nullable<Text>,
        banned -> Bool,
        itch -> Nullable<Text>,
        youtube -> Nullable<Text>,
        tg_channel -> Nullable<Text>,
        soundcloud -> Nullable<Text>,
        bandcamp -> Nullable<Text>,
        github -> Nullable<Text>,
        boosty -> Nullable<Text>,
        site -> Nullable<Text>,
        respect -> Int4,
        respect_usage -> Int4,
        disrespect_usage -> Int4,
    }
}

diesel::table! {
    users_roles (user_id, role) {
        user_id -> Int8,
        role -> Int4,
    }
}

diesel::joinable!(edit_requests -> users (user_id));
diesel::joinable!(gamejam_content -> community_content (content_id));
diesel::joinable!(gamejam_content -> gamejams (gamejam_id));
diesel::joinable!(notifications -> users (user_id));
diesel::joinable!(reviews -> submissions (submission_id));
diesel::joinable!(submission_tag -> submissions (submission_id));
diesel::joinable!(submission_tag -> tags (tag_id));
diesel::joinable!(submissions -> users (user_id));
diesel::joinable!(tags -> tag_categories (category_id));
diesel::joinable!(user_submission_rate -> submissions (submission_id));
diesel::joinable!(user_submission_rate -> users (user_id));
diesel::joinable!(users_roles -> users (user_id));

diesel::allow_tables_to_appear_in_same_query!(
    community_content,
    edit_requests,
    gamejam_content,
    gamejams,
    notifications,
    reviews,
    submission_tag,
    submissions,
    tag_categories,
    tags,
    user_submission_rate,
    users,
    users_roles,
);
