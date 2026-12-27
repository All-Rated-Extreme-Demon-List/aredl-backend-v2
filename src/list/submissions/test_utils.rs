#[cfg(test)]
use {
    crate::{
        app_data::db::DbAppState,
        list::{
            levels::test_utils::create_test_level,
            submissions::{
                Submission, SubmissionStatus,
                history::SubmissionHistory,
                settings::{SubmissionSettings, SubmissionSettingsUpdate},
            },
        },
        schema::{submission_history, submissions},
        users::test_utils::create_test_user,
    },
    chrono::{DateTime, Utc},
    diesel::prelude::*,
    std::sync::Arc,
    uuid::Uuid,
};

#[cfg(test)]
pub async fn create_test_submission_with_user(level_id: Uuid, db: &Arc<DbAppState>) -> Uuid {
    let (user_id, _) = create_test_user(db, None).await;
    create_test_submission(level_id, user_id, db).await
}

#[cfg(test)]
pub async fn create_test_submission(level_id: Uuid, user_id: Uuid, db: &Arc<DbAppState>) -> Uuid {
    create_test_submission_for_list(level_id, user_id, db, crate::list::List::Classic).await
}

#[cfg(test)]
pub async fn create_test_submission_for_list(
    level_id: Uuid,
    user_id: Uuid,
    db: &Arc<DbAppState>,
    list: crate::list::List,
) -> Uuid {
    diesel::insert_into(submissions::table)
        .values((
            submissions::list_id.eq(list),
            submissions::completion_time
                .eq((list == crate::list::List::Platformer).then_some(1000_i64)),
            submissions::level_id.eq(level_id),
            submissions::submitted_by.eq(user_id),
            submissions::mobile.eq(false),
            submissions::video_url.eq("https://youtube.com/watch?v=xvFZjo5PgG0"),
            submissions::raw_url.eq("https://www.youtube.com/watch?v=xvFZjo5PgG0"),
            submissions::priority.eq(false),
            submissions::user_notes.eq("Test submission"),
            submissions::mod_menu.eq("Mega hack"),
        ))
        .returning(submissions::id)
        .get_result::<Uuid>(&mut db.connection().unwrap())
        .expect("Failed to create test submission!")
}

pub async fn insert_history_entry(
    submission_id: Uuid,
    reviewer_id: Option<Uuid>,
    status: SubmissionStatus,
    db: &Arc<DbAppState>,
) {
    let history = SubmissionHistory {
        id: Uuid::new_v4(),
        submission_id,
        reviewer_notes: None,
        completion_time: None,
        video_url: Some("https://video.com".to_owned()),
        raw_url: Some("https://raw.com".to_owned()),
        mobile: Some(false),
        custom_copy_id: None,
        mod_menu: Some("Mega Hack v8".to_owned()),
        status,
        timestamp: Utc::now(),
        user_notes: None,
        private_reviewer_notes: None,
        reviewer_id,
        reviewed_via_claim: None,
        locked: Some(false),
    };
    diesel::insert_into(submission_history::table)
        .values((
            submission_history::list_id.eq(crate::list::List::Classic),
            &history,
        ))
        .execute(&mut db.connection().unwrap())
        .expect("Failed to insert submission history");
}

#[cfg(test)]
pub fn set_history_timestamp(db: &Arc<DbAppState>, submission_id: Uuid, timestamp: DateTime<Utc>) {
    diesel::update(
        submission_history::table.filter(submission_history::submission_id.eq(submission_id)),
    )
    .set(submission_history::timestamp.eq(timestamp))
    .execute(&mut db.connection().unwrap())
    .unwrap();
}

#[cfg(test)]
pub fn set_test_submission_reviewer(
    db: &Arc<DbAppState>,
    submission_id: Uuid,
    reviewer_id: Option<Uuid>,
) {
    diesel::update(submissions::table.filter(submissions::id.eq(submission_id)))
        .set(submissions::reviewer_id.eq(reviewer_id))
        .execute(&mut db.connection().unwrap())
        .expect("Failed to set test aredl submission reviewer");
}

#[cfg(test)]
pub fn set_test_submission_reviewer_with_private_notes(
    db: &Arc<DbAppState>,
    submission_id: Uuid,
    reviewer_id: Option<Uuid>,
    private_reviewer_notes: Option<&str>,
) {
    diesel::update(submissions::table.filter(submissions::id.eq(submission_id)))
        .set((
            submissions::reviewer_id.eq(reviewer_id),
            submissions::private_reviewer_notes.eq(private_reviewer_notes.map(str::to_owned)),
        ))
        .execute(&mut db.connection().unwrap())
        .expect("Failed to set test aredl submission reviewer metadata");
}

#[cfg(test)]
pub fn set_test_submission_status(
    db: &Arc<DbAppState>,
    submission_id: Uuid,
    status: SubmissionStatus,
) {
    diesel::update(submissions::table.filter(submissions::id.eq(submission_id)))
        .set(submissions::status.eq(status))
        .execute(&mut db.connection().unwrap())
        .expect("Failed to set test aredl submission status");
}

#[cfg(test)]
pub fn set_test_submission_video_url(db: &Arc<DbAppState>, submission_id: Uuid, video_url: &str) {
    diesel::update(submissions::table.filter(submissions::id.eq(submission_id)))
        .set(submissions::video_url.eq(video_url))
        .execute(&mut db.connection().unwrap())
        .expect("Failed to set test submission video URL");
}

#[cfg(test)]
pub fn test_submission_priorities<const N: usize>(
    db: &Arc<DbAppState>,
    submission_ids: [Uuid; N],
) -> std::collections::HashMap<Uuid, bool> {
    submissions::table
        .filter(submissions::id.eq_any(submission_ids))
        .select((submissions::id, submissions::priority))
        .load::<(Uuid, bool)>(&mut db.connection().unwrap())
        .expect("Failed to load test aredl submission priorities")
        .into_iter()
        .collect()
}

#[cfg(test)]
pub fn set_test_submission_raw_url_status_and_reviewer(
    db: &Arc<DbAppState>,
    submission_id: Uuid,
    raw_url: Option<&str>,
    status: SubmissionStatus,
    reviewer_id: Option<Uuid>,
) {
    diesel::update(submissions::table.filter(submissions::id.eq(submission_id)))
        .set((
            submissions::raw_url.eq(raw_url.map(str::to_owned)),
            submissions::status.eq(status),
            submissions::reviewer_id.eq(reviewer_id),
        ))
        .execute(&mut db.connection().unwrap())
        .expect("Failed to set test aredl submission review state");
}

#[cfg(test)]
pub fn set_test_submission_raw_url(
    db: &Arc<DbAppState>,
    submission_id: Uuid,
    raw_url: Option<&str>,
) {
    diesel::update(submissions::table.filter(submissions::id.eq(submission_id)))
        .set(submissions::raw_url.eq(raw_url.map(str::to_owned)))
        .execute(&mut db.connection().unwrap())
        .expect("Failed to set test aredl submission raw URL");
}

#[cfg(test)]
pub fn set_test_submission_locked(db: &Arc<DbAppState>, submission_id: Uuid, locked: bool) {
    diesel::update(submissions::table.filter(submissions::id.eq(submission_id)))
        .set(submissions::locked.eq(locked))
        .execute(&mut db.connection().unwrap())
        .expect("Failed to set test aredl submission locked flag");
}

#[cfg(test)]
pub fn set_test_submissions_raw_url(
    db: &Arc<DbAppState>,
    submission_ids: Vec<Uuid>,
    raw_url: Option<&str>,
) {
    diesel::update(submissions::table.filter(submissions::id.eq_any(submission_ids)))
        .set(submissions::raw_url.eq(raw_url.map(str::to_owned)))
        .execute(&mut db.connection().unwrap())
        .expect("Failed to set test aredl submissions raw URL");
}

#[cfg(test)]
pub fn get_test_submission(db: &Arc<DbAppState>, submission_id: Uuid) -> Submission {
    get_test_submission_optional(db, submission_id).expect("Failed to fetch test aredl submission")
}

#[cfg(test)]
pub fn get_test_submission_optional(
    db: &Arc<DbAppState>,
    submission_id: Uuid,
) -> Option<Submission> {
    submissions::table
        .find(submission_id)
        .select(Submission::as_select())
        .first(&mut db.connection().unwrap())
        .optional()
        .expect("Failed to fetch test aredl submission")
}

#[cfg(test)]
pub fn latest_test_submission_history(
    db: &Arc<DbAppState>,
    submission_id: Uuid,
) -> SubmissionHistory {
    submission_history::table
        .filter(submission_history::submission_id.eq(submission_id))
        .order(submission_history::timestamp.desc())
        .select(SubmissionHistory::as_select())
        .first::<SubmissionHistory>(&mut db.connection().unwrap())
        .expect("Failed to get test aredl submission history")
}

#[cfg(test)]
pub fn test_submission_history_count(db: &Arc<DbAppState>, submission_id: Uuid) -> i64 {
    submission_history::table
        .filter(submission_history::submission_id.eq(submission_id))
        .count()
        .get_result(&mut db.connection().unwrap())
        .expect("Failed to count test aredl submission history")
}

#[cfg(test)]
pub fn set_test_submission_history_reviewer(
    db: &Arc<DbAppState>,
    submission_id: Uuid,
    reviewer_id: Option<Uuid>,
) {
    diesel::update(
        submission_history::table.filter(submission_history::submission_id.eq(submission_id)),
    )
    .set(submission_history::reviewer_id.eq(reviewer_id))
    .execute(&mut db.connection().unwrap())
    .expect("Failed to set test aredl submission history reviewer");
}

#[cfg(test)]
pub async fn create_regular_queue_order_test_submissions(
    db: &Arc<DbAppState>,
    submitter_id: Uuid,
) -> (Uuid, Uuid) {
    let level_a = create_test_level(db).await;
    let level_b = create_test_level(db).await;

    let older_created = create_test_submission(level_a, submitter_id, db).await;
    let newer_created = create_test_submission(level_b, submitter_id, db).await;

    let early_created: DateTime<Utc> = "2020-01-01T00:00:00Z".parse().unwrap();
    let late_created: DateTime<Utc> = "2021-01-01T00:00:00Z".parse().unwrap();

    diesel::update(submissions::table.filter(submissions::id.eq(older_created)))
        .set(submissions::created_at.eq(early_created))
        .execute(&mut db.connection().unwrap())
        .expect("Failed to set older test aredl submission created_at");

    diesel::update(submissions::table.filter(submissions::id.eq(newer_created)))
        .set(submissions::created_at.eq(late_created))
        .execute(&mut db.connection().unwrap())
        .expect("Failed to set newer test aredl submission created_at");

    (older_created, newer_created)
}

#[cfg(test)]
pub async fn create_priority_queue_order_test_submissions(
    db: &Arc<DbAppState>,
    submitter_id: Uuid,
) -> (Uuid, Uuid) {
    let level_a = create_test_level(db).await;
    let level_b = create_test_level(db).await;

    let older_created = create_test_submission(level_a, submitter_id, db).await;
    let newer_created = create_test_submission(level_b, submitter_id, db).await;

    let early_created: DateTime<Utc> = "2020-01-01T00:00:00Z".parse().unwrap();
    let late_created: DateTime<Utc> = "2021-01-01T00:00:00Z".parse().unwrap();

    diesel::update(submissions::table.filter(submissions::id.eq(newer_created)))
        .set((
            submissions::priority.eq(true),
            submissions::created_at.eq(late_created),
        ))
        .execute(&mut db.connection().unwrap())
        .expect("Failed to set first priority test aredl submission");

    tokio::time::sleep(std::time::Duration::from_millis(1)).await;

    diesel::update(submissions::table.filter(submissions::id.eq(older_created)))
        .set((
            submissions::priority.eq(true),
            submissions::created_at.eq(early_created),
        ))
        .execute(&mut db.connection().unwrap())
        .expect("Failed to set second priority test aredl submission");

    (older_created, newer_created)
}

#[cfg(test)]
pub async fn create_two_test_submissions_with_different_timestamps(
    db: &Arc<DbAppState>,
    submitter_id: Uuid,
) -> (Uuid, Uuid) {
    let level_a = create_test_level(db).await;
    let level_b = create_test_level(db).await;

    let older_id = create_test_submission(level_a, submitter_id, db).await;
    let newer_id = create_test_submission(level_b, submitter_id, db).await;

    let t1: DateTime<Utc> = "2020-01-01T00:00:00Z".parse().unwrap();
    let t2: DateTime<Utc> = "2021-01-01T00:00:00Z".parse().unwrap();

    diesel::update(submissions::table.filter(submissions::id.eq(older_id)))
        .set((
            submissions::created_at.eq(t1),
            submissions::updated_at.eq(t1),
        ))
        .execute(&mut db.connection().unwrap())
        .unwrap();

    diesel::update(submissions::table.filter(submissions::id.eq(newer_id)))
        .set((
            submissions::created_at.eq(t2),
            submissions::updated_at.eq(t2),
        ))
        .execute(&mut db.connection().unwrap())
        .unwrap();

    (older_id, newer_id)
}

#[cfg(test)]
pub fn disable_test_submissions(db: &DbAppState, user_id: Uuid) {
    SubmissionSettings::update(
        &mut db.connection().unwrap(),
        crate::list::List::Classic,
        user_id,
        &SubmissionSettingsUpdate {
            enabled: Some(false),
            ..Default::default()
        },
    )
    .expect("Failed to disable submissions");
}
