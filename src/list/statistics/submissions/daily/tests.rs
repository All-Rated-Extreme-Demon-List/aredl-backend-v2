#[cfg(test)]
use {
    crate::{
        auth::{Permission, create_test_token},
        list::{
            levels::test_utils::create_test_level,
            statistics::submissions::daily::{
                ResolvedLeaderboardRow,
                test_utils::{clear_test_submission_daily_stats, refresh_test_submission_stats},
            },
            submissions::{
                SubmissionStatus,
                test_utils::{
                    create_test_submission_with_user, insert_history_entry, set_history_timestamp,
                },
            },
        },
        test_utils::{assert_error_response, init_test_app},
        users::test_utils::{
            create_test_auditor, create_test_full_reviewer, create_test_hidden_reviewer,
            create_test_user, create_test_user_with_permissions,
        },
    },
    actix_http::StatusCode,
    actix_web::{
        http::header,
        test::{self, read_body_json},
    },
    serde_json::Value,
};

#[actix_web::test]
async fn submission_stats_filter_reviewer() {
    let (app, db, auth, _db) = init_test_app().await;
    let (mod1, _) = create_test_user(&db, Some(Permission::SubmissionSeeStatistics)).await;
    let token = create_test_token(mod1, &auth.jwt_encoding_key).unwrap();

    let level_id = create_test_level(&db).await;
    let mod_id = mod1;

    let sub = create_test_submission_with_user(level_id, &db).await;
    insert_history_entry(sub, Some(mod_id), SubmissionStatus::Accepted, &db).await;
    insert_history_entry(sub, Some(mod_id), SubmissionStatus::Denied, &db).await;
    refresh_test_submission_stats(&db).await;

    let uri =
        format!("/classic/statistics/submissions/daily?reviewer_id={mod_id}&page=1&per_page=10");
    let req = test::TestRequest::get()
        .uri(&uri)
        .insert_header((header::AUTHORIZATION, format!("Bearer {token}")))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert!(resp.status().is_success(), "Status: {}", resp.status());

    let body: Value = read_body_json(resp).await;
    let entries = body["data"].as_array().expect("`data` should be array");
    assert_eq!(entries.len(), 1, "Entries array length should be 1");
    let entry = &entries[0];
    assert!(entry.get("submitted").is_none());
    assert_eq!(entry["accepted"].as_i64().unwrap(), 1);
    assert_eq!(entry["denied"].as_i64().unwrap(), 1);
    assert_eq!(entry["reviewed"].as_i64().unwrap(), 2);
    assert_eq!(entry["reviewed_via_queue"], 0);
    assert_eq!(entry["reviewed_outside_queue"], 0);
}

#[actix_web::test]
async fn rebuild_daily_stats() {
    let (app, db, auth, _) = init_test_app().await;
    let (reviewer, _) = create_test_user_with_permissions(
        &db,
        &[
            Permission::MaintenanceRun,
            Permission::SubmissionSeeStatistics,
        ],
    )
    .await;
    let token = create_test_token(reviewer, &auth.jwt_encoding_key).unwrap();
    let level = create_test_level(&db).await;
    let submission = create_test_submission_with_user(level, &db).await;
    insert_history_entry(submission, Some(reviewer), SubmissionStatus::Accepted, &db).await;
    insert_history_entry(submission, Some(reviewer), SubmissionStatus::Denied, &db).await;
    clear_test_submission_daily_stats(&db);

    let request = test::TestRequest::post()
        .uri("/classic/statistics/submissions/daily/rebuild")
        .insert_header((header::AUTHORIZATION, format!("Bearer {token}")))
        .to_request();
    let response = test::call_service(&app, request).await;
    assert_eq!(response.status(), StatusCode::NO_CONTENT);
    assert!(test::read_body(response).await.is_empty());
    let request = test::TestRequest::get()
        .uri("/classic/statistics/submissions/daily")
        .insert_header((header::AUTHORIZATION, format!("Bearer {token}")))
        .to_request();
    let response = test::call_service(&app, request).await;
    assert_eq!(response.status(), StatusCode::OK);
    let body: Value = read_body_json(response).await;
    assert_eq!(body["data"][0]["submitted"], 1);
    assert_eq!(body["data"][0]["accepted"], 1);
    assert_eq!(body["data"][0]["denied"], 1);
}

#[actix_web::test]
async fn submission_stats_filter_level() {
    let (app, db, auth, _db) = init_test_app().await;
    let (mod1, _) = create_test_user(&db, Some(Permission::SubmissionSeeStatistics)).await;
    let token = create_test_token(mod1, &auth.jwt_encoding_key).unwrap();

    let level_id = create_test_level(&db).await;
    let other_level_id = create_test_level(&db).await;

    let sub = create_test_submission_with_user(level_id, &db).await;
    insert_history_entry(sub, Some(mod1), SubmissionStatus::Accepted, &db).await;
    insert_history_entry(sub, Some(mod1), SubmissionStatus::Denied, &db).await;

    let other_sub = create_test_submission_with_user(other_level_id, &db).await;
    insert_history_entry(other_sub, Some(mod1), SubmissionStatus::Accepted, &db).await;

    refresh_test_submission_stats(&db).await;

    let uri =
        format!("/classic/statistics/submissions/daily?level_id={level_id}&page=1&per_page=10");
    let req = test::TestRequest::get()
        .uri(&uri)
        .insert_header((header::AUTHORIZATION, format!("Bearer {token}")))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert!(resp.status().is_success(), "Status: {}", resp.status());

    let body: Value = read_body_json(resp).await;
    let entries = body["data"].as_array().expect("`data` should be array");
    assert_eq!(entries.len(), 1, "Entries array length should be 1");
    let entry = &entries[0];
    assert_eq!(entry["level"]["id"].as_str().unwrap(), level_id.to_string());
    assert_eq!(entry["submitted"].as_i64().unwrap(), 1);
    assert_eq!(entry["accepted"].as_i64().unwrap(), 1);
    assert_eq!(entry["denied"].as_i64().unwrap(), 1);
    assert_eq!(entry["reviewed"].as_i64().unwrap(), 2);
}

#[actix_web::test]
async fn submission_stats_reviewer_filter_returns_empty_for_hidden_reviewer_without_audit() {
    let (app, db, auth, _db) = init_test_app().await;

    let (hidden_reviewer, _) = create_test_hidden_reviewer(&db).await;
    let (requester_non_auditor, _) = create_test_full_reviewer(&db).await;
    let (requester_auditor, _) = create_test_auditor(&db).await;

    let non_auditor_token = create_test_token(requester_non_auditor, &auth.jwt_encoding_key)
        .expect("Failed to generate token");
    let auditor_token = create_test_token(requester_auditor, &auth.jwt_encoding_key)
        .expect("Failed to generate token");

    let level_id = create_test_level(&db).await;
    let sub = create_test_submission_with_user(level_id, &db).await;
    insert_history_entry(sub, Some(hidden_reviewer), SubmissionStatus::Accepted, &db).await;

    refresh_test_submission_stats(&db).await;

    let uri = format!(
        "/classic/statistics/submissions/daily?reviewer_id={hidden_reviewer}&page=1&per_page=10"
    );

    let req = test::TestRequest::get()
        .uri(&uri)
        .insert_header((header::AUTHORIZATION, format!("Bearer {non_auditor_token}")))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert!(resp.status().is_success(), "Status: {}", resp.status());
    let body: Value = read_body_json(resp).await;
    let entries = body["data"].as_array().expect("`data` should be array");
    assert_eq!(entries.len(), 0);

    let req = test::TestRequest::get()
        .uri(&uri)
        .insert_header((header::AUTHORIZATION, format!("Bearer {auditor_token}")))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert!(resp.status().is_success(), "Status: {}", resp.status());
    let body: Value = read_body_json(resp).await;
    let entries = body["data"].as_array().expect("`data` should be array");
    assert_eq!(entries.len(), 1);
    assert_eq!(
        entries[0]["reviewer"]["id"].as_str().unwrap(),
        hidden_reviewer.to_string()
    );
}

#[actix_web::test]
async fn submission_leaderboard_ignores_include_hidden_reviewers_without_audit() {
    let (app, db, auth, _db) = init_test_app().await;
    let (hidden_reviewer, _) = create_test_hidden_reviewer(&db).await;
    let (full_reviewer, _) = create_test_full_reviewer(&db).await;
    let (requester_non_auditor, _) = create_test_full_reviewer(&db).await;
    let (requester_auditor, _) = create_test_auditor(&db).await;

    let non_auditor_token = create_test_token(requester_non_auditor, &auth.jwt_encoding_key)
        .expect("Failed to generate token");
    let auditor_token = create_test_token(requester_auditor, &auth.jwt_encoding_key)
        .expect("Failed to generate token");

    let lvl = create_test_level(&db).await;

    let hidden_sub = create_test_submission_with_user(lvl, &db).await;
    insert_history_entry(
        hidden_sub,
        Some(hidden_reviewer),
        SubmissionStatus::Accepted,
        &db,
    )
    .await;

    let visible_sub = create_test_submission_with_user(lvl, &db).await;
    insert_history_entry(
        visible_sub,
        Some(full_reviewer),
        SubmissionStatus::Denied,
        &db,
    )
    .await;

    refresh_test_submission_stats(&db).await;

    let uri = "/classic/statistics/submissions/daily/leaderboard?include_hidden_reviewers=true";

    let req = test::TestRequest::get()
        .uri(uri)
        .insert_header((header::AUTHORIZATION, format!("Bearer {non_auditor_token}")))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert!(resp.status().is_success());
    let arr: Vec<ResolvedLeaderboardRow> = read_body_json(resp).await;
    assert_eq!(arr.len(), 1);
    assert_eq!(arr[0].reviewer.id, full_reviewer);

    let req = test::TestRequest::get()
        .uri(uri)
        .insert_header((header::AUTHORIZATION, format!("Bearer {auditor_token}")))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert!(resp.status().is_success());
    let arr: Vec<ResolvedLeaderboardRow> = read_body_json(resp).await;
    assert_eq!(arr.len(), 2);
    assert!(arr.iter().any(|row| row.reviewer.id == hidden_reviewer));
    assert!(arr.iter().any(|row| row.reviewer.id == full_reviewer));
}

#[actix_web::test]
async fn submission_stats_requires_review_permission() {
    let (app, db, auth, _db) = init_test_app().await;
    let (user, _) = create_test_user(&db, None).await;
    let token = create_test_token(user, &auth.jwt_encoding_key).unwrap();

    let req = test::TestRequest::get()
        .uri("/classic/statistics/submissions/daily?page=1&per_page=10")
        .insert_header((header::AUTHORIZATION, format!("Bearer {token}")))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert_error_response!(
        resp,
        StatusCode::FORBIDDEN,
        Some(
            "You do not have the required permission (submission_see_statistics) to access this endpoint"
        ),
    );
}

#[actix_web::test]
async fn submission_leaderboard_requires_see_other_reviewer_statistics_permission() {
    let (app, db, auth, _db) = init_test_app().await;
    let (user, _) = create_test_user(&db, None).await;
    let token = create_test_token(user, &auth.jwt_encoding_key).unwrap();

    let req = test::TestRequest::get()
        .uri("/classic/statistics/submissions/daily/leaderboard")
        .insert_header((header::AUTHORIZATION, format!("Bearer {token}")))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert_error_response!(
        resp,
        StatusCode::FORBIDDEN,
        Some(
            "You do not have the required permission (submission_see_statistics) to access this endpoint"
        ),
    );
}

#[actix_web::test]
async fn submission_leaderboard_counts_and_ordering() {
    let (app, db, auth, _db) = init_test_app().await;
    let (mod1, _) = create_test_full_reviewer(&db).await;
    let (mod2, _) = create_test_full_reviewer(&db).await;
    let token = create_test_token(mod1, &auth.jwt_encoding_key).unwrap();

    let lvl = create_test_level(&db).await;

    let sub1 = create_test_submission_with_user(lvl, &db).await;
    insert_history_entry(sub1, Some(mod1), SubmissionStatus::Accepted, &db).await;
    insert_history_entry(sub1, Some(mod1), SubmissionStatus::Accepted, &db).await;
    insert_history_entry(sub1, Some(mod1), SubmissionStatus::Denied, &db).await;

    let sub2 = create_test_submission_with_user(lvl, &db).await;
    insert_history_entry(sub2, Some(mod2), SubmissionStatus::Accepted, &db).await;
    insert_history_entry(sub2, Some(mod2), SubmissionStatus::UnderConsideration, &db).await;

    refresh_test_submission_stats(&db).await;

    let req = test::TestRequest::get()
        .uri("/classic/statistics/submissions/daily/leaderboard")
        .insert_header((header::AUTHORIZATION, format!("Bearer {token}")))
        .to_request();

    let resp = test::call_service(&app, req).await;
    assert!(resp.status().is_success());
    let arr: Vec<ResolvedLeaderboardRow> = read_body_json(resp).await;

    assert_eq!(arr.len(), 2);
    assert_eq!(arr[0].reviewer.id, mod1);
    assert_eq!(arr[0].reviewed, 3);
    assert_eq!(arr[1].reviewer.id, mod2);
    assert_eq!(arr[1].reviewed, 2);
}

#[actix_web::test]
async fn submission_leaderboard_only_active_filters_out() {
    let (app, db, auth, _db) = init_test_app().await;
    let (mod_active, _) = create_test_full_reviewer(&db).await;
    let (mod_inactive, _) = create_test_user(&db, None).await;
    let token = create_test_token(mod_active, &auth.jwt_encoding_key).unwrap();

    let lvl = create_test_level(&db).await;

    let s1 = create_test_submission_with_user(lvl, &db).await;
    insert_history_entry(s1, Some(mod_active), SubmissionStatus::Accepted, &db).await;
    let s2 = create_test_submission_with_user(lvl, &db).await;
    insert_history_entry(s2, Some(mod_inactive), SubmissionStatus::Denied, &db).await;

    refresh_test_submission_stats(&db).await;

    let uri = "/classic/statistics/submissions/daily/leaderboard?only_active=true";
    let req = test::TestRequest::get()
        .uri(uri)
        .insert_header((header::AUTHORIZATION, format!("Bearer {token}")))
        .to_request();

    let resp = test::call_service(&app, req).await;
    assert!(resp.status().is_success());
    let arr: Vec<ResolvedLeaderboardRow> = read_body_json(resp).await;

    assert_eq!(arr.len(), 1);
    assert_eq!(arr[0].reviewer.id, mod_active);
    assert_eq!(arr[0].reviewed, 1);
}

#[actix_web::test]
async fn submission_leaderboard_since_filters_out_future_date() {
    let (app, db, auth, _db) = init_test_app().await;
    let (mod1, _) = create_test_full_reviewer(&db).await;
    let token = create_test_token(mod1, &auth.jwt_encoding_key).unwrap();

    let lvl = create_test_level(&db).await;
    let sub = create_test_submission_with_user(lvl, &db).await;
    insert_history_entry(sub, Some(mod1), SubmissionStatus::Accepted, &db).await;

    refresh_test_submission_stats(&db).await;

    let tomorrow = chrono::Utc::now().date_naive() + chrono::Duration::days(1);
    let uri = format!("/classic/statistics/submissions/daily/leaderboard?since={tomorrow}");

    let req = test::TestRequest::get()
        .uri(&uri)
        .insert_header((header::AUTHORIZATION, format!("Bearer {token}")))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert!(resp.status().is_success());

    let arr: Vec<ResolvedLeaderboardRow> = read_body_json(resp).await;
    assert_eq!(
        arr.len(),
        0,
        "No mods should show up for a future 'since' date"
    );
}

#[actix_web::test]
async fn submission_leaderboard_until_filters_out_later_dates() {
    let (app, db, auth, _db) = init_test_app().await;
    let (mod1, _) = create_test_full_reviewer(&db).await;
    let (mod2, _) = create_test_full_reviewer(&db).await;
    let token = create_test_token(mod1, &auth.jwt_encoding_key).unwrap();

    let lvl = create_test_level(&db).await;

    let mod1_before_cutoff = create_test_submission_with_user(lvl, &db).await;
    insert_history_entry(
        mod1_before_cutoff,
        Some(mod1),
        SubmissionStatus::Accepted,
        &db,
    )
    .await;
    set_history_timestamp(
        &db,
        mod1_before_cutoff,
        "2024-01-09T12:00:00Z".parse().unwrap(),
    );

    let mod1_on_cutoff = create_test_submission_with_user(lvl, &db).await;
    insert_history_entry(
        mod1_on_cutoff,
        Some(mod1),
        SubmissionStatus::UnderConsideration,
        &db,
    )
    .await;
    set_history_timestamp(&db, mod1_on_cutoff, "2024-01-10T12:00:00Z".parse().unwrap());

    let mod1_after_cutoff = create_test_submission_with_user(lvl, &db).await;
    insert_history_entry(mod1_after_cutoff, Some(mod1), SubmissionStatus::Denied, &db).await;
    set_history_timestamp(
        &db,
        mod1_after_cutoff,
        "2024-01-11T12:00:00Z".parse().unwrap(),
    );

    let mod2_before_cutoff = create_test_submission_with_user(lvl, &db).await;
    insert_history_entry(
        mod2_before_cutoff,
        Some(mod2),
        SubmissionStatus::Accepted,
        &db,
    )
    .await;
    set_history_timestamp(
        &db,
        mod2_before_cutoff,
        "2024-01-09T12:00:00Z".parse().unwrap(),
    );

    refresh_test_submission_stats(&db).await;

    let req = test::TestRequest::get()
        .uri("/classic/statistics/submissions/daily/leaderboard?until=2024-01-10")
        .insert_header((header::AUTHORIZATION, format!("Bearer {token}")))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert!(resp.status().is_success());

    let arr: Vec<ResolvedLeaderboardRow> = read_body_json(resp).await;

    assert_eq!(arr.len(), 2);
    assert_eq!(arr[0].reviewer.id, mod1);
    assert_eq!(arr[0].accepted, 1);
    assert_eq!(arr[0].denied, 0);
    assert_eq!(arr[0].under_consideration, 1);
    assert_eq!(arr[0].reviewed, 2);
    assert_eq!(arr[1].reviewer.id, mod2);
    assert_eq!(arr[1].reviewed, 1);
}
