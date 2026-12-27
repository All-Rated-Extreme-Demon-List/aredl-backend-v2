use crate::list::List;
use crate::{
    app_data::db::DbConnection,
    audit::AuditLogEntry,
    auth::{Authenticated, Permission},
    error_handler::ApiError,
    list::levels::LevelStatus,
    list::submissions::{Submission, SubmissionStatus, settings::SubmissionSettings},
    notifications::WebsocketNotification,
    providers::ProvidersAppState,
    schema::{levels, shifts, submissions, users},
    shifts::{Shift, ShiftStatus},
    users::{
        AccountStatus,
        me::notifications::{Notification, NotificationType},
    },
};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use serde_with::rust::double_option;
use tokio::sync::broadcast;
use utoipa::ToSchema;
use uuid::Uuid;

use diesel::prelude::*;
#[derive(Serialize, Deserialize, Debug, AsChangeset, Default, ToSchema, Clone, PartialEq)]
#[diesel(table_name=submissions, check_for_backend(Pg))]
pub struct SubmissionPatchUser {
    /// Whether the record was completed on mobile or not.
    pub mobile: Option<bool>,
    /// ID of the custom copy used for the record, if any.
    #[serde(default, with = "double_option")]
    pub custom_copy_id: Option<Option<i32>>,
    /// Completion video URL.
    ///
    /// The provider is enforced and the URL is stored in a standardized canonical form.
    /// See [Allowed video URL types](#allowed-video-url-types).
    pub video_url: Option<String>,
    /// Completion time in milliseconds. Only present for platformer submissions.
    #[serde(default, with = "double_option")]
    pub completion_time: Option<Option<i64>>,
    /// Raw footage URL (optional).
    ///
    /// Only requires a valid URL (the site is not enforced). If the URL matches a recognized provider
    /// it is standardized, otherwise it is stored as-is.
    /// See [Allowed video URL types](#allowed-video-url-types).
    #[serde(default, with = "double_option")]
    pub raw_url: Option<Option<String>>,
    /// The mod menu used in this record
    pub mod_menu: Option<String>,
    /// Any additional notes left by the submitter.
    #[serde(default, with = "double_option")]
    pub user_notes: Option<Option<String>>,
}

#[derive(Serialize, Deserialize, Debug, AsChangeset, Default, ToSchema, Clone, PartialEq)]
#[diesel(table_name=submissions, check_for_backend(Pg))]
pub struct SubmissionPatchMod {
    /// Whether the record was completed on mobile or not.
    pub mobile: Option<bool>,
    /// ID of the custom copy used for the record, if any.
    #[serde(default, with = "double_option")]
    pub custom_copy_id: Option<Option<i32>>,
    /// Completion video URL.
    ///
    /// The provider is enforced and the URL is stored in a standardized canonical form.
    /// See [Allowed video URL types](#allowed-video-url-types).
    pub video_url: Option<String>,
    /// Completion time in milliseconds. Only present for platformer submissions.
    #[serde(default, with = "double_option")]
    pub completion_time: Option<Option<i64>>,
    /// Raw footage URL (optional).
    ///
    /// Only requires a valid URL (the site is not enforced). If the URL matches a recognized provider
    /// it is standardized, otherwise it is stored as-is.
    /// See [Allowed video URL types](#allowed-video-url-types).
    #[serde(default, with = "double_option")]
    pub raw_url: Option<Option<String>>,
    /// The mod menu used in this record
    pub mod_menu: Option<String>,
    /// Any additional notes left by the submitter.
    #[serde(default, with = "double_option")]
    pub user_notes: Option<Option<String>>,
    /// [MOD ONLY] The status of the submission
    pub status: Option<SubmissionStatus>,
    /// [MOD ONLY] Whether the record was submitted as a priority record.
    pub priority: Option<bool>,
    /// [MOD ONLY] Notes given by the reviewer when reviewing the record.
    #[serde(default, with = "double_option")]
    pub reviewer_notes: Option<Option<String>>,
    /// [MOD ONLY] Private notes given by the reviewer when reviewing the record.
    #[serde(default, with = "double_option")]
    pub private_reviewer_notes: Option<Option<String>>,
    /// [MOD ONLY] Whether or not this submission should be locked
    pub locked: Option<bool>,
}

impl From<SubmissionPatchMod> for SubmissionPatchUser {
    fn from(mod_patch: SubmissionPatchMod) -> Self {
        SubmissionPatchUser {
            mobile: mod_patch.mobile,
            custom_copy_id: mod_patch.custom_copy_id,
            video_url: mod_patch.video_url,
            completion_time: mod_patch.completion_time,
            raw_url: mod_patch.raw_url,
            mod_menu: mod_patch.mod_menu,
            user_notes: mod_patch.user_notes,
        }
    }
}

impl Submission {
    pub fn update_user_shift(
        conn: &mut DbConnection,
        user_id: Uuid,
        list: List,
        old_status: &SubmissionStatus,
        new_status: &SubmissionStatus,
    ) -> Result<Option<Shift>, ApiError> {
        let from_ok = matches!(
            old_status,
            SubmissionStatus::Pending
                | SubmissionStatus::Claimed
                | SubmissionStatus::UnderConsideration
                | SubmissionStatus::UnderReview
                | SubmissionStatus::CopyReview
        );
        let to_ok = matches!(
            new_status,
            SubmissionStatus::Accepted
                | SubmissionStatus::Denied
                | SubmissionStatus::UnderConsideration
        );
        if from_ok && to_ok && old_status != new_status {
            let now = Utc::now();

            let running_shift = shifts::table
                .filter(shifts::user_id.eq(user_id))
                .filter(shifts::list_id.eq(list))
                .filter(shifts::status.eq(ShiftStatus::Running))
                .filter(shifts::start_at.le(now))
                .filter(shifts::end_at.gt(now))
                .order(shifts::end_at.asc())
                .for_update()
                .select(Shift::as_select())
                .first::<Shift>(conn)
                .optional()?;

            if let Some(before) = running_shift {
                let updated_shift = diesel::update(shifts::table.filter(shifts::id.eq(before.id)))
                    .set((
                        shifts::completed_count.eq(shifts::completed_count + 1),
                        shifts::updated_at.eq(now),
                    ))
                    .returning(Shift::as_select())
                    .get_result::<Shift>(conn)?;

                if updated_shift.completed_count >= updated_shift.target_count {
                    let completed_shift =
                        diesel::update(shifts::table.filter(shifts::id.eq(before.id)))
                            .set(shifts::status.eq(ShiftStatus::Completed))
                            .returning(Shift::as_select())
                            .get_result::<Shift>(conn)?;
                    AuditLogEntry::log_update(conn, None, &before, &completed_shift)?;
                    return Ok(Some(completed_shift));
                }
            }
        }
        Ok(None)
    }
}

impl SubmissionPatchUser {
    pub fn patch(
        mut patch: Self,
        id: Uuid,
        conn: &mut DbConnection,
        list: List,
        authenticated: &Authenticated,
        providers: &ProvidersAppState,
    ) -> Result<Submission, ApiError> {
        let user = authenticated.user_id;

        if let Some(completion_time) = patch.completion_time {
            Submission::validate_completion_time(list, completion_time)?;
        }

        if patch == Self::default() {
            return Err(ApiError::BadRequest("No changes were provided!"));
        }

        if let Some(video_url) = patch.video_url.as_ref() {
            patch.video_url = Some(providers.validate_completion_video_url(video_url).map_err(
                |mut e| {
                    e.error_message = format!("Invalid completion video URL: {}", e.error_message);
                    e
                },
            )?);
        }

        if let Some(Some(raw_url)) = patch.raw_url.as_ref() {
            patch.raw_url = Some(Some(providers.validate_raw_footage_url(raw_url).map_err(
                |mut e| {
                    e.error_message = format!("Invalid raw footage URL: {}", e.error_message);
                    e
                },
            )?));
        }

        let submitter_status = users::table
            .filter(users::id.eq(user))
            .select(users::account_status)
            .first::<AccountStatus>(conn)?;

        if submitter_status >= AccountStatus::ListBanned {
            return Err(ApiError::Forbidden(
                "You have been banned from submitting records.",
            ));
        }

        let old_submission: Submission = submissions::table
            .filter(submissions::list_id.eq(list))
            .filter(submissions::id.eq(id))
            .select(Submission::as_select())
            .first::<Submission>(conn)?;

        if old_submission.submitted_by != user {
            return Err(ApiError::Forbidden(
                "You can only edit your own submissions.",
            ));
        }

        if old_submission.locked {
            return Err(ApiError::Forbidden(
                "This submission has been locked and cannot be edited",
            ));
        }

        match old_submission.status {
            SubmissionStatus::Claimed
            | SubmissionStatus::UnderConsideration
            | SubmissionStatus::UnderReview
            | SubmissionStatus::CopyReview => {
                return Err(ApiError::Conflict(
                    "This submission is currently being reviewed and cannot be edited.",
                ));
            }
            SubmissionStatus::Pending | SubmissionStatus::Denied | SubmissionStatus::Accepted => {}
        }

        if !SubmissionSettings::is_enabled(conn, list)?
            && old_submission.status != SubmissionStatus::Pending
        {
            return Err(ApiError::BadRequest(
                "Submissions are currently closed. You can only edit pending submissions.",
            ));
        }

        let (level_status, level_position, level_requires_raw_footage) = levels::table
            .filter(levels::list_id.eq(list))
            .filter(levels::id.eq(old_submission.level_id))
            .select((
                levels::status,
                levels::position,
                levels::requires_raw_footage,
            ))
            .first::<(LevelStatus, Option<i32>, bool)>(conn)?;

        Submission::validate_required_raw_footage(
            list,
            &level_status,
            level_position,
            level_requires_raw_footage,
            patch
                .raw_url
                .as_ref()
                .unwrap_or(&old_submission.raw_url)
                .is_some(),
        )?;

        match level_status {
            LevelStatus::Removed => {
                return Err(ApiError::Gone("This level has been removed from the list."));
            }
            LevelStatus::MainList | LevelStatus::Legacy | LevelStatus::Pending => {}
        }

        let result = diesel::update(submissions::table)
            .filter(submissions::list_id.eq(list))
            .filter(submissions::id.eq(id))
            .filter(submissions::submitted_by.eq(user))
            .set((
                patch,
                submissions::status.eq(SubmissionStatus::Pending),
                submissions::reviewer_id.eq::<Option<Uuid>>(None),
                submissions::claimed_via_queue.eq(false),
                submissions::reviewer_notes.eq::<Option<String>>(None),
            ))
            .returning(Submission::as_select())
            .get_result::<Submission>(conn)?;

        Ok(result)
    }
}

impl SubmissionPatchMod {
    pub fn patch(
        mut patch: Self,
        id: Uuid,
        conn: &mut DbConnection,
        list: List,
        authenticated: &Authenticated,
        notify_tx: &broadcast::Sender<WebsocketNotification>,
        providers: &ProvidersAppState,
    ) -> Result<Submission, ApiError> {
        if let Some(completion_time) = patch.completion_time {
            Submission::validate_completion_time(list, completion_time)?;
        }

        if patch == Self::default() {
            return Err(ApiError::BadRequest("No changes were provided!"));
        }

        if let Some(video_url) = patch.video_url.as_ref() {
            // for reviewers, only validate that the URL is valid like for raw footage, provider isn't enforced
            patch.video_url = Some(providers.validate_raw_footage_url(video_url).map_err(
                |mut e| {
                    e.error_message = format!("Invalid completion video URL: {}", e.error_message);
                    e
                },
            )?);
        }

        if let Some(Some(raw_url)) = patch.raw_url.as_ref() {
            patch.raw_url = Some(Some(providers.validate_raw_footage_url(raw_url).map_err(
                |mut e| {
                    e.error_message = format!("Invalid raw footage URL: {}", e.error_message);
                    e
                },
            )?));
        }

        let (result, websocket_type, completed_shift) = conn.transaction(
            |connection| -> Result<(Submission, Option<&'static str>, Option<Shift>), ApiError> {
                let old_submission = submissions::table
                    .filter(submissions::list_id.eq(list))
                    .filter(submissions::id.eq(id))
                    .select(Submission::as_select())
                    .for_update()
                    .first::<Submission>(connection)?;

                if old_submission.submitted_by == authenticated.user_id {
                    let updated = SubmissionPatchUser::patch(
                        patch.into(),
                        id,
                        connection,
                        list,
                        authenticated,
                        providers,
                    )?;
                    return Ok((updated, None, None));
                }

                let can_edit_non_self_claimed = authenticated.has_permission(
                    connection,
                    Permission::SubmissionEditNonSelfClaimed,
                )?;
                let can_edit_with_raw_footage = authenticated.has_permission(
                    connection,
                    Permission::SubmissionEditWithRawFootage,
                )?;
                let is_assigned_reviewer = old_submission.reviewer_id == Some(authenticated.user_id);

                if !can_edit_non_self_claimed
                    && (old_submission.status != SubmissionStatus::Claimed || !is_assigned_reviewer)
                    || (!can_edit_with_raw_footage && old_submission.raw_url.is_some())
                {
                    return Err(ApiError::Forbidden(
                        "You do not have permission to edit this submission.",
                    ));
                }

                let old_status = old_submission.status;
                let new_status = patch.status.clone().unwrap_or_else(|| old_status.clone());

                let clear_claim = !is_assigned_reviewer
                    || matches!(
                        new_status,
                        SubmissionStatus::Pending | SubmissionStatus::Accepted | SubmissionStatus::Denied
                    );

                let updated = diesel::update(submissions::table)
                    .filter(submissions::list_id.eq(list))
                    .filter(submissions::id.eq(id))
                    .set((
                        patch,
                        submissions::reviewer_id.eq(Some(authenticated.user_id)),
                        clear_claim.then_some(submissions::claimed_via_queue.eq(false)),
                    ))
                    .returning(Submission::as_select())
                    .get_result::<Submission>(connection)?;

                // Side effects when status changes to reviewed state

                if (new_status == SubmissionStatus::Accepted
                    || new_status == SubmissionStatus::Denied
                    || new_status == SubmissionStatus::UnderConsideration)
                    && old_status != new_status
                {
                    // Send user notification
                    let level_name = levels::table
            .filter(levels::list_id.eq(list))
                        .filter(levels::id.eq(updated.level_id))
                        .select(levels::name)
                        .first::<String>(connection)?;

                    let (notif_type, message) = match new_status {
                        SubmissionStatus::Accepted => (
                            NotificationType::Success,
                            format!("Your submission for {level_name:?} has been accepted!"),
                        ),
                        SubmissionStatus::Denied => (
                            NotificationType::Failure,
                            format!("Your submission for {level_name:?} has been denied."),
                        ),
                        SubmissionStatus::UnderConsideration => (
                            NotificationType::Info,
                            format!("Your submission for {level_name:?} has been put under consideration."),
                        ),
                        SubmissionStatus::Pending
                        | SubmissionStatus::Claimed
                        | SubmissionStatus::UnderReview
                        | SubmissionStatus::CopyReview => {
                            return Err(ApiError::InternalServerError(
                                "Unexpected submission status while creating notification",
                            ));
                        }
                    };

                    Notification::create(connection, updated.submitted_by, message, notif_type)?;

                    if new_status == SubmissionStatus::Accepted {
                        Notification::clan_submission_accepted(
                            connection,
                            list,
                            updated.submitted_by,
                            updated.level_id,
                            &level_name,
                        )?;
                    }
                }

                let websocket_type = (old_status != new_status)
                    .then_some(&new_status)
                    .and_then(SubmissionStatus::websocket_type);

                let completed_shift = Submission::update_user_shift(
                    connection,
                    authenticated.user_id,
                    list,
                    &old_status,
                    &new_status,
                )?;

                Ok((updated, websocket_type, completed_shift))
            },
        )?;

        if let Some(notification_type) = websocket_type {
            WebsocketNotification::send(notify_tx, notification_type, &result);
        }
        if let Some(completed_shift) = completed_shift {
            WebsocketNotification::send(notify_tx, "SHIFT_COMPLETED", &completed_shift);
        }

        Ok(result)
    }
}
