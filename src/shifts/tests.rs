#[cfg(test)]
use {
    crate::{
        auth::{Permission, create_test_token},
        roles::test_utils::{add_user_to_role, create_test_role_with_permission},
        scheduled::shifts_creator::CreateShiftsResult,
        shifts::{
            recurring::{RecurringShift, parse_timezone},
            test_utils::{create_test_recurring_shift, create_test_shift, test_shifts_for_user},
        },
        {
            test_utils::*,
            users::test_utils::{
                create_test_full_reviewer, create_test_hidden_reviewer, create_test_user,
                create_test_user_with_permissions,
            },
        },
    },
    actix_http::StatusCode,
    actix_web::test::{self, read_body_json},
    chrono::{NaiveDate, Timelike as _},
    serde_json::json,
};

#[actix_web::test]
async fn list_shifts_returns_created_shift_for_shift_manager() {
    let (app, db, auth, _) = init_test_app().await;
    let (user_id, _) = create_test_user_with_permissions(
        &db,
        &[Permission::SubmissionReview, Permission::ShiftManage],
    )
    .await;
    let token =
        create_test_token(user_id, &auth.jwt_encoding_key).expect("Failed to generate token");
    create_test_shift(&db, user_id, false).await;
    let req = test::TestRequest::get()
        .uri("/shifts")
        .insert_header(("Authorization", format!("Bearer {token}")))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert!(resp.status().is_success(), "status is {}", resp.status());
    let body: serde_json::Value = read_body_json(resp).await;
    assert_ne!(body["data"].as_array().unwrap().len(), 0);
}

#[actix_web::test]
async fn create_recurring_shifts_route() {
    let (app, db, auth, _) = init_test_app().await;
    let (user, _) = create_test_user(&db, Some(Permission::MaintenanceRun)).await;
    let token = create_test_token(user, &auth.jwt_encoding_key).unwrap();
    create_test_recurring_shift(&db, user, None).await;
    let uri = "/shifts/recurring/create-shifts?date=2026-10-09";
    for expected in [1, 0] {
        let request = test::TestRequest::post()
            .uri(uri)
            .insert_header(("Authorization", format!("Bearer {token}")))
            .to_request();
        let response = test::call_service(&app, request).await;
        assert_eq!(response.status(), StatusCode::OK);
        let body: CreateShiftsResult = read_body_json(response).await;
        assert_eq!(body.created_shifts, expected);
        assert_eq!(body.date, NaiveDate::from_ymd_opt(2026, 10, 9).unwrap());
    }
    assert_eq!(test_shifts_for_user(&db, user).len(), 1);
}

#[actix_web::test]
async fn get_my_shifts_returns_only_authenticated_reviewers_shifts() {
    let (app, db, auth, _) = init_test_app().await;
    let (user_id, _) = create_test_full_reviewer(&db).await;
    let token =
        create_test_token(user_id, &auth.jwt_encoding_key).expect("Failed to generate token");
    create_test_shift(&db, user_id, false).await;
    let req = test::TestRequest::get()
        .uri("/shifts/@me")
        .insert_header(("Authorization", format!("Bearer {token}")))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert!(resp.status().is_success(), "status is {}", resp.status());
    let body: serde_json::Value = read_body_json(resp).await;
    assert!(
        body["data"]
            .as_array()
            .unwrap()
            .iter()
            .all(|x| x["user"].as_object().unwrap()["id"].as_str().unwrap() == user_id.to_string())
    );
}

#[actix_web::test]
async fn get_my_shifts_requires_submission_review() {
    let (app, db, auth, _) = init_test_app().await;
    let (plain_user, _) = create_test_user(&db, None).await;
    let token =
        create_test_token(plain_user, &auth.jwt_encoding_key).expect("Failed to generate token");

    let req = test::TestRequest::get()
        .uri("/shifts/@me")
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
async fn get_my_shifts_accepts_hidden_reviewer() {
    let (app, db, auth, _) = init_test_app().await;
    let (hidden_reviewer, _) = create_test_hidden_reviewer(&db).await;
    let token = create_test_token(hidden_reviewer, &auth.jwt_encoding_key)
        .expect("Failed to generate token");
    create_test_shift(&db, hidden_reviewer, false).await;

    let req = test::TestRequest::get()
        .uri("/shifts/@me")
        .insert_header(("Authorization", format!("Bearer {token}")))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert!(resp.status().is_success(), "status is {}", resp.status());
}

#[actix_web::test]
async fn patch_shift() {
    let (app, db, auth, _) = init_test_app().await;
    let (user_id, _) = create_test_user(&db, Some(Permission::ShiftManage)).await;
    let token =
        create_test_token(user_id, &auth.jwt_encoding_key).expect("Failed to generate token");
    let shift_id = create_test_shift(&db, user_id, false).await;
    let patch_data = json!({
        "status": "Completed"
    });
    let req = test::TestRequest::patch()
        .uri(&format!("/shifts/{shift_id}"))
        .insert_header(("Authorization", format!("Bearer {token}")))
        .set_json(&patch_data)
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert_eq!(resp.status(), actix_http::StatusCode::OK);
    let body: serde_json::Value = read_body_json(resp).await;
    assert_eq!(
        patch_data["status"].as_str().unwrap(),
        body["status"].as_str().unwrap(),
        "Statuses do not match!"
    );
}

#[actix_web::test]
async fn delete_shift() {
    let (app, db, auth, _) = init_test_app().await;
    let (user_id, _) = create_test_user(&db, Some(Permission::ShiftManage)).await;
    let token =
        create_test_token(user_id, &auth.jwt_encoding_key).expect("Failed to generate token");
    let shift_id = create_test_shift(&db, user_id, false).await;
    let req = test::TestRequest::delete()
        .uri(&format!("/shifts/{shift_id}"))
        .insert_header(("Authorization", format!("Bearer {token}")))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert_eq!(resp.status(), actix_http::StatusCode::OK);
}

#[actix_web::test]
async fn create_recurring_shift() {
    let (app, db, auth, _) = init_test_app().await;
    let (user_id, _) = create_test_user(&db, Some(Permission::ShiftManage)).await;
    let token =
        create_test_token(user_id, &auth.jwt_encoding_key).expect("Failed to generate token");
    let insert_data = json!({
        "user_id": user_id,
        "weekday": "Friday",
        "start_hour": 12,
        "duration": 1,
        "target_count": 20,
        "timezone": "UTC",
        "list_id": "platformer"
    });
    let req = test::TestRequest::post()
        .uri("/shifts/recurring")
        .insert_header(("Authorization", format!("Bearer {token}")))
        .set_json(&insert_data)
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert_eq!(resp.status(), actix_http::StatusCode::CREATED);
    let body: serde_json::Value = read_body_json(resp).await;
    assert_eq!(body["user_id"].as_str().unwrap(), user_id.to_string());
    assert_eq!(body["list_id"].as_str().unwrap(), "platformer");
}

#[actix_web::test]
async fn list_recurring_shifts() {
    let (app, db, auth, _) = init_test_app().await;
    let (user_id, _) = create_test_full_reviewer(&db).await;
    let token =
        create_test_token(user_id, &auth.jwt_encoding_key).expect("Failed to generate token");
    create_test_recurring_shift(&db, user_id, None).await;
    let req = test::TestRequest::get()
        .uri("/shifts/recurring")
        .insert_header(("Authorization", format!("Bearer {token}")))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert!(resp.status().is_success(), "status is {}", resp.status());
    let body: serde_json::Value = read_body_json(resp).await;
    assert!(
        body.as_array()
            .unwrap()
            .iter()
            .any(|x| x["user"]["id"].as_str().unwrap() == user_id.to_string())
    );
}

#[actix_web::test]
async fn list_recurring_shifts_hides_hidden_reviewers_for_non_auditor() {
    let (app, db, auth, _) = init_test_app().await;
    let (requester_id, _) = create_test_full_reviewer(&db).await;
    let (hidden_reviewer_id, _) = create_test_hidden_reviewer(&db).await;
    let (visible_reviewer_id, _) = create_test_full_reviewer(&db).await;
    let token =
        create_test_token(requester_id, &auth.jwt_encoding_key).expect("Failed to generate token");

    create_test_recurring_shift(&db, hidden_reviewer_id, None).await;
    create_test_recurring_shift(&db, visible_reviewer_id, None).await;

    let req = test::TestRequest::get()
        .uri("/shifts/recurring")
        .insert_header(("Authorization", format!("Bearer {token}")))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert!(resp.status().is_success(), "status is {}", resp.status());
    let body: serde_json::Value = read_body_json(resp).await;
    let arr = body.as_array().unwrap();

    assert!(
        !arr.iter()
            .any(|x| x["user"]["id"].as_str().unwrap() == hidden_reviewer_id.to_string())
    );
    assert!(
        arr.iter()
            .any(|x| x["user"]["id"].as_str().unwrap() == visible_reviewer_id.to_string())
    );
}

#[actix_web::test]
async fn list_recurring_shifts_keeps_hidden_reviewers_for_auditor() {
    let (app, db, auth, _) = init_test_app().await;
    let (requester_id, _) = create_test_user(&db, Some(Permission::SubmissionReview)).await;
    let token =
        create_test_token(requester_id, &auth.jwt_encoding_key).expect("Failed to generate token");

    let reviewers_audit_role =
        create_test_role_with_permission(&db, 0, Permission::ReviewersAudit).await;
    add_user_to_role(&db, reviewers_audit_role, requester_id).await;

    let (hidden_reviewer_id, _) = create_test_hidden_reviewer(&db).await;
    create_test_recurring_shift(&db, hidden_reviewer_id, None).await;

    let req = test::TestRequest::get()
        .uri("/shifts/recurring")
        .insert_header(("Authorization", format!("Bearer {token}")))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert!(resp.status().is_success(), "status is {}", resp.status());
    let body: serde_json::Value = read_body_json(resp).await;
    let arr = body.as_array().unwrap();

    assert!(
        arr.iter()
            .any(|x| x["user"]["id"].as_str().unwrap() == hidden_reviewer_id.to_string())
    );
}

#[actix_web::test]
async fn list_recurring_shifts_requires_submission_review() {
    let (app, db, auth, _) = init_test_app().await;
    let (user, _) = create_test_user(&db, None).await;
    let token = create_test_token(user, &auth.jwt_encoding_key).expect("Failed to generate token");

    let req = test::TestRequest::get()
        .uri("/shifts/recurring")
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
async fn patch_recurring_shift() {
    let (app, db, auth, _) = init_test_app().await;
    let (user_id, _) = create_test_user(&db, Some(Permission::ShiftManage)).await;
    let token =
        create_test_token(user_id, &auth.jwt_encoding_key).expect("Failed to generate token");
    let recurring_id = create_test_recurring_shift(&db, user_id, None).await;
    let patch_data = json!({
        "target_count": 42
    });
    let req = test::TestRequest::patch()
        .uri(&format!("/shifts/recurring/{recurring_id}"))
        .insert_header(("Authorization", format!("Bearer {token}")))
        .set_json(&patch_data)
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert_eq!(resp.status(), actix_http::StatusCode::OK);
    let body: serde_json::Value = read_body_json(resp).await;
    assert_eq!(body["target_count"].as_i64().unwrap(), 42);
}

#[actix_web::test]
async fn delete_recurring_shift() {
    let (app, db, auth, _) = init_test_app().await;
    let (user_id, _) = create_test_user(&db, Some(Permission::ShiftManage)).await;
    let token =
        create_test_token(user_id, &auth.jwt_encoding_key).expect("Failed to generate token");
    let recurring_id = create_test_recurring_shift(&db, user_id, None).await;
    let req = test::TestRequest::delete()
        .uri(&format!("/shifts/recurring/{recurring_id}"))
        .insert_header(("Authorization", format!("Bearer {token}")))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert_eq!(resp.status(), actix_http::StatusCode::OK);
    let body: serde_json::Value = read_body_json(resp).await;
    assert_eq!(body["id"].as_str().unwrap(), recurring_id.to_string());
}

#[actix_web::test]
async fn parse_timezone_from_string() {
    let string = "America/New_York";
    let timezone = parse_timezone(string).expect("Failed to parse timezone");
    assert_eq!(
        timezone.name(),
        string,
        "Parsed timezone name does not match"
    );

    let invalid_string = "Invalid/Timezone";
    let result = parse_timezone(invalid_string);
    assert!(
        result.is_err(),
        "Parsing invalid timezone should return an error"
    );
}

#[actix_web::test]
async fn create_shifts_from_recurring() {
    let (_, db, _, _) = init_test_app().await;
    let (user_id, _) = create_test_user(&db, Some(Permission::ShiftManage)).await;

    create_test_recurring_shift(&db, user_id, None).await;

    let friday_date = NaiveDate::from_ymd_opt(2025, 7, 11).unwrap();
    let created_shifts = RecurringShift::create_shifts(&mut db.connection().unwrap(), friday_date)
        .expect("Failed to create shifts from recurring template");

    assert_eq!(created_shifts.len(), 1, "Should create one shift");
    assert_eq!(
        created_shifts[0].user_id, user_id,
        "Shift should be assigned to the correct user"
    );
    assert_eq!(
        created_shifts[0].target_count, 20,
        "Target count should match recurring shift"
    );

    let db_shifts = test_shifts_for_user(&db, user_id);

    assert_eq!(db_shifts.len(), 1, "Should have one shift in database");
    assert_eq!(
        db_shifts[0].user_id, user_id,
        "Database shift should be assigned to correct user"
    );
    assert_eq!(
        db_shifts[0].target_count, 20,
        "Database shift target count should match"
    );
}

#[actix_web::test]
async fn create_shifts_from_recurring_with_timezone() {
    let (_, db, _, _) = init_test_app().await;
    let (user_id, _) = create_test_user(&db, Some(Permission::ShiftManage)).await;

    create_test_recurring_shift(&db, user_id, Some("America/New_York".to_owned())).await;

    let friday_date = NaiveDate::from_ymd_opt(2025, 7, 11).unwrap();
    let created_shifts = RecurringShift::create_shifts(&mut db.connection().unwrap(), friday_date)
        .expect("Failed to create shifts from recurring template");

    assert_eq!(created_shifts.len(), 1, "Should create one shift");
    assert_eq!(
        created_shifts[0].user_id, user_id,
        "Shift should be assigned to the correct user"
    );
    assert_eq!(
        created_shifts[0].target_count, 20,
        "Target count should match recurring shift"
    );

    assert_eq!(
        created_shifts[0].start_at.hour(),
        16, // 12 PM in New York is 4 PM UTC
        "Shift start hour should match recurring shift"
    );

    let db_shifts = test_shifts_for_user(&db, user_id);

    assert_eq!(db_shifts.len(), 1, "Should have one shift in database");
    assert_eq!(
        db_shifts[0].user_id, user_id,
        "Database shift should be assigned to correct user"
    );
    assert_eq!(
        db_shifts[0].target_count, 20,
        "Database shift target count should match"
    );
}

#[actix_web::test]
async fn create_shifts_no_duplicates() {
    let (_, db, _, _) = init_test_app().await;
    let (user_id, _) = create_test_user(&db, Some(Permission::ShiftManage)).await;

    create_test_recurring_shift(&db, user_id, None).await;

    let friday_date = NaiveDate::from_ymd_opt(2025, 7, 11).unwrap();

    let created_shifts_1 =
        RecurringShift::create_shifts(&mut db.connection().unwrap(), friday_date)
            .expect("Failed to create shifts from recurring template (first call)");

    let created_shifts_2 =
        RecurringShift::create_shifts(&mut db.connection().unwrap(), friday_date)
            .expect("Failed to create shifts from recurring template (second call)");

    assert_eq!(
        created_shifts_1.len(),
        1,
        "First call should create one shift"
    );
    assert_eq!(
        created_shifts_2.len(),
        0,
        "Second call should create no shifts (no duplicates)"
    );

    let db_shifts = test_shifts_for_user(&db, user_id);

    assert_eq!(db_shifts.len(), 1, "Should have only one shift in database");
}

#[actix_web::test]
async fn create_shifts_wrong_weekday() {
    let (_, db, _, _) = init_test_app().await;
    let (user_id, _) = create_test_user(&db, Some(Permission::ShiftManage)).await;

    create_test_recurring_shift(&db, user_id, None).await;

    let monday_date = NaiveDate::from_ymd_opt(2025, 7, 7).unwrap();

    let created_shifts = RecurringShift::create_shifts(&mut db.connection().unwrap(), monday_date)
        .expect("Failed to create shifts from recurring template");

    assert_eq!(
        created_shifts.len(),
        0,
        "Should create no shifts for wrong weekday"
    );
}

#[actix_web::test]
async fn create_shift_instantly() {
    let (app, db, auth, _) = init_test_app().await;

    let admin = create_test_user_with_permissions(
        &db,
        &[Permission::SubmissionReview, Permission::ShiftManage],
    )
    .await
    .0;
    let staff = create_test_user(&db, Some(Permission::SubmissionReview))
        .await
        .0;
    let staff2 = create_test_user(&db, Some(Permission::SubmissionReview))
        .await
        .0;
    let admin_token =
        create_test_token(admin, &auth.jwt_encoding_key).expect("Failed to generate token");
    let staff_token =
        create_test_token(staff, &auth.jwt_encoding_key).expect("Failed to generate token");

    // Self create staff shift
    let insert_data = json!({
        "target_count": 5,
        "length": 3,
        "list_id": "classic"
    });

    let req = test::TestRequest::post()
        .uri("/shifts")
        .insert_header(("Authorization", format!("Bearer {staff_token}")))
        .set_json(&insert_data)
        .to_request();

    let resp = test::call_service(&app, req).await;
    assert!(
        resp.status().is_success(),
        "Failed to create shift, status is {}",
        resp.status()
    );
    let body: serde_json::Value = read_body_json(resp).await;

    assert_eq!(
        body["user_id"].as_str().unwrap(),
        staff.to_string(),
        "Shift should be assigned to staff"
    );
    assert_eq!(
        body["target_count"].as_i64().unwrap(),
        5,
        "Target count should match"
    );

    // Create shift for staff by admin
    let insert_data = json!({
        "user_id": staff.to_string(),
        "target_count": 5,
        "length": 3,
        "list_id": "classic"
    });

    let req = test::TestRequest::post()
        .uri("/shifts")
        .insert_header(("Authorization", format!("Bearer {admin_token}")))
        .set_json(&insert_data)
        .to_request();

    let resp = test::call_service(&app, req).await;
    assert!(
        resp.status().is_success(),
        "Failed to create shift, status is {}",
        resp.status()
    );
    let body: serde_json::Value = read_body_json(resp).await;

    assert_eq!(
        body["user_id"].as_str().unwrap(),
        staff.to_string(),
        "Shift should be assigned to staff"
    );
    assert_eq!(
        body["target_count"].as_i64().unwrap(),
        5,
        "Target count should match"
    );

    // Staff attempt to create shift for another user (should fail)
    let insert_data = json!({
        "user_id": staff2.to_string(),
        "target_count": 5,
        "length": 3,
        "list_id": "classic"
    });

    let req = test::TestRequest::post()
        .uri("/shifts")
        .insert_header(("Authorization", format!("Bearer {staff_token}")))
        .set_json(&insert_data)
        .to_request();

    let resp = test::call_service(&app, req).await;
    assert_error_response!(
        resp,
        StatusCode::FORBIDDEN,
        Some("You can only create shifts for yourself."),
    );
}
