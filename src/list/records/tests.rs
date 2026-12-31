#[cfg(test)]
use {
    crate::{
        auth::{Permission, create_test_token, oauth::OAuthProvider},
        list::{
            List,
            levels::test_utils::{
                create_test_level, create_test_level_for_list, create_test_level_with_record,
                create_test_level_with_record_for_list,
            },
            records::test_utils::{
                create_test_record, create_test_record_for_list,
                create_two_test_records_with_different_timestamps,
                create_two_test_records_with_different_timestamps_for_list, get_test_record,
                set_test_record_completion_time, set_test_record_mobile,
                set_test_record_verification,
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
        schema::records,
        {test_utils::*, users::test_utils::create_test_user},
    },
    actix_http::StatusCode,
    actix_web::test::{self, read_body_json},
    chrono::prelude::TimeZone as _,
    chrono::{DateTime, Utc},
    diesel::{ExpressionMethods as _, QueryDsl as _, RunQueryDsl as _},
    httpmock::prelude::*,
    serde_json::json,
    serial_test::serial,
    std::sync::Arc,
};

#[actix_web::test]
async fn create_record() {
    let (app, db, auth, _) = init_test_app().await;
    let (user_id, _) = create_test_user(&db, None).await;
    let (moderator_id, _) = create_test_user(&db, Some(Permission::RecordModify)).await;
    let token =
        create_test_token(moderator_id, &auth.jwt_encoding_key).expect("Failed to generate token");
    let level = create_test_level(&db).await;

    let record_data = json!({
        "submitted_by": user_id.to_string(),
        "mobile": false,
        "level_id": level.to_string(),
        "video_url": "https://youtube.com/watch?v=xvFZjo5PgG0",
        "is_verification": false,
        "raw_url": "https://youtube.com/watch?v=xvFZjo5PgG0",
    });

    let req = test::TestRequest::post()
        .uri("/classic/records")
        .insert_header(("Authorization", format!("Bearer {token}")))
        .set_json(&record_data)
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert!(resp.status().is_success(), "status is {}", resp.status());
    let body: serde_json::Value = read_body_json(resp).await;

    assert_eq!(
        body["submitted_by"].as_str().unwrap(),
        user_id.to_string().as_str(),
        "Names do not match!"
    );
    assert_eq!(body["completion_time_verified"], false);
}

#[actix_web::test]
async fn create_self_record_fails() {
    let (app, db, auth, _) = init_test_app().await;
    let (user_id, _) = create_test_user(&db, Some(Permission::RecordModify)).await;
    let token =
        create_test_token(user_id, &auth.jwt_encoding_key).expect("Failed to generate token");
    let level = create_test_level(&db).await;

    let record_data = json!({
        "submitted_by": user_id.to_string(),
        "mobile": false,
        "level_id": level.to_string(),
        "video_url": "https://youtube.com/watch?v=xvFZjo5PgG0",
        "is_verification": false,
        "raw_url": "https://youtube.com/watch?v=xvFZjo5PgG0",
    });

    let req = test::TestRequest::post()
        .uri("/classic/records")
        .insert_header(("Authorization", format!("Bearer {token}")))
        .set_json(&record_data)
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert_error_response!(
        resp,
        StatusCode::FORBIDDEN,
        Some("You cannot create records for yourself"),
    );
}

#[actix_web::test]
async fn get_record_list() {
    let (app, db, auth, _) = init_test_app().await;
    let (user_id, _) = create_test_user(&db, Some(Permission::RecordModify)).await;
    let token =
        create_test_token(user_id, &auth.jwt_encoding_key).expect("Failed to generate token");

    create_test_level_with_record(&db, user_id).await;

    let req = test::TestRequest::get()
        .uri("/classic/records")
        .insert_header(("Authorization", format!("Bearer {token}")))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert!(resp.status().is_success(), "status is {}", resp.status());
    let body: serde_json::Value = read_body_json(resp).await;

    let length = body["data"].as_array().unwrap().len();

    assert_ne!(length, 0, "No records were returned!");
}

#[actix_web::test]
async fn update_record() {
    let (app, db, auth, _) = init_test_app().await;
    let (user_id, _) = create_test_user(&db, None).await;
    let (moderator_id, _) = create_test_user(&db, Some(Permission::RecordModify)).await;
    let token =
        create_test_token(moderator_id, &auth.jwt_encoding_key).expect("Failed to generate token");

    let (_, record_id) = create_test_level_with_record(&db, user_id).await;
    let update_data = json!({
        "video_url": "https://updated.com"
    });
    let req = test::TestRequest::patch()
        .uri(&format!("/classic/records/{record_id}"))
        .insert_header(("Authorization", format!("Bearer {token}")))
        .set_json(&update_data)
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert!(resp.status().is_success(), "status is {}", resp.status());
    let body: serde_json::Value = read_body_json(resp).await;
    assert_eq!(
        body["video_url"].as_str().unwrap(),
        update_data["video_url"].as_str().unwrap(),
        "Videos do not match!"
    );
}

#[actix_web::test]
async fn update_self_record_fails() {
    let (app, db, auth, _) = init_test_app().await;
    let (user_id, _) = create_test_user(&db, Some(Permission::RecordModify)).await;
    let token =
        create_test_token(user_id, &auth.jwt_encoding_key).expect("Failed to generate token");

    let (_, record_id) = create_test_level_with_record(&db, user_id).await;
    let update_data = json!({
        "video_url": "https://updated.com"
    });
    let req = test::TestRequest::patch()
        .uri(&format!("/classic/records/{record_id}"))
        .insert_header(("Authorization", format!("Bearer {token}")))
        .set_json(&update_data)
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert_error_response!(
        resp,
        StatusCode::FORBIDDEN,
        Some("You cannot update records for yourself"),
    );
}

#[actix_web::test]
async fn get_own_records() {
    let (app, db, auth, _) = init_test_app().await;
    let (user_id, _) = create_test_user(&db, Some(Permission::RecordModify)).await;
    let (user_id_2, _) = create_test_user(&db, Some(Permission::RecordModify)).await;
    let token =
        create_test_token(user_id, &auth.jwt_encoding_key).expect("Failed to generate token");
    let level_id = create_test_level(&db).await;
    create_test_record(&db, user_id, level_id).await;
    create_test_record(&db, user_id_2, level_id).await;

    let req = test::TestRequest::get()
        .uri("/classic/records/@me")
        .insert_header(("Authorization", format!("Bearer {token}")))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert!(resp.status().is_success(), "status is {}", resp.status());
    let body: serde_json::Value = read_body_json(resp).await;
    assert_ne!(
        body["data"].as_array().unwrap().len(),
        0,
        "Did not return any data!"
    );
    assert_ne!(
        body["data"].as_array().unwrap().len(),
        2,
        "Returned both users' records!"
    );
    let submitter_id = body["data"].as_array().unwrap()[0].as_object().unwrap()["submitted_by"]
        .as_object()
        .unwrap()["id"]
        .as_str()
        .unwrap();

    assert_eq!(
        submitter_id,
        user_id.to_string().as_str(),
        "Submitters do not match!"
    );
}

#[actix_web::test]
async fn delete_record() {
    let (app, db, auth, _) = init_test_app().await;
    let (user_id, _) = create_test_user(&db, Some(Permission::RecordModify)).await;
    let token =
        create_test_token(user_id, &auth.jwt_encoding_key).expect("Failed to generate token");
    let (_, record_id) = create_test_level_with_record(&db, user_id).await;
    let req = test::TestRequest::delete()
        .uri(&format!("/classic/records/{record_id}"))
        .insert_header(("Authorization", format!("Bearer {token}")))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert_eq!(resp.status(), StatusCode::NO_CONTENT);
    assert!(test::read_body(resp).await.is_empty());
}

#[actix_web::test]
async fn get_one_record() {
    let (app, db, auth, _) = init_test_app().await;
    let (user_id, _) = create_test_user(&db, Some(Permission::RecordModify)).await;
    let token =
        create_test_token(user_id, &auth.jwt_encoding_key).expect("Failed to generate token");
    let (_, record_id) = create_test_level_with_record(&db, user_id).await;
    let req = test::TestRequest::get()
        .uri(&format!("/classic/records/{record_id}"))
        .insert_header(("Authorization", format!("Bearer {token}")))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert!(resp.status().is_success(), "status is {}", resp.status());
    let body: serde_json::Value = read_body_json(resp).await;
    assert_eq!(
        body["id"].as_str().unwrap().to_owned(),
        record_id.to_string(),
        "Record IDs do not match!"
    );
}

#[actix_web::test]
async fn edit_record_from_the_submission_id() {
    let (app, db, auth, _) = init_test_app().await;
    let (submitter, _) = create_test_user(&db, None).await;
    let (moderator, _) = create_test_user(&db, Some(Permission::RecordModify)).await;
    let token = create_test_token(moderator, &auth.jwt_encoding_key).unwrap();
    let (_, record_id) =
        create_test_level_with_record_for_list(&db, List::Platformer, submitter).await;
    let submission_id = get_test_record(&db, record_id).submission_id;

    let req = test::TestRequest::patch()
        .uri(&format!("/platformer/records/{submission_id}"))
        .insert_header(("Authorization", format!("Bearer {token}")))
        .set_json(json!({"completion_time_verified": true}))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert_eq!(resp.status(), StatusCode::OK);
    let body: serde_json::Value = read_body_json(resp).await;
    assert_eq!(body["id"], record_id.to_string());
    assert_eq!(body["completion_time_verified"], true);
}

#[actix_web::test]
async fn get_records_mobile_filter() {
    let (app, db, auth, _) = init_test_app().await;
    let (user_id, _) = create_test_user(&db, Some(Permission::RecordModify)).await;
    let token = create_test_token(user_id, &auth.jwt_encoding_key).unwrap();
    let (_, mobile_record) = create_test_level_with_record(&db, user_id).await;

    create_test_level_with_record(&db, user_id).await;
    set_test_record_mobile(&db, mobile_record, true).await;

    let req = test::TestRequest::get()
        .uri("/classic/records?mobile_filter=true")
        .insert_header(("Authorization", format!("Bearer {token}")))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert!(resp.status().is_success());
    let body: serde_json::Value = read_body_json(resp).await;
    assert_eq!(body["data"].as_array().unwrap().len(), 1);
    assert_eq!(body["data"][0]["id"], mobile_record.to_string());
}

#[actix_web::test]
async fn get_records_verification_filter() {
    let (app, db, auth, _) = init_test_app().await;
    let (user_id, _) = create_test_user(&db, Some(Permission::RecordModify)).await;
    let token = create_test_token(user_id, &auth.jwt_encoding_key).unwrap();
    let (_, verification_record) = create_test_level_with_record(&db, user_id).await;

    create_test_level_with_record(&db, user_id).await;
    set_test_record_verification(&db, verification_record, true).await;

    let req = test::TestRequest::get()
        .uri("/classic/records?verification_filter=true")
        .insert_header(("Authorization", format!("Bearer {token}")))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert!(resp.status().is_success());
    let body: serde_json::Value = read_body_json(resp).await;
    assert_eq!(body["data"].as_array().unwrap().len(), 1);
    assert_eq!(body["data"][0]["id"], verification_record.to_string());
}

#[actix_web::test]
async fn get_records_level_filter() {
    let (app, db, auth, _) = init_test_app().await;
    let (user_id, _) = create_test_user(&db, Some(Permission::RecordModify)).await;
    let token = create_test_token(user_id, &auth.jwt_encoding_key).unwrap();
    let (level_one, record_one) = create_test_level_with_record(&db, user_id).await;
    create_test_level_with_record(&db, user_id).await;

    let req = test::TestRequest::get()
        .uri(&format!("/classic/records?level_filter={level_one}"))
        .insert_header(("Authorization", format!("Bearer {token}")))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert!(resp.status().is_success());
    let body: serde_json::Value = read_body_json(resp).await;
    assert_eq!(body["data"].as_array().unwrap().len(), 1);
    assert_eq!(body["data"][0]["id"], record_one.to_string());
}

#[actix_web::test]
async fn get_records_submitter_filter() {
    let (app, db, auth, _) = init_test_app().await;
    let (submitter_one, _) = create_test_user(&db, Some(Permission::RecordModify)).await;
    let (submitter_two, _) = create_test_user(&db, Some(Permission::RecordModify)).await;
    let token = create_test_token(submitter_one, &auth.jwt_encoding_key).unwrap();

    let (level_id, record_one) = create_test_level_with_record(&db, submitter_one).await;
    create_test_record(&db, submitter_two, level_id).await;

    let req = test::TestRequest::get()
        .uri(&format!(
            "/classic/records?submitter_filter={submitter_one}"
        ))
        .insert_header(("Authorization", format!("Bearer {token}")))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert!(resp.status().is_success());
    let body: serde_json::Value = read_body_json(resp).await;
    assert_eq!(body["data"].as_array().unwrap().len(), 1);
    assert_eq!(body["data"][0]["id"], record_one.to_string());
}

#[actix_web::test]
async fn get_mutual_victors() {
    let (app, db, auth, _) = init_test_app().await;
    let (authenticated_user, _) = create_test_user(&db, Some(Permission::RecordModify)).await;
    let token = create_test_token(authenticated_user, &auth.jwt_encoding_key).unwrap();
    let (mutual_user, _) = create_test_user(&db, None).await;
    let (only_first_user, _) = create_test_user(&db, None).await;
    let (only_second_user, _) = create_test_user(&db, None).await;
    let (verification_only_user, _) = create_test_user(&db, None).await;
    let (high_extreme_user, _) = create_test_user(&db, None).await;
    let first_level = create_test_level(&db).await;
    let second_level = create_test_level(&db).await;

    create_test_record(&db, mutual_user, first_level).await;
    create_test_record(&db, mutual_user, second_level).await;
    create_test_record(&db, high_extreme_user, first_level).await;
    create_test_record(&db, high_extreme_user, second_level).await;
    create_test_record(&db, only_first_user, first_level).await;
    create_test_record(&db, only_second_user, second_level).await;
    create_test_record(&db, verification_only_user, first_level).await;
    let verification_record = create_test_record(&db, verification_only_user, second_level).await;
    set_test_record_verification(&db, verification_record, true).await;

    for _ in 0..49 {
        let level = create_test_level(&db).await;
        create_test_record(&db, high_extreme_user, level).await;
    }

    let req = test::TestRequest::get()
        .uri(&format!(
            "/classic/records/mutual-victors?level_id={first_level}&other_level_id={second_level}"
        ))
        .insert_header(("Authorization", format!("Bearer {token}")))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert!(resp.status().is_success(), "status is {}", resp.status());
    let body: serde_json::Value = read_body_json(resp).await;
    assert_eq!(body["level"]["id"], first_level.to_string());
    assert_eq!(body["other_level"]["id"], second_level.to_string());

    let mut ids: Vec<String> = body["mutuals"]
        .as_array()
        .unwrap()
        .iter()
        .map(|user| user["id"].as_str().unwrap().to_owned())
        .collect();
    ids.sort();
    let mut expected = vec![
        mutual_user.to_string(),
        verification_only_user.to_string(),
        high_extreme_user.to_string(),
    ];
    expected.sort();

    assert_eq!(ids, expected);

    let req = test::TestRequest::get()
        .uri(&format!(
            "/classic/records/mutual-victors?level_id={first_level}&other_level_id={second_level}&high_extremes=true"
        ))
        .insert_header(("Authorization", format!("Bearer {token}")))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert!(resp.status().is_success(), "status is {}", resp.status());
    let body: serde_json::Value = read_body_json(resp).await;
    let ids: Vec<String> = body["mutuals"]
        .as_array()
        .unwrap()
        .iter()
        .map(|user| user["id"].as_str().unwrap().to_owned())
        .collect();

    assert_eq!(ids, vec![high_extreme_user.to_string()]);
}

#[actix_web::test]
async fn get_mutual_victors_sort_by_achieved_at() {
    let (app, db, auth, _) = init_test_app().await;
    let (user_id, _) = create_test_user(&db, Some(Permission::RecordModify)).await;
    let token = create_test_token(user_id, &auth.jwt_encoding_key).unwrap();

    let first_level = create_test_level(&db).await;
    let second_level = create_test_level(&db).await;

    let mutual_user = create_test_user(&db, None).await.0;
    let verification_only_user = create_test_user(&db, None).await.0;
    let high_extreme_user = create_test_user(&db, None).await.0;

    // Create records for mutual victors
    create_test_record(&db, mutual_user, first_level).await;
    create_test_record(&db, mutual_user, second_level).await;
    create_test_record(&db, verification_only_user, first_level).await;
    create_test_record(&db, verification_only_user, second_level).await;
    let record_id_first = create_test_record(&db, high_extreme_user, first_level).await;
    let record_id_second = create_test_record(&db, high_extreme_user, second_level).await;

    let old_achieved_at = Utc
        .with_ymd_and_hms(2000, 1, 1, 0, 0, 0)
        .unwrap()
        .naive_utc();
    diesel::update(
        records::table.filter(records::id.eq_any(vec![record_id_first, record_id_second])),
    )
    .set(records::achieved_at.eq(old_achieved_at))
    .execute(&mut db.connection().expect("Failed to get DB connection"))
    .expect("Failed to update record with old achieved_at timestamp");

    let req = test::TestRequest::get()
        .uri(&format!(
            "/classic/records/mutual-victors?level_id={first_level}&other_level_id={second_level}"
        ))
        .insert_header(("Authorization", format!("Bearer {token}")))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert!(resp.status().is_success(), "status is {}", resp.status());
    let body: serde_json::Value = read_body_json(resp).await;
    assert_eq!(body["level"]["id"], first_level.to_string());
    assert_eq!(body["other_level"]["id"], second_level.to_string());

    let ids: Vec<String> = body["mutuals"]
        .as_array()
        .unwrap()
        .iter()
        .map(|user| user["id"].as_str().unwrap().to_owned())
        .collect();
    let expected = vec![
        high_extreme_user.to_string(), // This record was modified to have the oldest achieved_at timestamp
        mutual_user.to_string(),
        verification_only_user.to_string(),
    ];

    assert_eq!(ids, expected);
}

#[actix_web::test]
async fn get_records_sort_oldest_created_at() {
    let (app, db, auth, _) = init_test_app().await;
    let (user_id, _) = create_test_user(&db, Some(Permission::RecordModify)).await;
    let token = create_test_token(user_id, &auth.jwt_encoding_key).unwrap();

    let (older, newer) = create_two_test_records_with_different_timestamps(&db, user_id).await;

    let req = test::TestRequest::get()
        .uri("/classic/records?per_page=10&sort=OldestCreatedAt")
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
async fn get_records_sort_newest_created_at() {
    let (app, db, auth, _) = init_test_app().await;
    let (user_id, _) = create_test_user(&db, Some(Permission::RecordModify)).await;
    let token = create_test_token(user_id, &auth.jwt_encoding_key).unwrap();

    let (older, newer) = create_two_test_records_with_different_timestamps(&db, user_id).await;

    let req = test::TestRequest::get()
        .uri("/classic/records?per_page=10&sort=NewestCreatedAt")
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
async fn get_records_sort_oldest_achieved_at() {
    let (app, db, auth, _) = init_test_app().await;
    let (user_id, _) = create_test_user(&db, Some(Permission::RecordModify)).await;
    let token = create_test_token(user_id, &auth.jwt_encoding_key).unwrap();

    let (older, newer) = create_two_test_records_with_different_timestamps(&db, user_id).await;

    let req = test::TestRequest::get()
        .uri("/classic/records?per_page=10&sort=OldestAchievedAt")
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
async fn get_records_sort_newest_achieved_at() {
    let (app, db, auth, _) = init_test_app().await;
    let (user_id, _) = create_test_user(&db, Some(Permission::RecordModify)).await;
    let token = create_test_token(user_id, &auth.jwt_encoding_key).unwrap();

    let (older, newer) = create_two_test_records_with_different_timestamps(&db, user_id).await;

    let req = test::TestRequest::get()
        .uri("/classic/records?per_page=10&sort=NewestAchievedAt")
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
async fn get_records_sort_oldest_updated_at() {
    let (app, db, auth, _) = init_test_app().await;
    let (user_id, _) = create_test_user(&db, Some(Permission::RecordModify)).await;
    let token = create_test_token(user_id, &auth.jwt_encoding_key).unwrap();

    let (older, newer) = create_two_test_records_with_different_timestamps(&db, user_id).await;

    let req = test::TestRequest::get()
        .uri("/classic/records?per_page=10&sort=OldestUpdatedAt")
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
async fn get_records_sort_newest_updated_at() {
    let (app, db, auth, _) = init_test_app().await;
    let (user_id, _) = create_test_user(&db, Some(Permission::RecordModify)).await;
    let token = create_test_token(user_id, &auth.jwt_encoding_key).unwrap();

    let (older, newer) = create_two_test_records_with_different_timestamps(&db, user_id).await;

    let req = test::TestRequest::get()
        .uri("/classic/records?per_page=10&sort=NewestUpdatedAt")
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
async fn completion_time_sorting_unverified_last() {
    let (app, db, auth, _) = init_test_app().await;
    let (moderator, _) = create_test_user(&db, Some(Permission::RecordModify)).await;
    let token = create_test_token(moderator, &auth.jwt_encoding_key).unwrap();
    let level = create_test_level_for_list(&db, List::Platformer).await;
    let (user_a, _) = create_test_user(&db, None).await;
    let (user_b, _) = create_test_user(&db, None).await;
    let (user_c, _) = create_test_user(&db, None).await;
    let (user_d, _) = create_test_user(&db, None).await;
    let verified_fast = create_test_record_for_list(&db, List::Platformer, user_a, level).await;
    let verified_slow = create_test_record_for_list(&db, List::Platformer, user_b, level).await;
    let unverified_fast = create_test_record_for_list(&db, List::Platformer, user_c, level).await;
    let unverified_slow = create_test_record_for_list(&db, List::Platformer, user_d, level).await;
    set_test_record_completion_time(&db, verified_fast, 1000, true).await;
    set_test_record_completion_time(&db, verified_slow, 2000, true).await;
    set_test_record_completion_time(&db, unverified_fast, 100, false).await;
    set_test_record_completion_time(&db, unverified_slow, 3000, false).await;

    let req = test::TestRequest::get()
        .uri("/platformer/records?sort=ShortestCompletionTime")
        .insert_header(("Authorization", format!("Bearer {token}")))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert_eq!(resp.status(), StatusCode::OK);
    let body: serde_json::Value = read_body_json(resp).await;
    let ids: Vec<_> = body["data"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["id"].clone())
        .collect();
    assert_eq!(
        ids,
        json!([
            verified_fast,
            verified_slow,
            unverified_fast,
            unverified_slow
        ])
        .as_array()
        .unwrap()
        .clone()
    );
    assert_eq!(body["data"][0]["completion_time_verified"], true);
    assert_eq!(body["data"][2]["completion_time_verified"], false);

    let req = test::TestRequest::get()
        .uri("/platformer/records?sort=LongestCompletionTime")
        .insert_header(("Authorization", format!("Bearer {token}")))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert_eq!(resp.status(), StatusCode::OK);
    let body: serde_json::Value = read_body_json(resp).await;
    let ids: Vec<_> = body["data"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["id"].clone())
        .collect();
    assert_eq!(
        ids,
        json!([
            verified_slow,
            verified_fast,
            unverified_slow,
            unverified_fast
        ])
        .as_array()
        .unwrap()
        .clone()
    );

    let req = test::TestRequest::get()
        .uri(&format!("/platformer/levels/{level}/records?per_page=2"))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert_eq!(resp.status(), StatusCode::OK);
    let body: serde_json::Value = read_body_json(resp).await;
    assert_eq!(body["data"][0]["id"], verified_fast.to_string());
    assert_eq!(body["data"][1]["id"], verified_slow.to_string());
    assert_eq!(body["data"][0]["completion_time_verified"], true);

    let req = test::TestRequest::get()
        .uri(&format!(
            "/platformer/levels/{level}/records?per_page=2&page=2"
        ))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert_eq!(resp.status(), StatusCode::OK);
    let body: serde_json::Value = read_body_json(resp).await;
    assert_eq!(body["data"][0]["id"], unverified_fast.to_string());
    assert_eq!(body["data"][1]["id"], unverified_slow.to_string());
    assert_eq!(body["data"][0]["completion_time_verified"], false);
}

#[actix_web::test]
async fn get_records_sort_shortest_completion_time() {
    let (app, db, auth, _) = init_test_app().await;
    let (user_id, _) = create_test_user(&db, Some(Permission::RecordModify)).await;
    let token = create_test_token(user_id, &auth.jwt_encoding_key).unwrap();

    let (slower, faster) =
        create_two_test_records_with_different_timestamps_for_list(&db, List::Platformer, user_id)
            .await;

    let req = test::TestRequest::get()
        .uri("/platformer/records?per_page=10&sort=ShortestCompletionTime")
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
    assert_eq!(got[0], faster.to_string());
    assert_eq!(got[1], slower.to_string());
}

#[actix_web::test]
async fn get_records_sort_longest_completion_time() {
    let (app, db, auth, _) = init_test_app().await;
    let (user_id, _) = create_test_user(&db, Some(Permission::RecordModify)).await;
    let token = create_test_token(user_id, &auth.jwt_encoding_key).unwrap();

    let (slower, faster) =
        create_two_test_records_with_different_timestamps_for_list(&db, List::Platformer, user_id)
            .await;

    let req = test::TestRequest::get()
        .uri("/platformer/records?per_page=10&sort=LongestCompletionTime")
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
    assert_eq!(got[0], slower.to_string());
    assert_eq!(got[1], faster.to_string());
}

#[actix_web::test]
#[serial]
async fn update_timestamp_endpoint_fetches_youtube_published_at() {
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
    let (moderator_id, _) = create_test_user(&db, Some(Permission::RecordModify)).await;
    let token = create_test_token(moderator_id, &auth.jwt_encoding_key).unwrap();
    let level = create_test_level(&db).await;

    let record_data = json!({
        "submitted_by": submitter_id.to_string(),
        "mobile": false,
        "level_id": level.to_string(),
        "video_url": "https://youtube.com/watch?v=xvFZjo5PgG0",
        "is_verification": false,
        "raw_url": "https://raw.com",
    });

    let create_req = test::TestRequest::post()
        .uri("/classic/records")
        .insert_header(("Authorization", format!("Bearer {token}")))
        .set_json(&record_data)
        .to_request();

    let create_resp = test::call_service(&app, create_req).await;
    assert!(
        create_resp.status().is_success(),
        "create status is {}",
        create_resp.status()
    );
    let created_body: serde_json::Value = read_body_json(create_resp).await;
    let record_id = created_body["id"]
        .as_str()
        .expect("created record must have id");

    let update_resp = test::call_service(
        &app,
        test::TestRequest::patch()
            .uri(&format!("/classic/records/{record_id}/update-timestamp"))
            .insert_header(("Authorization", format!("Bearer {token}")))
            .to_request(),
    )
    .await;
    assert!(
        update_resp.status().is_success(),
        "update-timestamp status is {}",
        update_resp.status()
    );

    let updated_body: serde_json::Value = read_body_json(update_resp).await;

    assert_eq!(yt_mock.calls_async().await, 1);

    let got = updated_body["achieved_at"]
        .as_str()
        .expect("achieved_at must be a string");
    let got_dt: DateTime<Utc> = got.parse().expect("achieved_at must be RFC3339");
    let expected: DateTime<Utc> = "2009-10-25T06:57:33Z".parse().unwrap();
    assert_eq!(got_dt, expected);
}
