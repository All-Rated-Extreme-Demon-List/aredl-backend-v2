use crate::list::List;
use crate::{
    app_data::db::DbConnection,
    error_handler::ApiError,
    list::submissions::{Submission, SubmissionFilter, SubmissionStatus},
    schema::submissions,
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use diesel::prelude::*;
#[derive(Serialize, Deserialize, ToSchema)]
pub struct SubmissionQueue {
    /// The amount of pending/UR submissions that are not marked as priority.
    pub regular_submissions_in_queue: i64,
    /// The amount of pending submissions that are not marked as priority and do not have raw footage.
    pub regular_submissions_without_raw_in_queue: i64,
    /// The amount of pending/UR submissions that are marked as priority.
    pub priority_submissions_in_queue: i64,
    /// The amount of pending submissions that are marked as priority and do not have raw footage.
    pub priority_submissions_without_raw_in_queue: i64,
    /// The amount of submissions currently under consideration.
    pub uc_submissions: i64,
    /// The timestamp of the oldest pending submission in the queue, if any.
    pub oldest_submission: Option<DateTime<Utc>>,
}

#[derive(serde::Serialize, utoipa::ToSchema)]
pub struct QueuePositionResponse {
    /// The position of the submission in its queue (regular or priority).
    pub position: i64,
    /// Whether the submission is in the priority queue or not.
    pub priority: bool,
}

impl Submission {
    // filters out all submissions that are not in the queue
    // full queue includes submissions with raw and UR ones
    // otherwise uses the "shadow" queue with only non raw pendings
    pub fn queue_filter(use_full_queue: bool) -> SubmissionFilter {
        if use_full_queue {
            Box::new(
                submissions::status
                    .eq_any([SubmissionStatus::Pending, SubmissionStatus::UnderReview]),
            )
        } else {
            Box::new(
                submissions::status
                    .eq(SubmissionStatus::Pending)
                    .and(submissions::raw_url.is_null()),
            )
        }
    }

    // filters out all submissions that come after the target one
    fn queue_position_filter(
        target_priority: bool,
        target_created_at: DateTime<Utc>,
        target_priority_at: DateTime<Utc>,
        use_full_queue: bool,
    ) -> SubmissionFilter {
        let base_filter = Self::queue_filter(use_full_queue);

        if target_priority {
            Box::new(
                base_filter
                    .and(submissions::priority.eq(true))
                    .and(submissions::priority_at.lt(target_priority_at)),
            )
        } else {
            Box::new(
                base_filter
                    .and(submissions::priority.eq(false))
                    .and(submissions::created_at.lt(target_created_at)),
            )
        }
    }

    pub fn get_queue_position(
        conn: &mut DbConnection,
        list: List,
        submission_id: Uuid,
    ) -> Result<(i64, bool), ApiError> {
        let (
            target_priority,
            target_created_at,
            target_priority_at,
            target_has_raw_footage,
            status,
        ): (bool, DateTime<Utc>, DateTime<Utc>, bool, SubmissionStatus) = submissions::table
            .filter(submissions::list_id.eq(list))
            .filter(submissions::id.eq(submission_id))
            .filter(Self::queue_filter(true))
            .select((
                submissions::priority,
                submissions::created_at,
                submissions::priority_at,
                submissions::raw_url.is_not_null(),
                submissions::status,
            ))
            .first(conn)?;

        // Count how many pending/UR submissions come before this one
        let position = submissions::table
            .filter(submissions::list_id.eq(list))
            .filter(Self::queue_position_filter(
                target_priority,
                target_created_at,
                target_priority_at,
                target_has_raw_footage || status == SubmissionStatus::UnderReview,
            ))
            .count()
            .get_result::<i64>(conn)?
            + 1;

        Ok((position, target_priority))
    }
}

impl SubmissionQueue {
    pub fn get_queue(conn: &mut DbConnection, list: List) -> Result<Self, ApiError> {
        let regular_submissions_in_queue = submissions::table
            .filter(submissions::list_id.eq(list))
            .filter(submissions::priority.eq(false))
            .filter(Submission::queue_filter(true))
            .count()
            .get_result::<i64>(conn)?;

        let regular_submissions_without_raw_in_queue = submissions::table
            .filter(submissions::list_id.eq(list))
            .filter(submissions::priority.eq(false))
            .filter(Submission::queue_filter(false))
            .count()
            .get_result::<i64>(conn)?;

        let priority_submissions_in_queue = submissions::table
            .filter(submissions::list_id.eq(list))
            .filter(submissions::priority.eq(true))
            .filter(Submission::queue_filter(true))
            .count()
            .get_result::<i64>(conn)?;

        let priority_submissions_without_raw_in_queue = submissions::table
            .filter(submissions::list_id.eq(list))
            .filter(submissions::priority.eq(true))
            .filter(Submission::queue_filter(false))
            .count()
            .get_result::<i64>(conn)?;

        let uc_submissions = submissions::table
            .filter(submissions::list_id.eq(list))
            .filter(submissions::status.eq(SubmissionStatus::UnderConsideration))
            .count()
            .get_result::<i64>(conn)?;

        let oldest_submission = submissions::table
            .filter(submissions::list_id.eq(list))
            .filter(Submission::queue_filter(true))
            .select(submissions::updated_at)
            .order(submissions::updated_at.asc())
            .first::<DateTime<Utc>>(conn)
            .optional()?;

        Ok(Self {
            regular_submissions_in_queue,
            regular_submissions_without_raw_in_queue,
            priority_submissions_in_queue,
            priority_submissions_without_raw_in_queue,
            uc_submissions,
            oldest_submission,
        })
    }
}
