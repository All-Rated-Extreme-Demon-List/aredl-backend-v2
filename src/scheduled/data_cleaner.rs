use crate::{
    app_data::db::DbAppState,
    audit::AuditLogEntry,
    error_handler::{ApiError, StartupError},
    list::submissions::SubmissionStatus,
    notifications::WebsocketNotification,
    scheduled::{sleep_until_next, startup_schedule},
    schema::{notifications, shifts, submissions, user_bans, users},
    shifts::{Shift, ShiftStatus},
    users::{bans::UserBan, User},
};
use chrono::Utc;
use diesel::prelude::*;
use serde::Serialize;
use std::{sync::Arc, time::Duration};
use tokio::{sync::broadcast, task};
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Serialize, ToSchema)]
pub struct CleanupResult {
    pub deleted_notifications: usize,
    pub released_claimed_submissions: usize,
    pub expired_shifts: usize,
    pub expired_bans: usize,
}

pub async fn start_data_cleaner(
    db: Arc<DbAppState>,
    notify_tx: broadcast::Sender<WebsocketNotification>,
) -> Result<(), StartupError> {
    let schedule = startup_schedule("DATA_CLEANER_SCHEDULE")?;

    task::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_secs(10)).await;
            if let Err(error) = cleanup(db.clone(), notify_tx.clone()).await {
                tracing::error!("Failed to clean data: {error}");
            }
            sleep_until_next(&schedule).await;
        }
    });
    Ok(())
}

pub async fn cleanup(
    db: Arc<DbAppState>,
    notify_tx: broadcast::Sender<WebsocketNotification>,
) -> Result<CleanupResult, ApiError> {
    let (deleted_notifications, released_claimed_submissions, expired_shifts, expired_bans) = db
        .run(move |conn| {
            let now = Utc::now();

            conn.transaction::<_, ApiError, _>(|conn| {
                let deleted = diesel::delete(
                    notifications::table
                        .filter(notifications::created_at.lt(now - chrono::Duration::days(30))),
                )
                .execute(conn)?;

                let released = diesel::update(
                    submissions::table
                        .filter(submissions::status.eq(SubmissionStatus::Claimed))
                        .filter(submissions::updated_at.lt(now - chrono::Duration::minutes(120))),
                )
                .set((
                    submissions::status.eq(SubmissionStatus::Pending),
                    submissions::reviewer_id.eq(None::<Uuid>),
                    submissions::claimed_via_queue.eq(false),
                ))
                .execute(conn)?;

                let shifts_to_expire = shifts::table
                    .filter(shifts::status.eq(ShiftStatus::Running))
                    .filter(shifts::end_at.lt(now))
                    .for_update()
                    .select(Shift::as_select())
                    .load::<Shift>(conn)?
                    .into_iter()
                    .map(|shift| (shift.id, shift))
                    .collect::<std::collections::HashMap<_, _>>();
                let expired = diesel::update(
                    shifts::table.filter(shifts::id.eq_any(shifts_to_expire.keys().copied())),
                )
                .set((
                    shifts::status.eq(ShiftStatus::Expired),
                    shifts::updated_at.eq(now),
                ))
                .returning(Shift::as_select())
                .get_results::<Shift>(conn)?;
                for after in &expired {
                    if let Some(before) = shifts_to_expire.get(&after.id) {
                        AuditLogEntry::log_update(conn, None, before, after)?;
                    }
                }
                let bans_to_expire = user_bans::table
                    .filter(user_bans::ended_at.is_null())
                    .filter(user_bans::expires_at.le(now))
                    .order(user_bans::user_id)
                    .for_update()
                    .select(UserBan::as_select())
                    .load::<UserBan>(conn)?
                    .into_iter()
                    .map(|ban| (ban.id, ban))
                    .collect::<std::collections::HashMap<_, _>>();

                let expired_bans = diesel::update(
                    user_bans::table.filter(user_bans::id.eq_any(bans_to_expire.keys().copied())),
                )
                .set(user_bans::ended_at.eq(user_bans::expires_at))
                .returning(UserBan::as_select())
                .get_results::<UserBan>(conn)?;
                for after_ban in &expired_bans {
                    if let Some(before_ban) = bans_to_expire.get(&after_ban.id) {
                        AuditLogEntry::log_update(conn, None, before_ban, after_ban)?;
                    }

                    let before_user = User::find(conn, after_ban.user_id)?;
                    // restore the user's selected account status (unranked etc) from before the ban
                    let restored_user = diesel::update(
                        users::table
                            .find(after_ban.user_id)
                            .filter(users::account_status.eq(after_ban.account_status)),
                    )
                    .set(users::account_status.eq(users::preferred_account_status))
                    .returning(User::as_select())
                    .get_result::<User>(conn)
                    .optional()?;
                    if let Some(restored_user) = restored_user {
                        AuditLogEntry::log_update(conn, None, &before_user, &restored_user)?;
                    }
                }
                Ok((deleted, released, expired, expired_bans.len()))
            })
        })
        .await?;

    WebsocketNotification::send(&notify_tx, "SHIFTS_MISSED", &expired_shifts);

    Ok(CleanupResult {
        deleted_notifications,
        released_claimed_submissions,
        expired_shifts: expired_shifts.len(),
        expired_bans,
    })
}
