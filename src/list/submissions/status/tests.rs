#[cfg(test)]
use {
    crate::{
        auth::{Permission, create_test_token},
        list::{
            List, levels::test_utils::create_test_level, submissions::status::SubmissionsEnabled,
        },
        test_utils::{assert_error_response, init_test_app},
        users::test_utils::create_test_user,
    },
    actix_http::StatusCode,
    actix_web::test::{self, read_body_json},
    serde_json::json,
};

#[actix_web::test]
async fn enable_submissions() {
    let (app, db, auth, _) = init_test_app().await;

    let (user_id, _) = create_test_user(&db, Some(Permission::SubmissionStatusManage)).await;
    let token =
        create_test_token(user_id, &auth.jwt_encoding_key).expect("Failed to generate token");

    SubmissionsEnabled::disable(&mut db.connection().unwrap(), List::Classic, user_id)
        .expect("Failed to temporarily disable submissions");

    let req = test::TestRequest::post()
        .uri("/classic/submissions/status/enable")
        .insert_header(("Authorization", format!("Bearer {token}")))
        .to_request();

    let resp = test::call_service(&app, req).await;
    assert_eq!(resp.status(), actix_http::StatusCode::NO_CONTENT);

    let status =
        SubmissionsEnabled::is_enabled(&mut db.connection().unwrap(), crate::list::List::Classic)
            .expect("Failed to get submission status");

    assert!(status);
}

#[actix_web::test]
async fn enable_submissions_rejects_reviewer_without_status_manage() {
    let (app, db, auth, _) = init_test_app().await;
    let (user_id, _) = create_test_user(&db, Some(Permission::SubmissionReview)).await;
    let token =
        create_test_token(user_id, &auth.jwt_encoding_key).expect("Failed to generate token");

    let req = test::TestRequest::post()
        .uri("/classic/submissions/status/enable")
        .insert_header(("Authorization", format!("Bearer {token}")))
        .to_request();
    let resp = test::call_service(&app, req).await;

    assert_error_response!(
        resp,
        StatusCode::FORBIDDEN,
        Some(
            "You do not have the required permission (submission_status_manage) to access this endpoint"
        ),
    );
}

#[actix_web::test]
async fn disable_submissions() {
    let (app, db, auth, _) = init_test_app().await;

    let (user_id, _) = create_test_user(&db, Some(Permission::SubmissionStatusManage)).await;
    let token =
        create_test_token(user_id, &auth.jwt_encoding_key).expect("Failed to generate token");

    let req = test::TestRequest::post()
        .uri("/classic/submissions/status/disable")
        .insert_header(("Authorization", format!("Bearer {token}")))
        .to_request();

    let resp = test::call_service(&app, req).await;
    assert_eq!(resp.status(), actix_http::StatusCode::NO_CONTENT);

    let status =
        SubmissionsEnabled::is_enabled(&mut db.connection().unwrap(), crate::list::List::Classic)
            .expect("Failed to get submission status");

    assert!(!status);

    let level_id = create_test_level(&db).await;

    let data = json!({
        "level_id": level_id,
        "video_url": "https://youtube.com/watch?v=xvFZjo5PgG0",
        "raw_url": "https://raw.com",
        "mobile": false
    });

    let req = test::TestRequest::post()
        .uri("/classic/submissions/")
        .set_json(data)
        .insert_header(("Authorization", format!("Bearer {token}")))
        .to_request();

    let resp = test::call_service(&app, req).await;
    assert_error_response!(
        resp,
        StatusCode::FORBIDDEN,
        Some("Submissions are currently disabled"),
    );
}

#[actix_web::test]
async fn get_submission_status() {
    let (app, db, auth, _) = init_test_app().await;

    let (user_id, _) = create_test_user(&db, Some(Permission::SubmissionStatusManage)).await;
    let token =
        create_test_token(user_id, &auth.jwt_encoding_key).expect("Failed to generate token");

    SubmissionsEnabled::disable(
        &mut db.connection().unwrap(),
        crate::list::List::Classic,
        user_id,
    )
    .expect("Failed to temporarily disable submissions");

    let req = test::TestRequest::get()
        .uri("/classic/submissions/status/")
        .insert_header(("Authorization", format!("Bearer {token}")))
        .to_request();

    let resp = test::call_service(&app, req).await;
    assert!(resp.status().is_success(), "status is {}", resp.status());
    let status: serde_json::Value = read_body_json(resp).await;

    assert!(!status.as_bool().unwrap());

    SubmissionsEnabled::enable(
        &mut db.connection().unwrap(),
        crate::list::List::Classic,
        user_id,
    )
    .expect("Failed to temporarily disable submissions");

    let req = test::TestRequest::get()
        .uri("/classic/submissions/status/")
        .insert_header(("Authorization", format!("Bearer {token}")))
        .to_request();

    let resp = test::call_service(&app, req).await;
    assert!(resp.status().is_success(), "status is {}", resp.status());
    let status: serde_json::Value = read_body_json(resp).await;

    assert!(status.as_bool().unwrap());
}

#[actix_web::test]
async fn get_submission_status_full() {
    let (app, db, auth, _) = init_test_app().await;

    let (user_id, _) = create_test_user(&db, Some(Permission::SubmissionStatusManage)).await;
    let token =
        create_test_token(user_id, &auth.jwt_encoding_key).expect("Failed to generate token");

    SubmissionsEnabled::disable(
        &mut db.connection().unwrap(),
        crate::list::List::Classic,
        user_id,
    )
    .expect("Failed to temporarily disable submissions");

    let req = test::TestRequest::get()
        .uri("/classic/submissions/status/full")
        .insert_header(("Authorization", format!("Bearer {token}")))
        .to_request();

    let resp = test::call_service(&app, req).await;
    assert!(resp.status().is_success(), "status is {}", resp.status());
    let body: serde_json::Value = read_body_json(resp).await;

    assert_eq!(body["moderator"]["id"], user_id.to_string());
    assert!(!body["enabled"].as_bool().unwrap());
}

#[actix_web::test]
async fn get_submission_status_history() {
    let (app, db, auth, _) = init_test_app().await;

    let (user_id, _) = create_test_user(&db, Some(Permission::SubmissionStatusManage)).await;
    let token =
        create_test_token(user_id, &auth.jwt_encoding_key).expect("Failed to generate token");

    SubmissionsEnabled::disable(
        &mut db.connection().unwrap(),
        crate::list::List::Classic,
        user_id,
    )
    .expect("Failed to temporarily disable submissions");
    SubmissionsEnabled::enable(
        &mut db.connection().unwrap(),
        crate::list::List::Classic,
        user_id,
    )
    .expect("Failed to temporarily enable submissions");

    let req = test::TestRequest::get()
        .uri("/classic/submissions/status/history")
        .insert_header(("Authorization", format!("Bearer {token}")))
        .to_request();

    let resp = test::call_service(&app, req).await;
    assert!(resp.status().is_success(), "status is {}", resp.status());
    let body: serde_json::Value = read_body_json(resp).await;

    assert!(body[0]["enabled"].as_bool().unwrap());
    assert!(!body[1]["enabled"].as_bool().unwrap());
    assert!(
        body.as_array()
            .unwrap()
            .iter()
            .all(|s| s["moderator"]["id"] == user_id.to_string())
    );
}
