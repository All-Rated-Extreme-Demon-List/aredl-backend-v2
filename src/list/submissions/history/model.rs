use crate::list::List;
use crate::{
    app_data::db::DbConnection,
    auth::Authenticated,
    error_handler::ApiError,
    list::submissions::SubmissionStatus,
    roles::ReviewerVisibility,
    schema::{submission_history, users},
    users::BaseUser,
};
use chrono::{DateTime, Utc};
use diesel::{pg::Pg, Selectable};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use diesel::prelude::*;
#[derive(Debug, Serialize, Deserialize, Queryable, Insertable, Selectable, ToSchema)]
#[diesel(table_name = submission_history, check_for_backend(Pg))]
pub struct SubmissionHistory {
    pub id: Uuid,
    pub submission_id: Uuid,
    pub status: SubmissionStatus,
    pub timestamp: DateTime<Utc>,
    pub video_url: Option<String>,
    /// Completion time in milliseconds. Only present for platformer submissions.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub completion_time: Option<i64>,
    pub raw_url: Option<String>,
    pub mobile: Option<bool>,
    pub custom_copy_id: Option<i32>,
    pub mod_menu: Option<String>,
    pub user_notes: Option<String>,
    pub reviewer_notes: Option<String>,
    pub private_reviewer_notes: Option<String>,
    pub reviewer_id: Option<Uuid>,
    pub reviewed_via_claim: Option<bool>,
    pub locked: Option<bool>,
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct SubmissionHistoryResolved {
    /// The internal UUID of this submission history entry.
    pub id: Uuid,
    /// Internal UUID of the submission.
    pub submission_id: Uuid,
    /// The status of this submission
    pub status: SubmissionStatus,
    /// The timestamp when this submission history entry was created.
    pub timestamp: DateTime<Utc>,
    /// Completion video URL.
    ///
    /// The provider is enforced and the URL is stored in a standardized canonical form.
    /// See [Allowed video URL types](#allowed-video-url-types).
    pub video_url: Option<String>,
    /// Completion time in milliseconds. Only present for platformer submissions.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub completion_time: Option<i64>,
    /// Raw footage URL (optional).
    ///
    /// Only requires a valid URL (the site is not enforced). If the URL matches a recognized provider
    /// it is standardized, otherwise it is stored as-is.
    /// See [Allowed video URL types](#allowed-video-url-types).
    pub raw_url: Option<String>,
    /// Whether the record was completed on mobile or not.
    pub mobile: Option<bool>,
    /// ID of the custom copy used for the record, if any.
    pub custom_copy_id: Option<i32>,
    /// The mod menu used in this record
    pub mod_menu: Option<String>,
    /// Any additional notes left by the submitter.
    pub user_notes: Option<String>,
    /// Notes given by the reviewer when reviewing the record.
    pub reviewer_notes: Option<String>,
    /// [MOD ONLY] Private notes given by the reviewer when reviewing the record.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub private_reviewer_notes: Option<String>,
    /// [MOD ONLY] User who reviewed the record.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reviewer: Option<BaseUser>,
    /// Whether this was reviewed through claiming a queue record or not (Unknown if null)
    pub reviewed_via_claim: Option<bool>,
    /// Whether or not this submission has been locked by a staff member
    pub locked: Option<bool>,
}

#[derive(Serialize, Deserialize, ToSchema)]
pub struct SubmissionHistoryOptions {
    is_record_id: Option<bool>,
}

impl From<(SubmissionHistory, Option<BaseUser>)> for SubmissionHistoryResolved {
    fn from((history, user): (SubmissionHistory, Option<BaseUser>)) -> Self {
        Self {
            id: history.id,
            submission_id: history.submission_id,
            status: history.status,
            reviewer_notes: history.reviewer_notes,
            private_reviewer_notes: history.private_reviewer_notes,
            reviewer: user,
            reviewed_via_claim: history.reviewed_via_claim,
            user_notes: history.user_notes,
            timestamp: history.timestamp,
            video_url: history.video_url,
            completion_time: history.completion_time,
            raw_url: history.raw_url,
            mobile: history.mobile,
            custom_copy_id: history.custom_copy_id,
            mod_menu: history.mod_menu,
            locked: history.locked,
        }
    }
}

impl SubmissionHistoryResolved {
    pub fn by_submission_id(
        conn: &mut DbConnection,
        list: List,
        id: Uuid,
        authenticated: &Authenticated,
    ) -> Result<Vec<SubmissionHistoryResolved>, ApiError> {
        let mut history_entries: Vec<SubmissionHistoryResolved> = submission_history::table
            .filter(submission_history::list_id.eq(list))
            .left_join(users::table)
            .into_boxed::<Pg>()
            .select((
                SubmissionHistory::as_select(),
                (users::id, users::username, users::global_name).nullable(),
            ))
            .order(submission_history::timestamp.desc())
            .filter(submission_history::submission_id.eq(id))
            .load::<(SubmissionHistory, Option<BaseUser>)>(conn)?
            .into_iter()
            .map(SubmissionHistoryResolved::from)
            .collect();

        let visibility = ReviewerVisibility::new(conn, authenticated)?;

        for history in &mut history_entries {
            visibility
                .should_hide_reviewer(
                    history
                        .reviewer
                        .as_ref()
                        .map(|reviewer| reviewer.id)
                        .as_ref(),
                )
                .apply_base(&mut history.reviewer, &mut history.private_reviewer_notes);
        }

        Ok(history_entries)
    }
}
