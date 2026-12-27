use crate::list::List;
use crate::list::levels::LevelStatus;
use crate::{
    app_data::db::DbConnection,
    auth::{Authenticated, Permission},
    error_handler::ApiError,
    list::levels::ExtendedBaseLevel,
    schema::{levels, submissions, users},
    users::ExtendedBaseUser,
};
use chrono::{DateTime, Utc};
use diesel::{BoxableExpression, Selectable, pg::Pg, sql_types::Bool};
use diesel_derive_enum::DbEnum;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use super::settings::SubmissionSettings;

use diesel::prelude::*;
#[derive(Debug, Serialize, Deserialize, ToSchema, DbEnum, Clone, PartialEq, Default)]
#[ExistingTypePath = "crate::schema::sql_types::SubmissionStatus"]
#[DbValueStyle = "PascalCase"]
pub enum SubmissionStatus {
    #[default]
    Pending,
    Claimed,
    UnderConsideration,
    Denied,
    Accepted,
    UnderReview,
    CopyReview,
}

impl SubmissionStatus {
    pub fn websocket_type(&self) -> Option<&'static str> {
        match self {
            SubmissionStatus::Accepted => Some("SUBMISSION_ACCEPTED"),
            SubmissionStatus::Denied => Some("SUBMISSION_DENIED"),
            SubmissionStatus::UnderConsideration => Some("SUBMISSION_UNDER_CONSIDERATION"),
            SubmissionStatus::UnderReview => Some("SUBMISSION_UNDER_REVIEW"),
            SubmissionStatus::CopyReview => Some("SUBMISSION_COPY_REVIEW"),
            SubmissionStatus::Claimed | SubmissionStatus::Pending => None,
        }
    }
}

#[derive(Serialize, Deserialize, Queryable, Insertable, Selectable, Debug, ToSchema, Clone)]
#[diesel(table_name = submissions, check_for_backend(Pg))]
pub struct Submission {
    /// Internal UUID of the submission.
    pub id: Uuid,
    /// UUID of the level this record is on.)
    pub level_id: Uuid,
    /// Internal UUID of the submitter.
    pub submitted_by: Uuid,
    /// Whether the record was completed on mobile or not.
    pub mobile: bool,
    /// ID of the custom copy used for the record, if any.
    pub custom_copy_id: Option<i32>,
    /// Completion video URL.
    ///
    /// The provider is enforced and the URL is stored in a standardized canonical form.
    /// See [Allowed video URL types](#allowed-video-url-types).
    pub video_url: String,
    /// Completion time in milliseconds. Only present for platformer submissions.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub completion_time: Option<i64>,
    /// Raw footage URL (optional).
    ///
    /// Only requires a valid URL (the site is not enforced). If the URL matches a recognized provider
    /// it is standardized, otherwise it is stored as-is.
    /// See [Allowed video URL types](#allowed-video-url-types).
    pub raw_url: Option<String>,
    /// The mod menu used in this record
    pub mod_menu: Option<String>,
    /// The status of this submission
    pub status: SubmissionStatus,
    /// Internal UUID of the user who reviewed the record.
    pub reviewer_id: Option<Uuid>,
    /// Whether the record was submitted as a priority record.
    pub priority: bool,
    /// Timestamp used to order priority submissions in the prio queue.
    pub priority_at: DateTime<Utc>,
    /// Notes given by the reviewer when reviewing the record.
    pub reviewer_notes: Option<String>,
    /// Any additional notes left by the submitter.
    pub user_notes: Option<String>,
    /// Private notes given by the reviewer when reviewing the record.
    pub private_reviewer_notes: Option<String>,
    /// Whether or not this submission has been locked by a staff member
    pub locked: bool,
    /// Timestamp of when the submission was created.
    pub created_at: DateTime<Utc>,
    /// Timestamp of when the submission was last updated.
    pub updated_at: DateTime<Utc>,
}

#[derive(Serialize, Deserialize, ToSchema)]
pub struct SubmissionResolved {
    /// Internal UUID of the submission.
    pub id: Uuid,
    /// The level this submission is for
    pub level: ExtendedBaseLevel,
    /// User who submitted this completion.
    pub submitted_by: ExtendedBaseUser,
    /// Whether the record was completed on mobile or not.
    pub mobile: bool,
    /// ID of the custom copy used for the record, if any.
    pub custom_copy_id: Option<i32>,
    /// Completion video URL.
    ///
    /// The provider is enforced and the URL is stored in a standardized canonical form.
    /// See [Allowed video URL types](#allowed-video-url-types).
    pub video_url: String,
    /// Completion time in milliseconds. Only present for platformer submissions.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub completion_time: Option<i64>,
    /// Raw footage URL (optional).
    ///
    /// Only requires a valid URL (the site is not enforced). If the URL matches a recognized provider
    /// it is standardized, otherwise it is stored as-is.
    /// See [Allowed video URL types](#allowed-video-url-types).
    pub raw_url: Option<String>,
    /// The mod menu used in this record
    pub mod_menu: Option<String>,
    /// The status of this submission
    pub status: SubmissionStatus,
    /// [MOD ONLY] User who reviewed the record.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reviewer: Option<ExtendedBaseUser>,
    /// [MOD ONLY] Private notes given by the reviewer when reviewing the record.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub private_reviewer_notes: Option<String>,
    /// Whether the record was submitted as a priority record.
    pub priority: bool,
    /// Timestamp used to order priority submissions in the prio queue.
    pub priority_at: DateTime<Utc>,
    /// Notes given by the reviewer when reviewing the record.
    pub reviewer_notes: Option<String>,
    /// Any additional notes left by the submitter.
    pub user_notes: Option<String>,
    /// Whether or not this submission has been locked by a staff member
    pub locked: bool,
    /// Timestamp of when the submission was created.
    pub created_at: DateTime<Utc>,
    /// Timestamp of when the submission was last updated.
    pub updated_at: DateTime<Utc>,
}

#[derive(Serialize, Deserialize, ToSchema)]
pub struct SubmissionPage {
    data: Vec<Submission>,
}

pub type SubmissionFilter = Box<dyn BoxableExpression<submissions::table, Pg, SqlType = Bool>>;

impl Submission {
    pub fn find_video_duplicates(
        conn: &mut DbConnection,
        list: List,
        submission_id: Uuid,
    ) -> Result<Vec<SubmissionResolved>, ApiError> {
        let (video_url, submitted_by): (String, Uuid) = submissions::table
            .filter(submissions::list_id.eq(list))
            .filter(submissions::id.eq(submission_id))
            .select((submissions::video_url, submissions::submitted_by))
            .first(conn)?;

        let duplicates: Vec<SubmissionResolved> = submissions::table
            .filter(submissions::list_id.eq(list))
            .filter(submissions::video_url.eq(video_url))
            .filter(submissions::submitted_by.ne(submitted_by))
            .inner_join(levels::table)
            .inner_join(users::table)
            .order((submissions::created_at.desc(), submissions::id.asc()))
            .select((
                Submission::as_select(),
                ExtendedBaseLevel::as_select(),
                ExtendedBaseUser::as_select(),
            ))
            .load::<(Submission, ExtendedBaseLevel, ExtendedBaseUser)>(conn)?
            .into_iter()
            .map(|(submission, level, user)| {
                SubmissionResolved::from((submission, level, user, None))
            })
            .collect();

        Ok(duplicates)
    }

    // filters for submissions that can be claimed by the current reviewer
    fn claimable_filter(
        reviewer_id: Uuid,
        use_full_queue: bool,
        priority: bool,
    ) -> SubmissionFilter {
        Box::new(
            submissions::submitted_by
                // prevent reviewers from claiming their own submissions
                .ne(reviewer_id)
                .and(submissions::priority.eq(priority))
                .and(Self::queue_filter(use_full_queue)),
        )
    }

    // Picks the next submission (if any) in the queue/prio queue, depending on the reviewer's permissions
    fn find_next_claimable_id(
        conn: &mut DbConnection,
        list: List,
        reviewer_id: Uuid,
        use_full_queue: bool,
        priority: bool,
    ) -> Result<Option<Uuid>, ApiError> {
        let query = submissions::table
            .filter(submissions::list_id.eq(list))
            .filter(Self::claimable_filter(
                reviewer_id,
                use_full_queue,
                priority,
            ))
            .for_update()
            .skip_locked()
            .select(submissions::id);

        // for the priority queue, order by `priority_at`, which is the date at which the submission was set to priority
        // (i.e. either when they got AREDL+ if the submission already existed, or the same as `created_at`
        // if they already had it when they submitted)

        let next_id = if priority {
            query
                .order(submissions::priority_at.asc())
                .first(conn)
                .optional()?
        } else {
            query
                .order(submissions::created_at.asc())
                .first(conn)
                .optional()?
        };

        Ok(next_id)
    }

    // Picks and claims the next submission in the queue based on claim settings.
    pub fn claim_next(
        conn: &mut DbConnection,
        list: List,
        authenticated: &Authenticated,
    ) -> Result<Option<SubmissionResolved>, ApiError> {
        conn.transaction(|conn| -> Result<Option<SubmissionResolved>, ApiError> {
            let can_claim_raw_footage =
                authenticated.has_permission(conn, Permission::SubmissionEditWithRawFootage)?;

            let claim_settings = SubmissionSettings::get(conn, list)?;
            let use_full_queue = can_claim_raw_footage
                && rand::random_range(0..100) < claim_settings.full_queue_percentage;
            let priority = rand::random_range(0..100) < claim_settings.priority_percentage;

            let mut next_id = None;
            for priority in [priority, !priority] {
                next_id = Self::find_next_claimable_id(
                    conn,
                    list,
                    authenticated.user_id,
                    use_full_queue,
                    priority,
                )?;

                // if picking in the non-raw queue and it's empty, try again in the raw one if possible
                if next_id.is_none() && can_claim_raw_footage && !use_full_queue {
                    next_id = Self::find_next_claimable_id(
                        conn,
                        list,
                        authenticated.user_id,
                        true,
                        priority,
                    )?;
                }
                if next_id.is_some() {
                    break;
                }
            }
            let Some(next_id) = next_id else {
                return Ok(None);
            };

            diesel::update(submissions::table.filter(submissions::id.eq(next_id)))
                .set((
                    submissions::status.eq(SubmissionStatus::Claimed),
                    submissions::reviewer_id.eq(authenticated.user_id),
                    submissions::claimed_via_queue.eq(true),
                    submissions::updated_at.eq(chrono::Utc::now()),
                ))
                .execute(conn)?;

            let resolved = SubmissionResolved::find_one(conn, list, next_id, authenticated)?;

            Ok(Some(resolved))
        })
    }

    pub fn delete(
        conn: &mut DbConnection,
        list: List,
        submission_id: Uuid,
        authenticated: &Authenticated,
    ) -> Result<(), ApiError> {
        conn.transaction(|connection| -> Result<(), ApiError> {
            let mut query = diesel::delete(submissions::table)
                .filter(submissions::list_id.eq(list))
                .filter(submissions::id.eq(submission_id))
                .into_boxed();

            if !authenticated
                .has_permission(connection, Permission::SubmissionEditNonSelfClaimed)?
            {
                query = query
                    .filter(submissions::submitted_by.eq(authenticated.user_id))
                    .filter(submissions::status.eq(SubmissionStatus::Pending));
            }

            query.execute(connection)?;

            Ok(())
        })?;
        Ok(())
    }
}

impl Submission {
    pub fn validate_completion_time(
        list: List,
        completion_time: Option<i64>,
    ) -> Result<(), ApiError> {
        match (list, completion_time) {
            (List::Classic, Some(_)) => Err(ApiError::UnprocessableEntity(
                "Classic submissions cannot have a completion time",
            )),
            (List::Platformer, None) => Err(ApiError::UnprocessableEntity(
                "Platformer submissions require a completion time",
            )),
            _ => Ok(()),
        }
    }

    pub fn validate_required_raw_footage(
        list: List,
        level_status: &LevelStatus,
        level_position: Option<i32>,
        level_requires_raw_footage: bool,
        is_raw_some: bool,
    ) -> Result<(), ApiError> {
        let raw_is_required = list == List::Platformer
            || match *level_status {
                LevelStatus::Pending => level_requires_raw_footage,
                LevelStatus::MainList => level_position.is_some_and(|position| position <= 400),
                LevelStatus::Legacy | LevelStatus::Removed => false,
            };

        if raw_is_required && !is_raw_some {
            return Err(ApiError::UnprocessableEntity(if list == List::Platformer {
                "Platformer submissions require raw footage"
            } else {
                "This level requires raw footage"
            }));
        }

        Ok(())
    }
}
