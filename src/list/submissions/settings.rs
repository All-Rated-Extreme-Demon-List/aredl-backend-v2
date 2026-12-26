use crate::{
    app_data::db::DbConnection,
    audit::{AuditEntityType, AuditLogEntry, Auditable},
    error_handler::ApiError,
    list::List,
    schema::{submission_settings, users},
    users::BaseUser,
};
use diesel::{pg::Pg, prelude::*};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Debug, Serialize, ToSchema, Queryable, Selectable)]
#[diesel(table_name = submission_settings, check_for_backend(Pg))]
pub struct SubmissionSettings {
    #[serde(skip)]
    pub id: Uuid,
    #[serde(skip)]
    pub list_id: List,
    /// Whether submissions can be sent to the list or if they are closed
    pub enabled: bool,
    /// For reviewers that can check raw footage, how likely they are to claim submissions from the full queue
    #[schema(minimum = 0, maximum = 100, default = 100)]
    pub full_queue_percentage: i16,
    /// For all reviewers, how likely they are to claim submissions from the priority queue
    #[schema(minimum = 0, maximum = 100, default = 100)]
    pub priority_percentage: i16,
    /// The moderator who last updated these settings
    pub updated_by: Option<Uuid>,
}

#[derive(Debug, Serialize, ToSchema, Queryable)]
pub struct SubmissionSettingsResolved {
    /// Whether submissions can be sent to the list or if they are closed
    pub enabled: bool,
    /// For reviewers that can check raw footage, how likely they are to claim submissions from the full queue
    #[schema(minimum = 0, maximum = 100, default = 100)]
    pub full_queue_percentage: i16,
    /// For all reviewers, how likely they are to claim submissions from the priority queue
    #[schema(minimum = 0, maximum = 100, default = 100)]
    pub priority_percentage: i16,
    /// The moderator who last updated these settings
    pub updated_by: Option<BaseUser>,
}

impl SubmissionSettingsResolved {
    pub fn get(conn: &mut DbConnection, list: List) -> Result<Self, ApiError> {
        Ok(submission_settings::table
            .find(list)
            .left_join(users::table)
            .select((
                submission_settings::enabled,
                submission_settings::full_queue_percentage,
                submission_settings::priority_percentage,
                Option::<BaseUser>::as_select(),
            ))
            .first(conn)?)
    }
}

#[derive(Debug, Deserialize, ToSchema, Default, AsChangeset)]
#[diesel(table_name = submission_settings)]
pub struct SubmissionSettingsUpdate {
    /// Whether submissions can be sent to the list or if they are closed
    pub enabled: Option<bool>,
    /// For reviewers that can check raw footage, how likely they are to claim submissions from the full queue
    #[schema(minimum = 0, maximum = 100)]
    pub full_queue_percentage: Option<i16>,
    /// For all reviewers, how likely they are to claim submissions from the priority queue
    #[schema(minimum = 0, maximum = 100)]
    pub priority_percentage: Option<i16>,
}

impl Auditable for SubmissionSettings {
    const ENTITY_TYPE: AuditEntityType = AuditEntityType::SubmissionSettings;

    fn entity_id(&self) -> Uuid {
        self.id
    }

    fn entity_display(&self, _conn: &mut DbConnection) -> Result<String, ApiError> {
        Ok("Submission settings".to_owned())
    }

    fn list_id(&self) -> Option<List> {
        Some(self.list_id)
    }
}

impl SubmissionSettings {
    pub fn get(conn: &mut DbConnection, list: List) -> Result<Self, ApiError> {
        Ok(submission_settings::table
            .find(list)
            .select(Self::as_select())
            .first(conn)?)
    }

    pub fn is_enabled(conn: &mut DbConnection, list: List) -> Result<bool, ApiError> {
        Ok(submission_settings::table
            .find(list)
            .select(submission_settings::enabled)
            .first(conn)?)
    }

    pub fn update(
        conn: &mut DbConnection,
        list: List,
        actor_id: Uuid,
        settings: &SubmissionSettingsUpdate,
    ) -> Result<SubmissionSettingsResolved, ApiError> {
        if settings
            .full_queue_percentage
            .is_some_and(|value| !(0..=100).contains(&value))
            || settings
                .priority_percentage
                .is_some_and(|value| !(0..=100).contains(&value))
        {
            return Err(ApiError::BadRequest(
                "Claim percentages must be between 0 and 100",
            ));
        }

        conn.transaction(|conn| {
            let before = submission_settings::table
                .find(list)
                .for_update()
                .select(Self::as_select())
                .first(conn)?;
            let after = diesel::update(submission_settings::table.find(list))
                .set((settings, submission_settings::updated_by.eq(actor_id)))
                .returning(Self::as_select())
                .get_result(conn)?;
            AuditLogEntry::log_update(conn, Some(actor_id), &before, &after)?;
            SubmissionSettingsResolved::get(conn, list)
        })
    }
}
