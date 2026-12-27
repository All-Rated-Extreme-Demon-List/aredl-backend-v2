#[cfg(test)]
use {
    crate::users::AccountStatus,
    crate::users::test_utils::create_test_user_with_priority_submissions,
    crate::{
        auth::{Permission, create_test_token, oauth::OAuthProvider},
        clans::test_utils::{create_test_clan, create_test_clan_member},
        list::{
            bounty::test_utils::create_test_bounty,
            levels::{
                LevelStatus,
                test_utils::{create_test_level, set_test_level_status},
            },
            records::test_utils::{
                create_test_record, get_test_record, get_test_record_for_level_and_user,
            },
            submissions::{
                SubmissionResolved, SubmissionStatus,
                test_utils::{
                    create_priority_queue_order_test_submissions,
                    create_regular_queue_order_test_submissions, create_test_submission,
                    create_two_test_submissions_with_different_timestamps,
                    disable_test_submissions, get_test_submission, get_test_submission_optional,
                    latest_test_submission_history, set_test_submission_raw_url,
                    set_test_submission_raw_url_status_and_reviewer, set_test_submission_reviewer,
                    set_test_submission_reviewer_with_private_notes, set_test_submission_status,
                    set_test_submission_video_url, set_test_submissions_raw_url,
                },
            },
        },
        providers::{
            ProvidersAppState,
            context::ProviderContext,
            list::youtube::YouTubeProvider,
            model::{Provider, ProviderRegistry},
            test_utils::{
                mock_google_token_endpoint, mock_youtube_videos_endpoint, seed_oauth_token,
                test_oauth_context,
            },
        },
        shifts::{
            ShiftStatus,
            test_utils::{
                create_test_shift, create_test_shift_for_list, get_test_shift,
                set_test_shift_target_count,
            },
        },
        test_utils::*,
        users::me::{
            notifications::{Notification, NotificationType, test_utils::count_test_notifications},
            settings::{ClanNotifications, test_utils::set_test_clan_notifications},
        },
        users::test_utils::{
            create_test_auditor, create_test_full_reviewer, create_test_hidden_reviewer,
            create_test_user, create_test_user_with_permissions, set_test_user_account_status,
        },
    },
    actix_http::StatusCode,
    actix_web::test::{self, read_body_json},
    chrono::{DateTime, Duration as ChronoDuration, Utc},
    httpmock::prelude::*,
    serde_json::json,
    serial_test::serial,
    std::sync::Arc,
    tokio::time::{Duration, sleep, timeout},
    uuid::Uuid,
};

#[actix_web::test]
async fn video_duplicates_only_returns_same_video_from_different_submitter() {
    let (app, db, auth, _) = init_test_app().await;
    let (reviewer, _) = create_test_user(&db, Some(Permission::SubmissionReview)).await;
    let (submitter, _) = create_test_user(&db, None).await;
    let (other_submitter, _) = create_test_user(&db, None).await;
    let token = create_test_token(reviewer, &auth.jwt_encoding_key).unwrap();
    let level = create_test_level(&db).await;
    let video_url = "https://youtube.com/watch?v=shared11111";
    let submission = create_test_submission(level, submitter, &db).await;
    set_test_submission_video_url(&db, submission, video_url);

    // same video but same submitter excluded.
    let other_level = create_test_level(&db).await;
    let same_video_same_submitter = create_test_submission(other_level, submitter, &db).await;
    set_test_submission_video_url(&db, same_video_same_submitter, video_url);

    // different video but different submitter excluded.
    let different_video_submission = create_test_submission(level, other_submitter, &db).await;
    set_test_submission_video_url(
        &db,
        different_video_submission,
        "https://youtube.com/watch?v=othervideo1",
    );

    // same video but different submitter should match.
    let same_video_other_submitter =
        create_test_submission(other_level, other_submitter, &db).await;
    set_test_submission_video_url(&db, same_video_other_submitter, video_url);

    let req = test::TestRequest::get()
        .uri(&format!("/aredl/submissions/{submission}/video-duplicates"))
        .insert_header(("Authorization", format!("Bearer {token}")))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert_eq!(resp.status(), StatusCode::OK);
    let submissions: Vec<SubmissionResolved> = read_body_json(resp).await;
    assert_eq!(submissions.len(), 1);
    assert_eq!(submissions.first().unwrap().id, same_video_other_submitter);
}

#[actix_web::test]
async fn resolved_find_me_and_filters() {
    let (app, db, auth, _) = init_test_app().await;
    let (user, _) = create_test_user(&db, None).await;
    let token = create_test_token(user, &auth.jwt_encoding_key).unwrap();
    let level = create_test_level(&db).await;
    let submission = create_test_submission(level, user, &db).await;
    let req = test::TestRequest::get()
        .uri("/classic/submissions/@me?status_filter=Pending")
        .insert_header(("Authorization", format!("Bearer {token}")))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert!(resp.status().is_success());
    let body: serde_json::Value = read_body_json(resp).await;
    assert_eq!(body["data"].as_array().unwrap().len(), 1);
    assert_eq!(body["data"][0]["id"], submission.to_string());
}

#[actix_web::test]
async fn resolved_find_one_hides_other_users_submission() {
    let (app, db, auth, _) = init_test_app().await;
    let (user1, _) = create_test_user(&db, None).await;
    let (user2, _) = create_test_user(&db, None).await;
    let token2 = create_test_token(user2, &auth.jwt_encoding_key).unwrap();
    let level = create_test_level(&db).await;
    let submission = create_test_submission(level, user1, &db).await;

    let req = test::TestRequest::get()
        .uri(&format!("/classic/submissions/{submission}"))
        .insert_header(("Authorization", format!("Bearer {token2}")))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert_error_response!(resp, StatusCode::NOT_FOUND, Some("Not found"));
}

#[actix_web::test]
async fn resolved_find_all_allows_submission_reviewer() {
    let (app, db, auth, _) = init_test_app().await;
    let (mod_user, _) = create_test_user(&db, Some(Permission::SubmissionReview)).await;
    let token = create_test_token(mod_user, &auth.jwt_encoding_key).unwrap();
    let level = create_test_level(&db).await;
    create_test_submission(level, mod_user, &db).await;

    let req = test::TestRequest::get()
        .uri("/classic/submissions")
        .insert_header(("Authorization", format!("Bearer {token}")))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert!(resp.status().is_success());
}

#[actix_web::test]
async fn resolved_find_all_without_review_permission_forbidden() {
    let (app, db, auth, _) = init_test_app().await;
    let (user, _) = create_test_user(&db, None).await;
    let token = create_test_token(user, &auth.jwt_encoding_key).unwrap();

    let req = test::TestRequest::get()
        .uri("/classic/submissions")
        .insert_header(("Authorization", format!("Bearer {token}")))
        .to_request();
    let resp = test::call_service(&app, req).await;

    assert_error_response!(
        resp,
        StatusCode::FORBIDDEN,
        Some("You do not have the required permission (submission_review) to access this endpoint"),
    );
}

#[actix_web::test]
async fn resolved_find_all_reviewer_filter_hides_hidden_reviewer_for_non_auditor() {
    let (app, db, auth, _) = init_test_app().await;
    let (owner, _) = create_test_user(&db, None).await;
    let (hidden_reviewer, _) = create_test_hidden_reviewer(&db).await;
    let (visible_non_auditor, _) = create_test_full_reviewer(&db).await;

    let token = create_test_token(visible_non_auditor, &auth.jwt_encoding_key).unwrap();

    let level = create_test_level(&db).await;
    let submission = create_test_submission(level, owner, &db).await;

    set_test_submission_reviewer(&db, submission, Some(hidden_reviewer));

    let req = test::TestRequest::get()
        .uri(format!("/classic/submissions?reviewer_filter={hidden_reviewer}").as_str())
        .insert_header(("Authorization", format!("Bearer {token}")))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert!(resp.status().is_success(), "status is {}", resp.status());

    let body: serde_json::Value = read_body_json(resp).await;
    assert_eq!(body["data"].as_array().unwrap().len(), 0);
}

#[actix_web::test]
async fn resolved_find_all_redacts_hidden_reviewer_for_visible_reviewer() {
    let (app, db, auth, _) = init_test_app().await;
    let (owner, _) = create_test_user(&db, None).await;
    let (hidden_reviewer, _) = create_test_hidden_reviewer(&db).await;
    let (visible_non_auditor, _) = create_test_full_reviewer(&db).await;

    let visible_token = create_test_token(visible_non_auditor, &auth.jwt_encoding_key).unwrap();

    let level = create_test_level(&db).await;
    let submission = create_test_submission(level, owner, &db).await;

    set_test_submission_reviewer(&db, submission, Some(hidden_reviewer));

    let req = test::TestRequest::get()
        .uri("/classic/submissions")
        .insert_header(("Authorization", format!("Bearer {visible_token}")))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert!(resp.status().is_success(), "status is {}", resp.status());

    let body: serde_json::Value = read_body_json(resp).await;
    let entry = body["data"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["id"] == submission.to_string())
        .unwrap();
    assert_eq!(
        entry["reviewer"]["id"],
        "00000000-0000-0000-0000-000000000000"
    );
    assert_eq!(entry["reviewer"]["username"], "Hidden user");
}

#[actix_web::test]
async fn resolved_find_all_allows_auditor_to_filter_and_see_hidden_reviewer() {
    let (app, db, auth, _) = init_test_app().await;
    let (owner, _) = create_test_user(&db, None).await;
    let (hidden_reviewer, _) = create_test_hidden_reviewer(&db).await;
    let (auditor, _) = create_test_auditor(&db).await;

    let auditor_token = create_test_token(auditor, &auth.jwt_encoding_key).unwrap();

    let level = create_test_level(&db).await;
    let submission = create_test_submission(level, owner, &db).await;

    set_test_submission_reviewer(&db, submission, Some(hidden_reviewer));

    let req = test::TestRequest::get()
        .uri(format!("/classic/submissions?reviewer_filter={hidden_reviewer}").as_str())
        .insert_header(("Authorization", format!("Bearer {auditor_token}")))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert!(resp.status().is_success(), "status is {}", resp.status());

    let body: serde_json::Value = read_body_json(resp).await;
    let entry = body["data"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["id"] == submission.to_string())
        .unwrap();
    assert_eq!(entry["reviewer"]["id"], hidden_reviewer.to_string());
}

#[actix_web::test]
async fn resolved_find_own() {
    let (app, db, auth, _) = init_test_app().await;
    let (user, _) = create_test_user(&db, None).await;
    let token = create_test_token(user, &auth.jwt_encoding_key).unwrap();
    let level = create_test_level(&db).await;
    let submission = create_test_submission(level, user, &db).await;

    let req = test::TestRequest::get()
        .uri("/classic/submissions/@me")
        .insert_header(("Authorization", format!("Bearer {token}")))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert!(resp.status().is_success());
    let body: serde_json::Value = read_body_json(resp).await;
    assert!(
        body["data"]
            .as_array()
            .unwrap()
            .iter()
            .any(|s| s["id"] == submission.to_string())
    );
}

#[actix_web::test]
async fn resolved_find_one_hides_visible_reviewer_private_notes_from_hidden_reviewer() {
    let (app, db, auth, _) = init_test_app().await;
    let (owner, _) = create_test_user(&db, None).await;
    let (visible_reviewer, _) = create_test_full_reviewer(&db).await;
    let (hidden_reviewer, _) = create_test_hidden_reviewer(&db).await;
    let visible_token = create_test_token(visible_reviewer, &auth.jwt_encoding_key).unwrap();
    let hidden_token = create_test_token(hidden_reviewer, &auth.jwt_encoding_key).unwrap();

    let level = create_test_level(&db).await;
    let submission = create_test_submission(level, owner, &db).await;

    let patch_req = test::TestRequest::patch()
        .uri(&format!("/classic/submissions/{submission}"))
        .insert_header(("Authorization", format!("Bearer {visible_token}")))
        .set_json(serde_json::json!({
            "status": "UnderConsideration",
            "reviewer_notes": "public note",
            "private_reviewer_notes": "private note"
        }))
        .to_request();
    let patch_resp = test::call_service(&app, patch_req).await;
    assert!(
        patch_resp.status().is_success(),
        "status is {}",
        patch_resp.status()
    );

    let req = test::TestRequest::get()
        .uri(&format!("/classic/submissions/{submission}"))
        .insert_header(("Authorization", format!("Bearer {hidden_token}")))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert!(resp.status().is_success(), "status is {}", resp.status());
    let body: serde_json::Value = read_body_json(resp).await;

    assert_eq!(body["id"], submission.to_string());
    assert_eq!(body["reviewer_notes"], "public note");
    assert_eq!(
        body["reviewer"]["id"],
        "00000000-0000-0000-0000-000000000000"
    );
    assert_eq!(body["reviewer"]["username"], "Hidden user");
    assert!(body.get("private_reviewer_notes").is_none());
}

#[actix_web::test]
async fn resolved_find_one_hides_hidden_reviewer_for_non_auditor_but_not_for_auditor() {
    let (app, db, auth, _) = init_test_app().await;
    let (owner, _) = create_test_user(&db, None).await;
    let (hidden_reviewer, _) = create_test_hidden_reviewer(&db).await;
    let (visible_non_auditor, _) = create_test_full_reviewer(&db).await;
    let (auditor, _) = create_test_auditor(&db).await;

    let visible_token = create_test_token(visible_non_auditor, &auth.jwt_encoding_key).unwrap();
    let auditor_token = create_test_token(auditor, &auth.jwt_encoding_key).unwrap();

    let level = create_test_level(&db).await;
    let submission = create_test_submission(level, owner, &db).await;

    set_test_submission_reviewer_with_private_notes(
        &db,
        submission,
        Some(hidden_reviewer),
        Some("private"),
    );

    let req = test::TestRequest::get()
        .uri(&format!("/classic/submissions/{submission}"))
        .insert_header(("Authorization", format!("Bearer {visible_token}")))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert!(resp.status().is_success(), "status is {}", resp.status());
    let body: serde_json::Value = read_body_json(resp).await;
    assert_eq!(
        body["reviewer"]["id"],
        "00000000-0000-0000-0000-000000000000"
    );
    assert_eq!(body["reviewer"]["username"], "Hidden user");
    assert_eq!(body["private_reviewer_notes"], "private");

    let req = test::TestRequest::get()
        .uri(&format!("/classic/submissions/{submission}"))
        .insert_header(("Authorization", format!("Bearer {auditor_token}")))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert!(resp.status().is_success(), "status is {}", resp.status());
    let body: serde_json::Value = read_body_json(resp).await;
    assert_eq!(body["reviewer"]["id"], hidden_reviewer.to_string());
}

#[actix_web::test]
async fn resolved_find_all_sort_oldest_created_at() {
    let (app, db, auth, _) = init_test_app().await;
    let (mod_user, _) = create_test_user(&db, Some(Permission::SubmissionReview)).await;
    let token = create_test_token(mod_user, &auth.jwt_encoding_key).unwrap();
    let (older, newer) = create_two_test_submissions_with_different_timestamps(&db, mod_user).await;

    let req = test::TestRequest::get()
        .uri("/classic/submissions?per_page=10&sort=OldestCreatedAt")
        .insert_header(("Authorization", format!("Bearer {token}")))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert!(resp.status().is_success(), "status is {}", resp.status());

    let body: serde_json::Value = read_body_json(resp).await;
    let got: Vec<String> = body["data"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v["id"].as_str().unwrap().to_owned())
        .collect();

    assert!(got.len() >= 2);
    assert_eq!(got[0], older.to_string());
    assert_eq!(got[1], newer.to_string());
}

#[actix_web::test]
async fn resolved_find_all_sort_newest_created_at() {
    let (app, db, auth, _) = init_test_app().await;
    let (mod_user, _) = create_test_user(&db, Some(Permission::SubmissionReview)).await;
    let token = create_test_token(mod_user, &auth.jwt_encoding_key).unwrap();

    let (older, newer) = create_two_test_submissions_with_different_timestamps(&db, mod_user).await;

    let req = test::TestRequest::get()
        .uri("/classic/submissions?per_page=10&sort=NewestCreatedAt")
        .insert_header(("Authorization", format!("Bearer {token}")))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert!(resp.status().is_success(), "status is {}", resp.status());

    let body: serde_json::Value = read_body_json(resp).await;
    let got: Vec<String> = body["data"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v["id"].as_str().unwrap().to_owned())
        .collect();

    assert!(got.len() >= 2);
    assert_eq!(got[0], newer.to_string());
    assert_eq!(got[1], older.to_string());
}

#[actix_web::test]
async fn resolved_find_all_sort_oldest_updated_at() {
    let (app, db, auth, _) = init_test_app().await;
    let (mod_user, _) = create_test_user(&db, Some(Permission::SubmissionReview)).await;
    let token = create_test_token(mod_user, &auth.jwt_encoding_key).unwrap();

    let (older, newer) = create_two_test_submissions_with_different_timestamps(&db, mod_user).await;

    let req = test::TestRequest::get()
        .uri("/classic/submissions?per_page=10&sort=OldestUpdatedAt")
        .insert_header(("Authorization", format!("Bearer {token}")))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert!(resp.status().is_success(), "status is {}", resp.status());

    let body: serde_json::Value = read_body_json(resp).await;
    let got: Vec<String> = body["data"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v["id"].as_str().unwrap().to_owned())
        .collect();

    assert!(got.len() >= 2);
    assert_eq!(got[0], older.to_string());
    assert_eq!(got[1], newer.to_string());
}

#[actix_web::test]
async fn resolved_find_all_sort_newest_updated_at() {
    let (app, db, auth, _) = init_test_app().await;
    let (mod_user, _) = create_test_user(&db, Some(Permission::SubmissionReview)).await;
    let token = create_test_token(mod_user, &auth.jwt_encoding_key).unwrap();

    let (older, newer) = create_two_test_submissions_with_different_timestamps(&db, mod_user).await;

    let req = test::TestRequest::get()
        .uri("/classic/submissions?per_page=10&sort=NewestUpdatedAt")
        .insert_header(("Authorization", format!("Bearer {token}")))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert!(resp.status().is_success(), "status is {}", resp.status());

    let body: serde_json::Value = read_body_json(resp).await;
    let got: Vec<String> = body["data"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v["id"].as_str().unwrap().to_owned())
        .collect();

    assert!(got.len() >= 2);
    assert_eq!(got[0], newer.to_string());
    assert_eq!(got[1], older.to_string());
}

#[actix_web::test]
async fn create_submission() {
    let (app, db, auth, _) = init_test_app().await;

    let (user_id, _) = create_test_user(&db, None).await;
    let token =
        create_test_token(user_id, &auth.jwt_encoding_key).expect("Failed to generate token");
    let level_id = create_test_level(&db).await;

    let submission_data = json!({
        "level_id": level_id,
        "video_url": "https://youtube.com/watch?v=xvFZjo5PgG0",
        "raw_url": "https://www.youtube.com/watch?v=xvFZjo5PgG0",
        "mobile": false
    });

    let req = test::TestRequest::post()
        .uri("/classic/submissions")
        .insert_header(("Authorization", format!("Bearer {token}")))
        .set_json(&submission_data)
        .to_request();

    let resp = test::call_service(&app, req).await;

    assert!(resp.status().is_success(), "status is {}", resp.status());
    let body: serde_json::Value = read_body_json(resp).await;
    assert_eq!(
        body["submitted_by"].as_str().unwrap().to_owned(),
        user_id.to_string(),
        "Submitters do not match!"
    );
}

#[actix_web::test]
async fn submission_without_raw() {
    let (app, db, auth, _) = init_test_app().await;

    let (user_id, _) = create_test_user(&db, None).await;
    let token =
        create_test_token(user_id, &auth.jwt_encoding_key).expect("Failed to generate token");
    let level_id = create_test_level(&db).await;

    let submission_data = json!({
        "level_id": level_id,
        "video_url": "https://youtube.com/watch?v=xvFZjo5PgG0",
        "mobile": false,
    });

    let req = test::TestRequest::post()
        .uri("/classic/submissions")
        .insert_header(("Authorization", format!("Bearer {token}")))
        .set_json(&submission_data)
        .to_request();

    let resp = test::call_service(&app, req).await;
    assert_error_response!(
        resp,
        StatusCode::UNPROCESSABLE_ENTITY,
        Some("This level requires raw footage"),
    );
}

#[actix_web::test]
async fn submission_malformed_url() {
    let (app, db, auth, _) = init_test_app().await;

    let (user_id, _) = create_test_user(&db, None).await;
    let token =
        create_test_token(user_id, &auth.jwt_encoding_key).expect("Failed to generate token");
    let level_id = create_test_level(&db).await;

    // video_url
    let submission_data = json!({
        "level_id": level_id,
        "video_url": "slkdfjskdlf",
        "raw_url": "https://youtube.com/watch?v=xvFZjo5PgG0",
        "mobile": false,
    });

    let req = test::TestRequest::post()
        .uri("/classic/submissions")
        .insert_header(("Authorization", format!("Bearer {token}")))
        .set_json(&submission_data)
        .to_request();

    let resp = test::call_service(&app, req).await;

    // raw_url
    let submission_data = json!({
        "level_id": level_id,
        "video_url": "https://youtube.com/watch?v=xvFZjo5PgG0",
        "raw_url": "isldjfsdkf",
        "mobile": false,
    });

    let req = test::TestRequest::post()
        .uri("/classic/submissions")
        .insert_header(("Authorization", format!("Bearer {token}")))
        .set_json(&submission_data)
        .to_request();

    let resp2 = test::call_service(&app, req).await;

    assert_error_response!(
        resp,
        StatusCode::BAD_REQUEST,
        Some("Invalid completion video URL: Malformed URL: relative URL without a base"),
    );
    assert_error_response!(
        resp2,
        StatusCode::BAD_REQUEST,
        Some("Invalid raw footage URL: Malformed URL: relative URL without a base"),
    );
}

#[actix_web::test]
async fn submission_edit_no_perms() {
    let (app, db, auth, _) = init_test_app().await;

    let (user_id_1, _) = create_test_user(&db, None).await;
    let token_1 =
        create_test_token(user_id_1, &auth.jwt_encoding_key).expect("Failed to generate token");

    let (user_id_2, _) = create_test_user(&db, None).await;
    let token_2 =
        create_test_token(user_id_2, &auth.jwt_encoding_key).expect("Failed to generate token");

    let (user_id_mod, _) = create_test_full_reviewer(&db).await;
    let token_mod =
        create_test_token(user_id_mod, &auth.jwt_encoding_key).expect("Failed to generate token");

    let level_id = create_test_level(&db).await;

    let submission_id = create_test_submission(level_id, user_id_1, &db).await;

    let submission_edit_json = json!({
        "video_url": "https://www.youtube.com/watch?v=othervideo1"
    });

    // edit own submission
    let edit_req_own = test::TestRequest::patch()
        .uri(&format!("/classic/submissions/{submission_id}"))
        .insert_header(("Authorization", format!("Bearer {token_1}")))
        .set_json(&submission_edit_json)
        .to_request();

    let resp_edit_own = test::call_service(&app, edit_req_own).await;
    assert!(
        resp_edit_own.status().is_success(),
        "status is {}",
        resp_edit_own.status()
    );

    // edit other submission
    let edit_req_other = test::TestRequest::patch()
        .uri(&format!("/classic/submissions/{submission_id}"))
        .insert_header(("Authorization", format!("Bearer {token_2}")))
        .set_json(&submission_edit_json)
        .to_request();

    let resp_edit_other = test::call_service(&app, edit_req_other).await;
    assert_error_response!(
        resp_edit_other,
        StatusCode::FORBIDDEN,
        Some("You can only edit your own submissions."),
    );

    // edit other submission as mod
    let edit_req_mod = test::TestRequest::patch()
        .uri(&format!("/classic/submissions/{submission_id}"))
        .insert_header(("Authorization", format!("Bearer {token_mod}")))
        .set_json(&submission_edit_json)
        .to_request();

    let resp_edit_mod = test::call_service(&app, edit_req_mod).await;
    assert!(
        resp_edit_mod.status().is_success(),
        "status is {}",
        resp_edit_mod.status()
    );
}

#[actix_web::test]
async fn submission_aredlplus_boost() {
    let (app, db, auth, _) = init_test_app().await;

    let (user_id, _) = create_test_user(&db, None).await;
    let (user_id_2, _) = create_test_user_with_priority_submissions(&db).await;
    let (user_id_mod, _) = create_test_full_reviewer(&db).await;

    let token =
        create_test_token(user_id, &auth.jwt_encoding_key).expect("Failed to generate token");
    let token2 =
        create_test_token(user_id_2, &auth.jwt_encoding_key).expect("Failed to generate token");
    let token_mod =
        create_test_token(user_id_mod, &auth.jwt_encoding_key).expect("Failed to generate token");
    let level_id = create_test_level(&db).await;

    // video_url
    let submission_data = json!({
        "level_id": level_id,
        "video_url": "https://youtube.com/watch?v=xvFZjo5PgG0",
        "raw_url": "https://youtube.com/watch?v=xvFZjo5PgG0",
        "mobile": false
    });

    let req = test::TestRequest::post()
        .uri("/classic/submissions")
        .insert_header(("Authorization", format!("Bearer {token}")))
        .set_json(&submission_data)
        .to_request();

    let resp = test::call_service(&app, req).await;
    assert!(
        resp.status().is_success(),
        "First submission failed: status {}",
        resp.status()
    );
    let resp_body = test::read_body(resp).await;
    let submission1: serde_json::Value =
        serde_json::from_slice(&resp_body).expect("Failed to parse response body");

    let req = test::TestRequest::post()
        .uri("/classic/submissions")
        .insert_header(("Authorization", format!("Bearer {token2}")))
        .set_json(&submission_data)
        .to_request();

    let resp = test::call_service(&app, req).await;
    assert!(
        resp.status().is_success(),
        "Second submission failed: {}",
        resp.status()
    );
    let resp_body = test::read_body(resp).await;
    let submission2: serde_json::Value =
        serde_json::from_slice(&resp_body).expect("Failed to parse response body");

    assert!(
        !submission1["priority"].as_bool().unwrap(),
        "Priority field for user 1 is not false as expected"
    );
    assert!(
        submission2["priority"].as_bool().unwrap(),
        "Priority field for user 2 is not true as expected"
    );

    let claim_req = test::TestRequest::post()
        .uri("/classic/submissions/claim")
        .insert_header(("Authorization", format!("Bearer {token_mod}")))
        .to_request();

    let claim_resp = test::call_service(&app, claim_req).await;
    assert!(
        claim_resp.status().is_success(),
        "Claim request failed: {}",
        claim_resp.status()
    );
    let body: serde_json::Value = read_body_json(claim_resp).await;
    assert_eq!(body["id"], submission2["id"]);

    // next claim should alternate to a non-priority submission when available.
    let claim_req = test::TestRequest::post()
        .uri("/classic/submissions/claim")
        .insert_header(("Authorization", format!("Bearer {token_mod}")))
        .to_request();

    let claim_resp = test::call_service(&app, claim_req).await;
    assert!(
        claim_resp.status().is_success(),
        "Second claim request failed: {}",
        claim_resp.status()
    );
    let body: serde_json::Value = read_body_json(claim_resp).await;
    assert_eq!(body["id"], submission1["id"]);
}

#[actix_web::test]
async fn submission_for_active_bounty_is_priority_for_non_plus_user() {
    let (app, db, auth, _) = init_test_app().await;
    let (user_id, _) = create_test_user(&db, None).await;
    let token = create_test_token(user_id, &auth.jwt_encoding_key).unwrap();
    let level_id = create_test_level(&db).await;
    create_test_bounty(
        &db,
        level_id,
        Utc::now() - ChronoDuration::days(1),
        Some(Utc::now() + ChronoDuration::days(1)),
        None,
        true,
    );

    let submission_data = json!({
        "level_id": level_id,
        "video_url": "https://youtube.com/watch?v=xvFZjo5PgG0",
        "raw_url": "https://youtube.com/watch?v=xvFZjo5PgG0",
        "mobile": false
    });

    let resp = test::call_service(
        &app,
        test::TestRequest::post()
            .uri("/classic/submissions")
            .insert_header(("Authorization", format!("Bearer {token}")))
            .set_json(&submission_data)
            .to_request(),
    )
    .await;
    assert!(
        resp.status().is_success(),
        "submission status is {}",
        resp.status()
    );
    let body: serde_json::Value = read_body_json(resp).await;
    assert!(body["priority"].as_bool().unwrap());
}

#[actix_web::test]
async fn submission_banned_player() {
    let (app, db, auth, _) = init_test_app().await;

    let (not_banned, _) = create_test_user(&db, None).await;
    let not_banned_token =
        create_test_token(not_banned, &auth.jwt_encoding_key).expect("Failed to generate token");
    let level_id = create_test_level(&db).await;

    let (banned, _) = create_test_user(&db, None).await;

    set_test_user_account_status(&db, banned, AccountStatus::ListBanned).await;

    let banned_token =
        create_test_token(banned, &auth.jwt_encoding_key).expect("Failed to generate token");

    let submission_data = json!({
        "level_id": level_id,
        "video_url": "https://youtube.com/watch?v=xvFZjo5PgG0",
        "raw_url": "https://youtube.com/watch?v=xvFZjo5PgG0",
        "mobile": false,
    });

    let req_1 = test::TestRequest::post()
        .uri("/classic/submissions")
        .insert_header(("Authorization", format!("Bearer {not_banned_token}")))
        .set_json(&submission_data)
        .to_request();

    let resp_1 = test::call_service(&app, req_1).await;
    assert!(
        resp_1.status().is_success(),
        "status of req 1 is {}",
        resp_1.status()
    );

    let req_2 = test::TestRequest::post()
        .uri("/classic/submissions")
        .insert_header(("Authorization", format!("Bearer {banned_token}")))
        .set_json(&submission_data)
        .to_request();

    let resp_2 = test::call_service(&app, req_2).await;
    assert_error_response!(
        resp_2,
        StatusCode::FORBIDDEN,
        Some("You have been banned from the list."),
    );
}

#[actix_web::test]
async fn delete_submission() {
    let (app, db, auth, _) = init_test_app().await;

    let (user_id, _) = create_test_user(&db, Some(Permission::SubmissionReview)).await;
    let token =
        create_test_token(user_id, &auth.jwt_encoding_key).expect("Failed to generate token");
    let level_id = create_test_level(&db).await;

    let submission: Uuid = create_test_submission(level_id, user_id, &db).await;

    let req = test::TestRequest::delete()
        .uri(format!("/classic/submissions/{submission}").as_str())
        .insert_header(("Authorization", format!("Bearer {token}")))
        .to_request();

    let resp = test::call_service(&app, req).await;
    assert!(
        resp.status().is_success(),
        "status of req is {}",
        resp.status()
    );
}

#[actix_web::test]
async fn get_global_queue() {
    let (app, db, _, _) = init_test_app().await;
    let (user, _) = create_test_user(&db, None).await;
    let level = create_test_level(&db).await;
    create_test_submission(level, user, &db).await;

    let req = test::TestRequest::get()
        .uri("/classic/submissions/queue")
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert!(resp.status().is_success());
    let body: serde_json::Value = read_body_json(resp).await;
    assert_eq!(body["regular_submissions_in_queue"].as_i64().unwrap(), 1);
    assert_eq!(body["uc_submissions"].as_i64().unwrap(), 0);
}

#[actix_web::test]
async fn get_submission_queue() {
    let (app, db, auth, _) = init_test_app().await;
    let (user, _) = create_test_user(&db, None).await;
    let (other_user, _) = create_test_user(&db, None).await;
    let token = create_test_token(user, &auth.jwt_encoding_key).unwrap();
    let level = create_test_level(&db).await;
    let submission = create_test_submission(level, user, &db).await;
    create_test_submission(level, other_user, &db).await;

    let req = test::TestRequest::get()
        .uri(&format!("/classic/submissions/{submission}/queue"))
        .insert_header(("Authorization", format!("Bearer {token}")))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert!(resp.status().is_success());
    let body: serde_json::Value = read_body_json(resp).await;
    assert_eq!(body["position"].as_i64().unwrap(), 1);
    assert!(!body["priority"].as_bool().unwrap());
}

#[actix_web::test]
async fn priority_submission_queue_position_uses_priority_at() {
    let (app, db, auth, _) = init_test_app().await;
    let (user, _) = create_test_user(&db, None).await;
    let token = create_test_token(user, &auth.jwt_encoding_key).unwrap();
    let (_older_created, newer_created) =
        create_priority_queue_order_test_submissions(&db, user).await;

    let req = test::TestRequest::get()
        .uri(&format!("/classic/submissions/{newer_created}/queue"))
        .insert_header(("Authorization", format!("Bearer {token}")))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert!(resp.status().is_success());
    let body: serde_json::Value = read_body_json(resp).await;
    assert_eq!(body["position"].as_i64().unwrap(), 1);
    assert!(body["priority"].as_bool().unwrap());
}

#[actix_web::test]
async fn regular_submission_queue_position_still_uses_created_at() {
    let (app, db, auth, _) = init_test_app().await;
    let (user, _) = create_test_user(&db, None).await;
    let token = create_test_token(user, &auth.jwt_encoding_key).unwrap();
    let (older_created, _newer_created) =
        create_regular_queue_order_test_submissions(&db, user).await;

    let req = test::TestRequest::get()
        .uri(&format!("/classic/submissions/{older_created}/queue"))
        .insert_header(("Authorization", format!("Bearer {token}")))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert!(resp.status().is_success());
    let body: serde_json::Value = read_body_json(resp).await;
    assert_eq!(body["position"].as_i64().unwrap(), 1);
    assert!(!body["priority"].as_bool().unwrap());
}

#[actix_web::test]
async fn claim_priority_submission_uses_priority_at() {
    let (app, db, auth, _) = init_test_app().await;
    let (visible_reviewer, _) = create_test_full_reviewer(&db).await;
    let (submitter, _) = create_test_user(&db, None).await;
    let token = create_test_token(visible_reviewer, &auth.jwt_encoding_key).unwrap();
    let (_older_created, newer_created) =
        create_priority_queue_order_test_submissions(&db, submitter).await;

    let req = test::TestRequest::post()
        .uri("/classic/submissions/claim")
        .insert_header(("Authorization", format!("Bearer {token}")))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert!(resp.status().is_success());

    let body: serde_json::Value = read_body_json(resp).await;
    assert_eq!(body["id"].as_str().unwrap(), newer_created.to_string());
}

#[actix_web::test]
async fn claim_submission_without_raw_footage_permission_skips_raw_submissions() {
    let (app, db, auth, _) = init_test_app().await;
    let (reviewer, _) = create_test_user(&db, Some(Permission::SubmissionReview)).await;
    let (submitter, _) = create_test_user(&db, None).await;
    let token = create_test_token(reviewer, &auth.jwt_encoding_key).unwrap();

    let raw_level = create_test_level(&db).await;
    let non_raw_level = create_test_level(&db).await;

    let _raw_submission = create_test_submission(raw_level, submitter, &db).await;
    let non_raw_submission = create_test_submission(non_raw_level, submitter, &db).await;

    set_test_submission_raw_url(&db, non_raw_submission, None);

    let req = test::TestRequest::post()
        .uri("/classic/submissions/claim")
        .insert_header(("Authorization", format!("Bearer {token}")))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert!(resp.status().is_success());

    let body: serde_json::Value = read_body_json(resp).await;
    assert_eq!(body["id"].as_str().unwrap(), non_raw_submission.to_string());
}

#[actix_web::test]
async fn claim_submission_without_raw_footage_permission_returns_no_content_when_only_raw_available()
 {
    let (app, db, auth, _) = init_test_app().await;
    let (reviewer, _) = create_test_user(&db, Some(Permission::SubmissionReview)).await;
    let (submitter, _) = create_test_user(&db, None).await;
    let token = create_test_token(reviewer, &auth.jwt_encoding_key).unwrap();

    let level = create_test_level(&db).await;
    create_test_submission(level, submitter, &db).await;

    let req = test::TestRequest::post()
        .uri("/classic/submissions/claim")
        .insert_header(("Authorization", format!("Bearer {token}")))
        .to_request();
    let resp = test::call_service(&app, req).await;

    assert_eq!(resp.status(), StatusCode::NO_CONTENT);
    assert!(test::read_body(resp).await.is_empty());
}

#[actix_web::test]
async fn claim_submission_raw_claim_reviewer_can_claim_raw_submission() {
    let (app, db, auth, _) = init_test_app().await;
    let (raw_claim_reviewer, _) = create_test_user_with_permissions(
        &db,
        &[
            Permission::SubmissionReview,
            Permission::SubmissionEditWithRawFootage,
        ],
    )
    .await;
    let (submitter, _) = create_test_user(&db, None).await;
    let token = create_test_token(raw_claim_reviewer, &auth.jwt_encoding_key).unwrap();

    let level = create_test_level(&db).await;
    let submission = create_test_submission(level, submitter, &db).await;

    let req = test::TestRequest::post()
        .uri("/classic/submissions/claim")
        .insert_header(("Authorization", format!("Bearer {token}")))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert!(resp.status().is_success());

    let body: serde_json::Value = read_body_json(resp).await;
    assert_eq!(body["id"].as_str().unwrap(), submission.to_string());
}

#[actix_web::test]
async fn claim_settings() {
    let (app, db, auth, _) = init_test_app().await;
    let (reviewer, _) = create_test_full_reviewer(&db).await;
    let (admin, admin_name) = create_test_user(&db, Some(Permission::SubmissionStatusManage)).await;
    let (submitter, _) = create_test_user(&db, None).await;
    let token = create_test_token(reviewer, &auth.jwt_encoding_key).unwrap();
    let admin_token = create_test_token(admin, &auth.jwt_encoding_key).unwrap();
    let (raw, short) = create_regular_queue_order_test_submissions(&db, submitter).await;
    set_test_submission_raw_url(&db, short, None);
    let (priority_raw, priority_short) =
        create_priority_queue_order_test_submissions(&db, submitter).await;
    set_test_submission_raw_url(&db, priority_short, None);

    let req = test::TestRequest::get()
        .uri("/classic/submissions/settings")
        .insert_header(("Authorization", format!("Bearer {admin_token}")))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert_eq!(resp.status(), StatusCode::OK);
    let body: serde_json::Value = read_body_json(resp).await;
    assert_eq!(
        body,
        json!({"enabled": true, "full_queue_percentage": 100, "priority_percentage": 100, "updated_by": null})
    );

    let settings = json!({"enabled": false, "full_queue_percentage": 0, "priority_percentage": 0});
    let req = test::TestRequest::put()
        .uri("/classic/submissions/settings")
        .insert_header(("Authorization", format!("Bearer {admin_token}")))
        .set_json(&settings)
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert_eq!(resp.status(), StatusCode::OK);
    let body: serde_json::Value = read_body_json(resp).await;
    assert_eq!(
        body,
        json!({"enabled": false, "full_queue_percentage": 0, "priority_percentage": 0, "updated_by": {"id": admin, "username": admin_name, "global_name": admin_name}})
    );

    let req = test::TestRequest::get()
        .uri("/classic/submissions/status/")
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert_eq!(resp.status(), StatusCode::OK);
    let enabled: bool = read_body_json(resp).await;
    assert!(!enabled);

    let (other_admin, other_admin_name) =
        create_test_user(&db, Some(Permission::SubmissionStatusManage)).await;
    let other_admin_token = create_test_token(other_admin, &auth.jwt_encoding_key).unwrap();
    let req = test::TestRequest::put()
        .uri("/classic/submissions/settings")
        .insert_header(("Authorization", format!("Bearer {other_admin_token}")))
        .set_json(json!({"enabled": true}))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert_eq!(resp.status(), StatusCode::OK);

    let req = test::TestRequest::get()
        .uri("/classic/submissions/status/")
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert_eq!(resp.status(), StatusCode::OK);
    let enabled: bool = read_body_json(resp).await;
    assert!(enabled);

    let req = test::TestRequest::get()
        .uri("/classic/submissions/settings")
        .insert_header(("Authorization", format!("Bearer {admin_token}")))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert_eq!(resp.status(), StatusCode::OK);
    let body: serde_json::Value = read_body_json(resp).await;
    assert_eq!(
        body,
        json!({"enabled": true, "full_queue_percentage": 0, "priority_percentage": 0, "updated_by": {"id": other_admin, "username": other_admin_name, "global_name": other_admin_name}})
    );

    let req = test::TestRequest::put()
        .uri("/classic/submissions/settings")
        .insert_header(("Authorization", format!("Bearer {admin_token}")))
        .set_json(json!({"full_queue_percentage": 101, "priority_percentage": 0}))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert_error_response!(
        resp,
        StatusCode::BAD_REQUEST,
        Some("Claim percentages must be between 0 and 100")
    );

    let req = test::TestRequest::put()
        .uri("/classic/submissions/settings")
        .insert_header(("Authorization", format!("Bearer {token}")))
        .set_json(&settings)
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert_error_response!(
        resp,
        StatusCode::FORBIDDEN,
        Some(
            "You do not have the required permission (submission_status_manage) to access this endpoint"
        )
    );

    let req = test::TestRequest::post()
        .uri("/classic/submissions/claim")
        .insert_header(("Authorization", format!("Bearer {token}")))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert_eq!(resp.status(), StatusCode::OK);
    let body: SubmissionResolved = read_body_json(resp).await;
    assert_eq!(body.id, short);

    let req = test::TestRequest::post()
        .uri("/classic/submissions/claim")
        .insert_header(("Authorization", format!("Bearer {token}")))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert_eq!(resp.status(), StatusCode::OK);
    let body: SubmissionResolved = read_body_json(resp).await;
    assert_eq!(body.id, raw);

    let req = test::TestRequest::post()
        .uri("/classic/submissions/claim")
        .insert_header(("Authorization", format!("Bearer {token}")))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert_eq!(resp.status(), StatusCode::OK);
    let body: SubmissionResolved = read_body_json(resp).await;
    assert_eq!(body.id, priority_short);

    let req = test::TestRequest::post()
        .uri("/classic/submissions/claim")
        .insert_header(("Authorization", format!("Bearer {token}")))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert_eq!(resp.status(), StatusCode::OK);
    let body: SubmissionResolved = read_body_json(resp).await;
    assert_eq!(body.id, priority_raw);
}

#[actix_web::test]
async fn patch_submission_without_raw_footage_permission_cannot_edit_unclaimed_raw_submission() {
    let (app, db, auth, _) = init_test_app().await;
    let (reviewer, _) = create_test_user(&db, Some(Permission::SubmissionReview)).await;
    let (submitter, _) = create_test_user(&db, None).await;
    let token = create_test_token(reviewer, &auth.jwt_encoding_key).unwrap();

    let level = create_test_level(&db).await;
    let submission = create_test_submission(level, submitter, &db).await;

    let req = test::TestRequest::patch()
        .uri(&format!("/classic/submissions/{submission}"))
        .insert_header(("Authorization", format!("Bearer {token}")))
        .set_json(json!({"reviewer_notes": "Cannot review unclaimed raw footage"}))
        .to_request();
    let resp = test::call_service(&app, req).await;

    assert_error_response!(
        resp,
        StatusCode::FORBIDDEN,
        Some("You do not have permission to edit this submission."),
    );
}

#[actix_web::test]
async fn patch_submission_requires_claim_or_non_self_claimed_edit_permission_for_unclaimed_under_consideration_submission()
 {
    let (app, db, auth, _) = init_test_app().await;
    let (reviewer, _) = create_test_user(&db, Some(Permission::SubmissionReview)).await;
    let (submitter, _) = create_test_user(&db, None).await;
    let token = create_test_token(reviewer, &auth.jwt_encoding_key).unwrap();

    let level = create_test_level(&db).await;
    let submission = create_test_submission(level, submitter, &db).await;

    set_test_submission_raw_url_status_and_reviewer(
        &db,
        submission,
        None,
        SubmissionStatus::UnderConsideration,
        None,
    );

    let req = test::TestRequest::patch()
        .uri(&format!("/classic/submissions/{submission}"))
        .insert_header(("Authorization", format!("Bearer {token}")))
        .set_json(json!({"reviewer_notes": "Cannot edit unclaimed under consideration submission"}))
        .to_request();
    let resp = test::call_service(&app, req).await;

    assert_error_response!(
        resp,
        StatusCode::FORBIDDEN,
        Some("You do not have permission to edit this submission."),
    );
}

#[actix_web::test]
async fn patch_submission_assigned_reviewer_can_edit_claimed_submission_without_raw() {
    let (app, db, auth, _) = init_test_app().await;
    let (reviewer, _) = create_test_user(&db, Some(Permission::SubmissionReview)).await;
    let (submitter, _) = create_test_user(&db, None).await;
    let token = create_test_token(reviewer, &auth.jwt_encoding_key).unwrap();

    let level = create_test_level(&db).await;
    let submission = create_test_submission(level, submitter, &db).await;

    set_test_submission_raw_url_status_and_reviewer(
        &db,
        submission,
        None,
        SubmissionStatus::Claimed,
        Some(reviewer),
    );

    let req = test::TestRequest::patch()
        .uri(&format!("/classic/submissions/{submission}"))
        .insert_header(("Authorization", format!("Bearer {token}")))
        .set_json(json!({"reviewer_notes": "Reviewed by assigned reviewer"}))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert!(resp.status().is_success());

    let stored = get_test_submission(&db, submission);

    assert_eq!(stored.reviewer_id, Some(reviewer));
    assert_eq!(
        stored.reviewer_notes.as_deref(),
        Some("Reviewed by assigned reviewer")
    );
}

#[actix_web::test]
async fn patch_submission_requires_non_self_claimed_edit_permission_when_assigned_to_another_reviewer()
 {
    let (app, db, auth, _) = init_test_app().await;
    let (reviewer, _) = create_test_user(&db, Some(Permission::SubmissionReview)).await;
    let (other_reviewer, _) = create_test_user(&db, Some(Permission::SubmissionReview)).await;
    let (submitter, _) = create_test_user(&db, None).await;
    let token = create_test_token(reviewer, &auth.jwt_encoding_key).unwrap();

    let level = create_test_level(&db).await;
    let submission = create_test_submission(level, submitter, &db).await;

    set_test_submission_raw_url_status_and_reviewer(
        &db,
        submission,
        None,
        SubmissionStatus::Claimed,
        Some(other_reviewer),
    );

    let req = test::TestRequest::patch()
        .uri(&format!("/classic/submissions/{submission}"))
        .insert_header(("Authorization", format!("Bearer {token}")))
        .set_json(json!({"reviewer_notes": "Cannot edit others' claimed submissions"}))
        .to_request();
    let resp = test::call_service(&app, req).await;

    assert_error_response!(
        resp,
        StatusCode::FORBIDDEN,
        Some("You do not have permission to edit this submission."),
    );
}

#[actix_web::test]
async fn create_submission_without_non_self_claimed_permission_cannot_override_submitted_by() {
    let (app, db, auth, _) = init_test_app().await;
    let (reviewer, _) = create_test_user(&db, Some(Permission::SubmissionReview)).await;
    let (other_user, _) = create_test_user(&db, None).await;
    let token = create_test_token(reviewer, &auth.jwt_encoding_key).unwrap();
    let level_id = create_test_level(&db).await;

    let submission_data = json!({
        "level_id": level_id,
        "submitted_by": other_user,
        "video_url": "https://youtube.com/watch?v=xvFZjo5PgG0",
        "raw_url": "https://www.youtube.com/watch?v=xvFZjo5PgG0",
        "mobile": false
    });

    let req = test::TestRequest::post()
        .uri("/classic/submissions")
        .insert_header(("Authorization", format!("Bearer {token}")))
        .set_json(&submission_data)
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert!(resp.status().is_success(), "status is {}", resp.status());

    let body: serde_json::Value = read_body_json(resp).await;
    assert_eq!(body["submitted_by"], reviewer.to_string());
}

#[actix_web::test]
async fn patch_submission_user_patch_requires_changes() {
    let (app, db, auth, _) = init_test_app().await;
    let (user, _) = create_test_user(&db, None).await;
    let token = create_test_token(user, &auth.jwt_encoding_key).unwrap();
    let level = create_test_level(&db).await;
    let submission = create_test_submission(level, user, &db).await;

    let req = test::TestRequest::patch()
        .uri(&format!("/classic/submissions/{submission}"))
        .insert_header(("Authorization", format!("Bearer {token}")))
        .set_json(json!({}))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert_error_response!(
        resp,
        StatusCode::BAD_REQUEST,
        Some("No changes were provided!"),
    );
}

#[actix_web::test]
async fn patch_submission_user_patch_rejects_invalid_urls() {
    let (app, db, auth, _) = init_test_app().await;
    let (user, _) = create_test_user(&db, None).await;
    let token = create_test_token(user, &auth.jwt_encoding_key).unwrap();
    let level = create_test_level(&db).await;
    let submission = create_test_submission(level, user, &db).await;

    let req = test::TestRequest::patch()
        .uri(&format!("/classic/submissions/{submission}"))
        .insert_header(("Authorization", format!("Bearer {token}")))
        .set_json(json!({"video_url":"not a url"}))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert_error_response!(
        resp,
        StatusCode::BAD_REQUEST,
        Some("Invalid completion video URL: Malformed URL"),
    );

    let req = test::TestRequest::patch()
        .uri(&format!("/classic/submissions/{submission}"))
        .insert_header(("Authorization", format!("Bearer {token}")))
        .set_json(json!({"raw_url":"not a url"}))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert_error_response!(
        resp,
        StatusCode::BAD_REQUEST,
        Some("Invalid raw footage URL: Malformed URL"),
    );
}

#[actix_web::test]
async fn patch_submission_banned_submitter() {
    let (app, db, auth, _) = init_test_app().await;
    let (user, _) = create_test_user(&db, None).await;
    let token = create_test_token(user, &auth.jwt_encoding_key).unwrap();
    let level = create_test_level(&db).await;
    let submission = create_test_submission(level, user, &db).await;

    set_test_user_account_status(&db, user, AccountStatus::ListBanned).await;

    let req = test::TestRequest::patch()
        .uri(&format!("/classic/submissions/{submission}"))
        .insert_header(("Authorization", format!("Bearer {token}")))
        .set_json(json!({"video_url": "https://www.youtube.com/watch?v=banupdate11"}))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert_error_response!(
        resp,
        StatusCode::FORBIDDEN,
        Some("You have been banned from submitting records."),
    );
}

#[actix_web::test]
async fn patch_submission_legacy_level_allowed() {
    let (app, db, auth, _) = init_test_app().await;
    let (user, _) = create_test_user(&db, None).await;
    let token = create_test_token(user, &auth.jwt_encoding_key).unwrap();
    let level = create_test_level(&db).await;

    set_test_level_status(&db, level, LevelStatus::Legacy, Some(1)).await;

    let submission = create_test_submission(level, user, &db).await;
    let req = test::TestRequest::patch()
        .uri(&format!("/classic/submissions/{submission}"))
        .insert_header(("Authorization", format!("Bearer {token}")))
        .set_json(json!({"raw_url": "https://www.youtube.com/watch?v=rawupdate11"}))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert_eq!(resp.status(), StatusCode::OK);
    let body: serde_json::Value = read_body_json(resp).await;
    assert_eq!(body["id"], submission.to_string());
    assert_eq!(body["level_id"], level.to_string());
    assert_eq!(body["status"], "Pending");
    assert_eq!(
        body["raw_url"],
        "https://www.youtube.com/watch?v=rawupdate11"
    );
}

#[actix_web::test]
async fn patch_submission_under_review_rejected() {
    let (app, db, auth, _) = init_test_app().await;
    let (user, _) = create_test_user(&db, None).await;
    let token = create_test_token(user, &auth.jwt_encoding_key).unwrap();
    let level = create_test_level(&db).await;
    let submission = create_test_submission(level, user, &db).await;

    set_test_submission_status(&db, submission, SubmissionStatus::Claimed);

    let req = test::TestRequest::patch()
        .uri(&format!("/classic/submissions/{submission}"))
        .insert_header(("Authorization", format!("Bearer {token}")))
        .set_json(json!({"video_url": "https://www.youtube.com/watch?v=reviewed111"}))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert_error_response!(
        resp,
        StatusCode::CONFLICT,
        Some("This submission is currently being reviewed and cannot be edited."),
    );
}

#[actix_web::test]
async fn patch_resubmission_closed() {
    let (app, db, auth, _) = init_test_app().await;
    let (user, _) = create_test_user(&db, None).await;
    let token = create_test_token(user, &auth.jwt_encoding_key).unwrap();
    let level = create_test_level(&db).await;
    let submission = create_test_submission(level, user, &db).await;

    set_test_submission_status(&db, submission, SubmissionStatus::Accepted);

    disable_test_submissions(&db, user);

    let req = test::TestRequest::patch()
        .uri(&format!("/classic/submissions/{submission}"))
        .insert_header(("Authorization", format!("Bearer {token}")))
        .set_json(json!({"video_url": "https://www.youtube.com/watch?v=closed11111"}))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert_error_response!(
        resp,
        StatusCode::BAD_REQUEST,
        Some("Submissions are currently closed. You can only edit pending submissions."),
    );
}

#[actix_web::test]
async fn patch_submission_reviewer_patch_rejects_invalid_urls() {
    let (app, db, auth, _) = init_test_app().await;
    let (moderator, _) = create_test_full_reviewer(&db).await;
    let (user, _) = create_test_user(&db, None).await;
    let token = create_test_token(moderator, &auth.jwt_encoding_key).unwrap();
    let level = create_test_level(&db).await;
    let submission = create_test_submission(level, user, &db).await;

    let req = test::TestRequest::patch()
        .uri(&format!("/classic/submissions/{submission}"))
        .insert_header(("Authorization", format!("Bearer {token}")))
        .set_json(json!({"video_url": "not a url"}))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert_error_response!(
        resp,
        StatusCode::BAD_REQUEST,
        Some("Invalid completion video URL: Malformed URL"),
    );

    let req = test::TestRequest::patch()
        .uri(&format!("/classic/submissions/{submission}"))
        .insert_header(("Authorization", format!("Bearer {token}")))
        .set_json(json!({"raw_url": "not a url"}))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert_error_response!(
        resp,
        StatusCode::BAD_REQUEST,
        Some("Invalid raw footage URL: Malformed URL"),
    );
}

#[actix_web::test]
async fn patch_submission_mod_downgrades_for_own_submission() {
    let (app, db, auth, _) = init_test_app().await;
    let (moderator, _) = create_test_user(&db, Some(Permission::SubmissionReview)).await;
    let token = create_test_token(moderator, &auth.jwt_encoding_key).unwrap();
    let level = create_test_level(&db).await;
    let submission = create_test_submission(level, moderator, &db).await;

    let req = test::TestRequest::patch()
        .uri(&format!("/classic/submissions/{submission}"))
        .insert_header(("Authorization", format!("Bearer {token}")))
        .set_json(json!({
            "video_url": "https://www.youtube.com/watch?v=selfupdate1",
            "status": "Accepted",
            "reviewer_notes": "should be ignored",
        }))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert!(resp.status().is_success());

    let stored = get_test_submission(&db, submission);

    assert_eq!(stored.status, SubmissionStatus::Pending);
    assert!(stored.reviewer_notes.is_none());
}

#[actix_web::test]
async fn patch_submission_reviewer_patch_requires_changes() {
    let (app, db, auth, _) = init_test_app().await;
    let (moderator, _) = create_test_user(&db, Some(Permission::SubmissionReview)).await;
    let token = create_test_token(moderator, &auth.jwt_encoding_key).unwrap();
    let level = create_test_level(&db).await;
    let submission = create_test_submission(level, moderator, &db).await;

    // no changes
    let req = test::TestRequest::patch()
        .uri(&format!("/classic/submissions/{submission}"))
        .insert_header(("Authorization", format!("Bearer {token}")))
        .set_json(json!({}))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert_error_response!(
        resp,
        StatusCode::BAD_REQUEST,
        Some("No changes were provided!"),
    );
}

#[actix_web::test]
async fn post_submission_duplicate_level() {
    let (app, db, auth, _) = init_test_app().await;
    let (user, _) = create_test_user(&db, None).await;
    let token = create_test_token(user, &auth.jwt_encoding_key).unwrap();
    let level = create_test_level(&db).await;

    let submission_data = json!({
        "level_id": level,
        "video_url": "https://youtube.com/watch?v=dup11111111",
        "raw_url": "https://youtube.com/watch?v=dupraw11111",
        "mobile": false
    });

    let req = test::TestRequest::post()
        .uri("/classic/submissions")
        .insert_header(("Authorization", format!("Bearer {token}")))
        .set_json(&submission_data)
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert!(resp.status().is_success());

    let req = test::TestRequest::post()
        .uri("/classic/submissions")
        .insert_header(("Authorization", format!("Bearer {token}")))
        .set_json(&submission_data)
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert_error_response!(
        resp,
        StatusCode::CONFLICT,
        Some(
            "You already have a submission for this level; Please update your existing submission instead."
        ),
    );
}

#[actix_web::test]
async fn post_submission_legacy_level_rejected() {
    let (app, db, auth, _) = init_test_app().await;
    let (user, _) = create_test_user(&db, None).await;
    let token = create_test_token(user, &auth.jwt_encoding_key).unwrap();
    let level = create_test_level(&db).await;

    set_test_level_status(&db, level, LevelStatus::Legacy, Some(1)).await;

    let submission_data = json!({
        "level_id": level,
        "video_url": "https://youtube.com/watch?v=legacy11111",
        "raw_url": "https://youtube.com/watch?v=legacyraw11",
        "mobile": false
    });

    let req = test::TestRequest::post()
        .uri("/classic/submissions")
        .insert_header(("Authorization", format!("Bearer {token}")))
        .set_json(&submission_data)
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert_error_response!(
        resp,
        StatusCode::UNPROCESSABLE_ENTITY,
        Some("This level is on the legacy list and is not accepting records."),
    );
}

#[actix_web::test]
async fn post_submission_level_missing() {
    let (app, db, auth, _) = init_test_app().await;
    let (user, _) = create_test_user(&db, None).await;
    let token = create_test_token(user, &auth.jwt_encoding_key).unwrap();

    let submission_data = json!({
        "level_id": Uuid::new_v4(),
        "video_url": "https://youtube.com/watch?v=missing1111",
        "raw_url": "https://youtube.com/watch?v=missingraw1",
        "mobile": false
    });

    let req = test::TestRequest::post()
        .uri("/classic/submissions")
        .insert_header(("Authorization", format!("Bearer {token}")))
        .set_json(&submission_data)
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert_error_response!(
        resp,
        StatusCode::NOT_FOUND,
        Some("Could not find this level"),
    );
}

#[actix_web::test]
async fn post_submission_closed() {
    let (app, db, auth, _) = init_test_app().await;
    let (user, _) = create_test_user(&db, None).await;
    let token = create_test_token(user, &auth.jwt_encoding_key).unwrap();
    let level = create_test_level(&db).await;

    let submission_data = json!({
        "level_id": level,
        "video_url": "https://youtube.com/watch?v=closed11111",
        "raw_url": "https://youtube.com/watch?v=closedraw11",
        "mobile": false
    });

    disable_test_submissions(&db, user);

    let req = test::TestRequest::post()
        .uri("/classic/submissions")
        .insert_header(("Authorization", format!("Bearer {token}")))
        .set_json(&submission_data)
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert_error_response!(
        resp,
        StatusCode::FORBIDDEN,
        Some("Submissions are currently disabled"),
    );
}

#[actix_web::test]
async fn delete_submission_requires_ownership_without_review_permission() {
    let (app, db, auth, _) = init_test_app().await;
    let (owner, _) = create_test_user(&db, None).await;
    let (other_user, _) = create_test_user(&db, None).await;
    let owner_submission = create_test_submission(create_test_level(&db).await, owner, &db).await;
    let other_token = create_test_token(other_user, &auth.jwt_encoding_key).unwrap();

    let req = test::TestRequest::delete()
        .uri(&format!("/classic/submissions/{owner_submission}"))
        .insert_header(("Authorization", format!("Bearer {other_token}")))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert!(resp.status().is_success());

    let still_exists = get_test_submission_optional(&db, owner_submission).is_some();
    assert!(still_exists);
}

#[actix_web::test]
async fn accept_submission() {
    let (app, db, auth, _) = init_test_app().await;

    let (user_id, _) = create_test_user(&db, None).await;
    let (moderator_id, _) = create_test_full_reviewer(&db).await;
    let token =
        create_test_token(moderator_id, &auth.jwt_encoding_key).expect("Failed to generate token");
    let level_id = create_test_level(&db).await;

    let submission: Uuid = create_test_submission(level_id, user_id, &db).await;

    let accept_data = json!({"status": "Accepted", "reviewer_notes": "GG!"});

    let req = test::TestRequest::patch()
        .uri(format!("/classic/submissions/{submission}").as_str())
        .insert_header(("Authorization", format!("Bearer {token}")))
        .set_json(&accept_data)
        .to_request();

    let resp = test::call_service(&app, req).await;
    assert!(
        resp.status().is_success(),
        "status of req is {}",
        resp.status()
    );

    get_test_record_for_level_and_user(&db, level_id, user_id);

    let accepted_submission = get_test_submission(&db, submission);

    assert_eq!(
        accepted_submission.status,
        SubmissionStatus::Accepted,
        "Submission status is not Accepted!"
    );

    assert_eq!(
        accepted_submission.reviewer_notes.unwrap(),
        accept_data["reviewer_notes"].as_str().unwrap(),
        "Reviewer notes do not match!"
    );

    let history_entry = latest_test_submission_history(&db, submission);

    assert_eq!(
        history_entry.status,
        SubmissionStatus::Accepted,
        "Submission history status is not Accepted!"
    );

    assert_eq!(
        history_entry.reviewer_notes.unwrap(),
        accept_data["reviewer_notes"].as_str().unwrap(),
        "Submission history reviewer notes do not match!"
    );
}

#[actix_web::test]
async fn clan_notifications() {
    let (app, db, auth, _) = init_test_app().await;
    let (reviewer, _) = create_test_full_reviewer(&db).await;
    let token = create_test_token(reviewer, &auth.jwt_encoding_key).unwrap();
    let clan = create_test_clan(&db).await;
    let other_clan = create_test_clan(&db).await;
    let (submitter, _) = create_test_user(&db, None).await;
    let (next_submitter, _) = create_test_user(&db, None).await;
    let (new_only, _) = create_test_user(&db, None).await;
    let (all, _) = create_test_user(&db, None).await;
    let (none, _) = create_test_user(&db, None).await;
    let (default, _) = create_test_user(&db, None).await;
    let (outsider, _) = create_test_user(&db, None).await;
    for user in [submitter, next_submitter, new_only, all, none, default] {
        create_test_clan_member(&db, clan, user, 0).await;
    }
    create_test_clan_member(&db, other_clan, outsider, 0).await;
    for (user, setting) in [
        (submitter, ClanNotifications::All),
        (next_submitter, ClanNotifications::None),
        (new_only, ClanNotifications::NewOnly),
        (all, ClanNotifications::All),
        (none, ClanNotifications::None),
        (outsider, ClanNotifications::All),
    ] {
        set_test_clan_notifications(&db, user, setting);
    }

    let level = create_test_level(&db).await;

    create_test_record(&db, outsider, level).await;
    let first = create_test_submission(level, submitter, &db).await;

    // only accepted should trigger for other clan members
    for status in ["UnderConsideration", "Denied"] {
        let req = test::TestRequest::patch()
            .uri(&format!("/classic/submissions/{first}"))
            .insert_header(("Authorization", format!("Bearer {token}")))
            .set_json(json!({"status": status}))
            .to_request();
        let resp = test::call_service(&app, req).await;
        assert_eq!(resp.status(), StatusCode::OK);
        for user in [next_submitter, new_only, all, none, default, outsider] {
            assert_eq!(count_test_notifications(&db, user), 0);
        }
    }

    // accepting it should trigger clan members with all/new only
    let req = test::TestRequest::patch()
        .uri(&format!("/classic/submissions/{first}"))
        .insert_header(("Authorization", format!("Bearer {token}")))
        .set_json(json!({"status": "Accepted"}))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert_eq!(resp.status(), StatusCode::OK);
    assert_eq!(count_test_notifications(&db, submitter), 3);
    for (user, count) in [
        (new_only, 1),
        (all, 1),
        (none, 0),
        (default, 0),
        (outsider, 0),
    ] {
        assert_eq!(count_test_notifications(&db, user), count);
    }
    let notes =
        Notification::find_all_me_notifications(&mut db.connection().unwrap(), new_only).unwrap();
    let note = notes.first().unwrap();
    assert!(matches!(note.notification_type, NotificationType::Success));
}

#[actix_web::test]
async fn deny_submission() {
    let (app, db, auth, _) = init_test_app().await;

    let (user_id, _) = create_test_user(&db, None).await;
    let (moderator_id, _) = create_test_full_reviewer(&db).await;
    let token =
        create_test_token(moderator_id, &auth.jwt_encoding_key).expect("Failed to generate token");
    let level_id = create_test_level(&db).await;

    let submission: Uuid = create_test_submission(level_id, user_id, &db).await;

    let deny_data = json!({"status": "Denied", "reviewer_notes": "No Cheat Indicator:tm:"});

    let req = test::TestRequest::patch()
        .uri(format!("/classic/submissions/{submission}").as_str())
        .insert_header(("Authorization", format!("Bearer {token}")))
        .set_json(&deny_data)
        .to_request();

    let resp = test::call_service(&app, req).await;
    assert!(
        resp.status().is_success(),
        "status of req is {}",
        resp.status()
    );

    let denied_submission = get_test_submission(&db, submission);
    assert_eq!(
        denied_submission.status,
        SubmissionStatus::Denied,
        "Submission status is not Denied!"
    );

    assert_eq!(
        denied_submission.reviewer_notes.unwrap(),
        deny_data["reviewer_notes"].as_str().unwrap(),
        "Reviewer notes do not match!"
    );

    let history_entry = latest_test_submission_history(&db, submission);

    assert_eq!(
        history_entry.status,
        SubmissionStatus::Denied,
        "Submission history status is not Denied!"
    );

    assert_eq!(
        history_entry.reviewer_notes.unwrap(),
        deny_data["reviewer_notes"].as_str().unwrap(),
        "Submission history reviewer notes do not match!"
    );
}

#[actix_web::test]
async fn submission_under_consideration() {
    let (app, db, auth, _) = init_test_app().await;

    let (user_id, _) = create_test_user(&db, None).await;
    let (moderator_id, _) = create_test_full_reviewer(&db).await;
    let token =
        create_test_token(moderator_id, &auth.jwt_encoding_key).expect("Failed to generate token");
    let level_id = create_test_level(&db).await;

    let submission: Uuid = create_test_submission(level_id, user_id, &db).await;

    let under_consideration_data = json!({"status": "UnderConsideration", "reviewer_notes": "No way SpaceUK is hacking right guys"});

    let req = test::TestRequest::patch()
        .uri(format!("/classic/submissions/{submission}").as_str())
        .insert_header(("Authorization", format!("Bearer {token}")))
        .set_json(&under_consideration_data)
        .to_request();

    let resp = test::call_service(&app, req).await;
    assert!(
        resp.status().is_success(),
        "status of req is {}",
        resp.status()
    );

    let uc_submission = get_test_submission(&db, submission);

    assert_eq!(
        uc_submission.status,
        SubmissionStatus::UnderConsideration,
        "Submission status is not UnderConsideration!"
    );

    assert_eq!(
        uc_submission.reviewer_notes.unwrap(),
        under_consideration_data["reviewer_notes"].as_str().unwrap(),
        "Reviewer notes do not match!"
    );

    let history_entry = latest_test_submission_history(&db, submission);

    assert_eq!(
        history_entry.status,
        SubmissionStatus::UnderConsideration,
        "Submission history status is not UnderConsideration!"
    );

    assert_eq!(
        history_entry.reviewer_notes.unwrap(),
        under_consideration_data["reviewer_notes"].as_str().unwrap(),
        "Submission history reviewer notes do not match!"
    );
}

#[actix_web::test]
async fn submission_under_review_sends_websocket_notification() {
    let (app, db, auth, notify_tx) = init_test_app().await;

    let (user_id, _) = create_test_user(&db, None).await;
    let (moderator_id, _) = create_test_full_reviewer(&db).await;
    let token =
        create_test_token(moderator_id, &auth.jwt_encoding_key).expect("Failed to generate token");
    let level_id = create_test_level(&db).await;
    let submission: Uuid = create_test_submission(level_id, user_id, &db).await;
    let mut rx = notify_tx.subscribe();

    let req = test::TestRequest::patch()
        .uri(format!("/classic/submissions/{submission}").as_str())
        .insert_header(("Authorization", format!("Bearer {token}")))
        .set_json(json!({"status": "UnderReview"}))
        .to_request();

    let resp = test::call_service(&app, req).await;
    assert!(
        resp.status().is_success(),
        "status of req is {}",
        resp.status()
    );

    let notification = timeout(Duration::from_secs(1), rx.recv())
        .await
        .expect("Timed out waiting for websocket notification")
        .expect("Failed to receive websocket notification");

    assert_eq!(notification.notification_type, "SUBMISSION_UNDER_REVIEW");
    assert_eq!(
        notification.data["id"].as_str().unwrap(),
        submission.to_string()
    );
    assert_eq!(
        notification.data["reviewer_id"].as_str().unwrap(),
        moderator_id.to_string()
    );
}

#[actix_web::test]
async fn cannot_edit_after_submission_locked() {
    let (app, db, auth, _) = init_test_app().await;

    let (user_id, _) = create_test_user(&db, None).await;
    let (moderator_id, _) = create_test_full_reviewer(&db).await;
    let user_token =
        create_test_token(user_id, &auth.jwt_encoding_key).expect("Failed to generate token");
    let moderator_token =
        create_test_token(moderator_id, &auth.jwt_encoding_key).expect("Failed to generate token");
    let level_id = create_test_level(&db).await;

    let submission: Uuid = create_test_submission(level_id, user_id, &db).await;

    let locked_data = json!({"locked": true,});

    let lock_req = test::TestRequest::patch()
        .uri(format!("/classic/submissions/{submission}").as_str())
        .insert_header(("Authorization", format!("Bearer {moderator_token}")))
        .set_json(&locked_data)
        .to_request();

    let resp = test::call_service(&app, lock_req).await;
    assert!(
        resp.status().is_success(),
        "status of req is {}",
        resp.status()
    );

    let edit_data = json!({"video_url": "https://youtube.com/watch?v=11111111111",});

    let edit_req = test::TestRequest::patch()
        .uri(format!("/classic/submissions/{submission}").as_str())
        .insert_header(("Authorization", format!("Bearer {user_token}")))
        .set_json(&edit_data)
        .to_request();

    let resp = test::call_service(&app, edit_req).await;
    assert_error_response!(
        resp,
        StatusCode::FORBIDDEN,
        Some("This submission has been locked and cannot be edited"),
    );
}

#[actix_web::test]
async fn increment_shift() {
    let (app, db, auth, _) = init_test_app().await;
    let (submitter_id, _) = create_test_user(&db, None).await;
    let (mod_id, _) = create_test_full_reviewer(&db).await;
    let token_mod = create_test_token(mod_id, &auth.jwt_encoding_key).unwrap();
    let shift_id = create_test_shift(&db, mod_id, true).await;
    let level = create_test_level(&db).await;
    create_test_submission(level, submitter_id, &db).await;

    let req = test::TestRequest::post()
        .uri("/classic/submissions/claim")
        .insert_header(("Authorization", format!("Bearer {token_mod}")))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert!(resp.status().is_success());
    let body: serde_json::Value = read_body_json(resp).await;
    let sub_id = body["id"].as_str().unwrap().parse::<Uuid>().unwrap();

    let accept_data = json!({"status": "Accepted", "reviewer_notes":"ok"});
    let req = test::TestRequest::patch()
        .uri(&format!("/classic/submissions/{sub_id}"))
        .insert_header(("Authorization", format!("Bearer {token_mod}")))
        .set_json(&accept_data)
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert!(resp.status().is_success());

    let count = get_test_shift(&db, shift_id).completed_count;
    assert_eq!(count, 1);
    assert_eq!(
        latest_test_submission_history(&db, sub_id).reviewed_via_claim,
        Some(true)
    );
}

#[actix_web::test]
async fn shift_only_counts_reviews_on_same_list() {
    let (app, db, auth, _) = init_test_app().await;
    let (submitter_id, _) = create_test_user(&db, None).await;
    let (mod_id, _) = create_test_full_reviewer(&db).await;
    let token_mod = create_test_token(mod_id, &auth.jwt_encoding_key).unwrap();
    let platformer_shift_id =
        create_test_shift_for_list(&db, mod_id, true, crate::list::List::Platformer).await;
    let level = create_test_level(&db).await;
    create_test_submission(level, submitter_id, &db).await;

    let req = test::TestRequest::post()
        .uri("/classic/submissions/claim")
        .insert_header(("Authorization", format!("Bearer {token_mod}")))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert!(resp.status().is_success());
    let body: serde_json::Value = read_body_json(resp).await;
    let sub_id = body["id"].as_str().unwrap().parse::<Uuid>().unwrap();

    let accept_data = json!({"status": "Accepted", "reviewer_notes":"ok"});
    let req = test::TestRequest::patch()
        .uri(&format!("/classic/submissions/{sub_id}"))
        .insert_header(("Authorization", format!("Bearer {token_mod}")))
        .set_json(&accept_data)
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert!(resp.status().is_success());

    assert_eq!(get_test_shift(&db, platformer_shift_id).completed_count, 0);
}

#[actix_web::test]
async fn manual_claims_do_not_count_as_queue_reviews() {
    let (app, db, auth, _) = init_test_app().await;
    let (submitter_id, _) = create_test_user(&db, None).await;
    let (reviewer_id, _) = create_test_full_reviewer(&db).await;
    let token = create_test_token(reviewer_id, &auth.jwt_encoding_key).unwrap();
    let level = create_test_level(&db).await;
    let submission = create_test_submission(level, submitter_id, &db).await;
    let uri = format!("/classic/submissions/{submission}");

    let claim = test::TestRequest::patch()
        .uri(&uri)
        .insert_header(("Authorization", format!("Bearer {token}")))
        .set_json(json!({"status": "Claimed"}))
        .to_request();
    assert_eq!(
        test::call_service(&app, claim).await.status(),
        StatusCode::OK
    );

    let deny = test::TestRequest::patch()
        .uri(&uri)
        .insert_header(("Authorization", format!("Bearer {token}")))
        .set_json(json!({"status": "Denied"}))
        .to_request();
    assert_eq!(
        test::call_service(&app, deny).await.status(),
        StatusCode::OK
    );

    let decision = latest_test_submission_history(&db, submission);
    assert_eq!(decision.status, SubmissionStatus::Denied);
    assert_eq!(decision.reviewed_via_claim, Some(false));
}

#[actix_web::test]
async fn shift_completes() {
    let (app, db, auth, _) = init_test_app().await;
    let (submitter_id, _) = create_test_user(&db, None).await;
    let (mod_id, _) = create_test_full_reviewer(&db).await;
    let token = create_test_token(mod_id, &auth.jwt_encoding_key).unwrap();
    let shift_id = create_test_shift(&db, mod_id, true).await;
    set_test_shift_target_count(&db, shift_id, 1).await;
    let level = create_test_level(&db).await;
    create_test_submission(level, submitter_id, &db).await;

    let req = test::TestRequest::post()
        .uri("/classic/submissions/claim")
        .insert_header(("Authorization", format!("Bearer {token}")))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert!(resp.status().is_success());
    let body: serde_json::Value = read_body_json(resp).await;
    let sub_id = body["id"].as_str().unwrap();

    let req = test::TestRequest::patch()
        .uri(&format!("/classic/submissions/{sub_id}"))
        .insert_header(("Authorization", format!("Bearer {token}")))
        .set_json(json!({"status": "Accepted"}))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert!(resp.status().is_success());

    let status = get_test_shift(&db, shift_id).status;
    assert_eq!(status, ShiftStatus::Completed);
}

#[actix_web::test]
async fn reviewer_submission_can_set_reviewer_fields_for_other_users() {
    let (app, db, auth, _) = init_test_app().await;

    let (reviewer_id, _) = create_test_full_reviewer(&db).await;
    let (other_user_id, _) = create_test_user(&db, None).await;
    let reviewer_token =
        create_test_token(reviewer_id, &auth.jwt_encoding_key).expect("Failed to generate token");

    let other_level = create_test_level(&db).await;
    let reviewer_level = create_test_level(&db).await;

    let other_submission = json!({
        "submitted_by": other_user_id,
        "level_id": other_level,
        "video_url": "https://www.youtube.com/watch?v=other111111",
        "raw_url": "https://www.youtube.com/watch?v=otherraw111",
        "mobile": false,
        "status": "UnderConsideration",
        "reviewer_notes": "Initial review notes",
    });

    let other_req = test::TestRequest::post()
        .uri("/classic/submissions")
        .insert_header(("Authorization", format!("Bearer {reviewer_token}")))
        .set_json(&other_submission)
        .to_request();

    let other_resp = test::call_service(&app, other_req).await;
    assert!(
        other_resp.status().is_success(),
        "status is {}",
        other_resp.status()
    );
    let other_body: serde_json::Value = read_body_json(other_resp).await;

    let other_submission_id = Uuid::parse_str(other_body["id"].as_str().unwrap())
        .expect("Response missing submission id");

    let stored_other_submission = get_test_submission(&db, other_submission_id);

    assert_eq!(
        stored_other_submission.status,
        SubmissionStatus::UnderConsideration,
        "Reviewer provided status should be applied for other users",
    );
    assert_eq!(
        stored_other_submission.reviewer_notes.as_deref(),
        Some("Initial review notes"),
        "Reviewer notes should be stored for other users",
    );

    let reviewer_submission = json!({
        "level_id": reviewer_level,
        "video_url": "https://www.youtube.com/watch?v=self1111111",
        "raw_url": "https://www.youtube.com/watch?v=selfraw1111",
        "mobile": false,
        "status": "Accepted",
        "reviewer_notes": "Should not be applied",
    });

    let reviewer_req = test::TestRequest::post()
        .uri("/classic/submissions")
        .insert_header(("Authorization", format!("Bearer {reviewer_token}")))
        .set_json(&reviewer_submission)
        .to_request();

    let reviewer_resp = test::call_service(&app, reviewer_req).await;
    assert!(
        reviewer_resp.status().is_success(),
        "status is {}",
        reviewer_resp.status()
    );
    let reviewer_body: serde_json::Value = read_body_json(reviewer_resp).await;

    let reviewer_submission_id = Uuid::parse_str(reviewer_body["id"].as_str().unwrap())
        .expect("Response missing reviewer submission id");

    let stored_reviewer_submission = get_test_submission(&db, reviewer_submission_id);

    assert_eq!(
        stored_reviewer_submission.status,
        SubmissionStatus::Pending,
        "Reviewer status should be ignored on own submissions",
    );
    assert!(
        stored_reviewer_submission.reviewer_notes.is_none(),
        "Reviewer notes should be ignored on own submissions",
    );
}

#[actix_web::test]
#[serial]
async fn accept_submission_triggers_record_timestamp_fetch_from_youtube() {
    let server = MockServer::start_async().await;
    mock_google_token_endpoint(&server, 3600, "test_access").await;

    let yt_mock =
        mock_youtube_videos_endpoint(&server, "xvFZjo5PgG0", "2009-10-25T06:57:33Z").await;

    let google_auth = test_oauth_context(OAuthProvider::Google, &server.base_url());

    let providers_app_state = Arc::new(ProvidersAppState::new(
        ProviderRegistry::new(vec![Arc::new(YouTubeProvider) as Arc<dyn Provider>]),
        ProviderContext {
            http: reqwest::Client::new(),
            db: None,
            discord_auth: None,
            google_auth: Some(Arc::new(google_auth)),
            patreon_auth: None,
            twitch_auth: None,
        },
    ));

    let (app, db, auth, _) = init_test_app_with_providers(providers_app_state).await;
    seed_oauth_token(&db, OAuthProvider::Google, Some("refresh_a"));

    let (submitter_id, _) = create_test_user(&db, None).await;
    let submitter_token = create_test_token(submitter_id, &auth.jwt_encoding_key).unwrap();

    let (moderator_id, _) = create_test_full_reviewer(&db).await;
    let moderator_token = create_test_token(moderator_id, &auth.jwt_encoding_key).unwrap();

    let level_id = create_test_level(&db).await;

    let submission_data = json!({
        "level_id": level_id,
        "video_url": "https://youtube.com/watch?v=xvFZjo5PgG0",
        "raw_url": "https://youtube.com/watch?v=xvFZjo5PgG0",
        "mobile": false,
    });

    let create_req = actix_web::test::TestRequest::post()
        .uri("/classic/submissions")
        .insert_header(("Authorization", format!("Bearer {submitter_token}")))
        .set_json(&submission_data)
        .to_request();

    let create_resp = actix_web::test::call_service(&app, create_req).await;
    assert!(
        create_resp.status().is_success(),
        "create submission status is {}",
        create_resp.status()
    );
    let created_body: serde_json::Value = read_body_json(create_resp).await;
    let submission_id = Uuid::parse_str(
        created_body["id"]
            .as_str()
            .expect("submission must have id"),
    )
    .expect("submission id must be uuid");

    let accept_data = json!({ "status": "Accepted", "reviewer_notes": "ok" });

    let accept_resp = actix_web::test::call_service(
        &app,
        actix_web::test::TestRequest::patch()
            .uri(&format!("/classic/submissions/{submission_id}"))
            .insert_header(("Authorization", format!("Bearer {moderator_token}")))
            .set_json(&accept_data)
            .to_request(),
    )
    .await;
    assert!(
        accept_resp.status().is_success(),
        "accept submission status is {}",
        accept_resp.status()
    );

    let record = get_test_record_for_level_and_user(&db, level_id, submitter_id);
    let created_at = record.created_at;

    let expected: DateTime<Utc> = "2009-10-25T06:57:33Z".parse().unwrap();

    let mut last_seen: Option<DateTime<Utc>> = None;
    let mut ok = false;

    for _ in 0..40 {
        let achieved_at = get_test_record(&db, record.id).achieved_at;

        last_seen = Some(achieved_at);

        if achieved_at == expected {
            ok = true;
            break;
        }

        sleep(Duration::from_millis(50)).await;
    }

    assert!(
        ok,
        "achieved_at never updated to expected value; created_at={created_at}, last_seen={last_seen:?}"
    );

    assert_eq!(yt_mock.calls_async().await, 1);
}

#[actix_web::test]
async fn patch_submission_requires_claim_or_non_self_claimed_edit_permission() {
    let (app, db, auth, _) = init_test_app().await;

    let (submitter_id, _) = create_test_user(&db, None).await;
    let (mod_id, _) = create_test_user(&db, Some(Permission::SubmissionReview)).await;
    let mod_token =
        create_test_token(mod_id, &auth.jwt_encoding_key).expect("Failed to generate token");
    let (elevated_id, _) = create_test_full_reviewer(&db).await;
    let elevated_token =
        create_test_token(elevated_id, &auth.jwt_encoding_key).expect("Failed to generate token");

    let level_1 = create_test_level(&db).await;
    let level_2 = create_test_level(&db).await;

    let submission_1 = create_test_submission(level_1, submitter_id, &db).await;
    let submission_2 = create_test_submission(level_2, submitter_id, &db).await;

    set_test_submissions_raw_url(&db, vec![submission_1, submission_2], None);

    let patch_data = json!({
        "status": "Accepted"
    });

    let req = test::TestRequest::patch()
        .uri(&format!("/classic/submissions/{submission_1}"))
        .insert_header(("Authorization", format!("Bearer {mod_token}")))
        .set_json(&patch_data)
        .to_request();

    let resp = test::call_service(&app, req).await;

    assert_error_response!(
        resp,
        StatusCode::FORBIDDEN,
        Some("You do not have permission to edit this submission."),
    );

    set_test_submission_raw_url_status_and_reviewer(
        &db,
        submission_1,
        None,
        SubmissionStatus::Claimed,
        Some(mod_id),
    );

    let req = test::TestRequest::patch()
        .uri(&format!("/classic/submissions/{submission_1}"))
        .insert_header(("Authorization", format!("Bearer {mod_token}")))
        .set_json(&patch_data)
        .to_request();

    let resp = test::call_service(&app, req).await;

    assert!(resp.status().is_success(), "status is {}", resp.status());

    let body: serde_json::Value = read_body_json(resp).await;

    assert_eq!(body["status"], "Accepted");

    let req = test::TestRequest::patch()
        .uri(&format!("/classic/submissions/{submission_2}"))
        .insert_header(("Authorization", format!("Bearer {elevated_token}")))
        .set_json(&patch_data)
        .to_request();

    let resp = test::call_service(&app, req).await;

    assert!(resp.status().is_success(), "status is {}", resp.status());

    let body: serde_json::Value = read_body_json(resp).await;

    assert_eq!(body["status"], "Accepted");
}

#[test]
fn completion_time_matches_selected_list() {
    use crate::list::{List, submissions::Submission};

    Submission::validate_completion_time(List::Classic, None).unwrap();
    assert!(Submission::validate_completion_time(List::Classic, Some(1234)).is_err());
    Submission::validate_completion_time(List::Platformer, Some(1234)).unwrap();
    assert!(Submission::validate_completion_time(List::Platformer, None).is_err());
}

#[test]
fn completion_time_patch_distinguishes_omitted_and_null() {
    use crate::list::submissions::patch::SubmissionPatchMod;

    let omitted: SubmissionPatchMod = serde_json::from_value(json!({})).unwrap();
    let cleared: SubmissionPatchMod =
        serde_json::from_value(json!({"completion_time": null})).unwrap();
    let provided: SubmissionPatchMod =
        serde_json::from_value(json!({"completion_time": 1234})).unwrap();
    assert_eq!(omitted.completion_time, None);
    assert_eq!(cleared.completion_time, Some(None));
    assert_eq!(provided.completion_time, Some(Some(1234)));
}

#[test]
fn submission_response_omits_absent_completion_time() {
    use crate::list::submissions::Submission;

    let value = json!({
        "id": Uuid::nil(), "level_id": Uuid::nil(), "submitted_by": Uuid::nil(),
        "mobile": false, "custom_copy_id": null, "video_url": "https://example.com/video",
        "raw_url": null, "mod_menu": null, "status": "Pending", "reviewer_id": null,
        "priority": false, "priority_at": "2026-01-01T00:00:00Z", "reviewer_notes": null,
        "private_reviewer_notes": null, "locked": false, "user_notes": null,
        "created_at": "2026-01-01T00:00:00Z", "updated_at": "2026-01-01T00:00:00Z"
    });
    let mut submission: Submission = serde_json::from_value(value).unwrap();
    assert!(
        serde_json::to_value(&submission)
            .unwrap()
            .get("completion_time")
            .is_none()
    );
    submission.completion_time = Some(1234);
    assert_eq!(
        serde_json::to_value(&submission).unwrap()["completion_time"],
        1234
    );
}
