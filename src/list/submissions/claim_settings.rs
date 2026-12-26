use crate::{
    app_data::db::DbConnection,
    audit::{AuditEntityType, AuditLogEntry, Auditable},
    error_handler::ApiError,
    list::List,
    schema::submission_claim_settings,
};
use diesel::{pg::Pg, prelude::*};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Debug, Serialize, Deserialize, ToSchema, Queryable, Selectable)]
#[diesel(table_name = submission_claim_settings, check_for_backend(Pg))]
pub struct ClaimSettings {
    #[serde(skip)]
    pub id: Uuid,
    #[serde(skip)]
    #[diesel(deserialize_as = List)]
    pub list_id: Option<List>,
    /// For reviewers that can check raw footage, how likely they are to claim submissions from the full queue
    #[schema(minimum = 0, maximum = 100, default = 100)]
    pub full_queue_percentage: i16,
    /// For all reviewers, how likely they are to claim submissions from the priority queue
    #[schema(minimum = 0, maximum = 100, default = 100)]
    pub priority_percentage: i16,
}

impl Auditable for ClaimSettings {
    const ENTITY_TYPE: AuditEntityType = AuditEntityType::SubmissionClaimSettings;

    fn entity_id(&self) -> Uuid {
        self.id
    }

    fn entity_display(&self, _conn: &mut DbConnection) -> Result<String, ApiError> {
        Ok("Submission claim settings".to_owned())
    }

    fn list_id(&self) -> Option<List> {
        self.list_id
    }
}

impl ClaimSettings {
    pub fn get(conn: &mut DbConnection, list: List) -> Result<Self, ApiError> {
        Ok(submission_claim_settings::table
            .find(list)
            .select(Self::as_select())
            .first(conn)?)
    }

    pub fn update(
        conn: &mut DbConnection,
        list: List,
        actor_id: Uuid,
        settings: &Self,
    ) -> Result<Self, ApiError> {
        if !(0..=100).contains(&settings.full_queue_percentage)
            || !(0..=100).contains(&settings.priority_percentage)
        {
            return Err(ApiError::BadRequest(
                "Claim percentages must be between 0 and 100",
            ));
        }

        let before = submission_claim_settings::table
            .find(list)
            .for_update()
            .select(Self::as_select())
            .first(conn)?;
        let after = diesel::update(submission_claim_settings::table.find(list))
            .set((
                submission_claim_settings::full_queue_percentage.eq(settings.full_queue_percentage),
                submission_claim_settings::priority_percentage.eq(settings.priority_percentage),
            ))
            .returning(Self::as_select())
            .get_result(conn)?;
        AuditLogEntry::log_update(conn, Some(actor_id), &before, &after)?;
        Ok(after)
    }
}
