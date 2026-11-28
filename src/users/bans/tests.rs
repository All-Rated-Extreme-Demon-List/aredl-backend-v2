#[cfg(test)]
use {
    super::{
        test_utils::{create_test_ban, get_test_ban},
        UserBan,
    },
    crate::{
        auth::{create_test_token, Permission},
        test_utils::{assert_error_response, init_test_app},
        users::{
            test_utils::{
                create_test_user, create_test_user_with_permissions, get_test_user,
                set_test_user_preferred_account_status,
            },
            AccountStatus,
        },
    },
    actix_http::StatusCode,
    actix_web::test::{self, read_body_json},
    chrono::{Duration, Timelike as _, Utc},
    serde_json::{json, Value},
};

#[actix_web::test]
async fn create_ban() {
    let (app, db, auth, _) = init_test_app().await;
    let (staff, _) = create_test_user(&db, Some(Permission::UserBan)).await;
    let token = create_test_token(staff, &auth.jwt_encoding_key).unwrap();

    let expires_at = (Utc::now() + Duration::days(1)).with_nanosecond(0).unwrap();
    let (target, _) = create_test_user(&db, None).await;
    set_test_user_preferred_account_status(&db, target, AccountStatus::Unranked);
    let req = test::TestRequest::post()
        .uri(&format!("/users/{target}/bans"))
        .insert_header(("Authorization", format!("Bearer {token}")))
        .set_json(json!({
            "account_status": 3,
            "reason": "  Test ban  ",
            "staff_notes": "Staff notes",
            "expires_at": expires_at,
        }))
        .to_request();
    let response = test::call_service(&app, req).await;
    assert_eq!(response.status(), StatusCode::CREATED);
    let ban: UserBan = read_body_json(response).await;
    assert_eq!(ban.reason, "  Test ban  ");
    assert_eq!(ban.staff_notes.as_deref(), Some("Staff notes"));
    assert_eq!(ban.created_by, Some(staff));
    assert_eq!(ban.expires_at, Some(expires_at));
    assert!(ban.ended_at.is_none());
    let user = get_test_user(&db, target);
    assert_eq!(user.account_status, AccountStatus::ListBanned);
    assert_eq!(user.preferred_account_status, AccountStatus::Unranked);

    let req = test::TestRequest::get()
        .uri(&format!("/users/{target}/bans"))
        .insert_header(("Authorization", format!("Bearer {token}")))
        .to_request();
    let response = test::call_service(&app, req).await;
    assert_eq!(response.status(), StatusCode::OK);
    let body: Value = read_body_json(response).await;
    assert_eq!(body["data"][0]["created_by"]["id"], json!(staff));
}

#[actix_web::test]
async fn update_ban() {
    let (app, db, auth, _) = init_test_app().await;
    let (target, _) = create_test_user(&db, None).await;
    let (staff, _) = create_test_user(&db, Some(Permission::UserBan)).await;
    let token = create_test_token(staff, &auth.jwt_encoding_key).unwrap();
    let ban_id = create_test_ban(&db, target, AccountStatus::ListBanned);

    let req = test::TestRequest::patch()
        .uri(&format!("/users/{target}/bans/{ban_id}"))
        .insert_header(("Authorization", format!("Bearer {token}")))
        .set_json(json!({"reason": "Updated reason", "staff_notes": "Updated notes"}))
        .to_request();
    assert_eq!(test::call_service(&app, req).await.status(), StatusCode::OK);
    let ban = get_test_ban(&db, ban_id);
    assert_eq!(ban.reason, "Updated reason");
    assert_eq!(ban.staff_notes.as_deref(), Some("Updated notes"));

    let req = test::TestRequest::patch()
        .uri(&format!("/users/{target}/bans/{ban_id}"))
        .insert_header(("Authorization", format!("Bearer {token}")))
        .set_json(json!({"staff_notes": null}))
        .to_request();
    assert_eq!(test::call_service(&app, req).await.status(), StatusCode::OK);
    let ban = get_test_ban(&db, ban_id);
    assert_eq!(ban.reason, "Updated reason");
    assert!(ban.staff_notes.is_none());
}

#[actix_web::test]
async fn revoke_ban_restores_preference() {
    let (app, db, auth, _) = init_test_app().await;
    let (target, _) = create_test_user(&db, None).await;
    let (staff, _) = create_test_user(&db, Some(Permission::UserBan)).await;
    let token = create_test_token(staff, &auth.jwt_encoding_key).unwrap();
    set_test_user_preferred_account_status(&db, target, AccountStatus::SemiUnranked);
    let ban_id = create_test_ban(&db, target, AccountStatus::ListBanned);

    let req = test::TestRequest::post()
        .uri(&format!("/users/{target}/bans/{ban_id}/revoke"))
        .insert_header(("Authorization", format!("Bearer {token}")))
        .to_request();
    assert_eq!(test::call_service(&app, req).await.status(), StatusCode::OK);
    assert!(get_test_ban(&db, ban_id).ended_at.is_some());
    assert_eq!(
        get_test_user(&db, target).account_status,
        AccountStatus::SemiUnranked
    );
}

#[actix_web::test]
async fn redact_requires_permission() {
    let (app, db, auth, _) = init_test_app().await;
    let (target, _) = create_test_user(&db, None).await;
    let (staff, _) = create_test_user(&db, Some(Permission::UserBan)).await;
    let (redactor, _) =
        create_test_user_with_permissions(&db, &[Permission::UserBan, Permission::UserRedact])
            .await;
    let token = create_test_token(staff, &auth.jwt_encoding_key).unwrap();
    let redactor_token = create_test_token(redactor, &auth.jwt_encoding_key).unwrap();

    let req = test::TestRequest::post()
        .uri(&format!("/users/{target}/bans"))
        .insert_header(("Authorization", format!("Bearer {token}")))
        .set_json(json!({"account_status": 4, "reason": "Redaction"}))
        .to_request();
    assert_error_response!(
        test::call_service(&app, req).await,
        StatusCode::FORBIDDEN,
        Some("You do not have the required permission (user_redact) to perform this action")
    );

    let req = test::TestRequest::post()
        .uri(&format!("/users/{target}/bans"))
        .insert_header(("Authorization", format!("Bearer {redactor_token}")))
        .set_json(json!({"account_status": 4, "reason": "Redaction"}))
        .to_request();
    let response = test::call_service(&app, req).await;
    assert_eq!(response.status(), StatusCode::CREATED);
    let ban: UserBan = read_body_json(response).await;
    let ban_id = ban.id;

    for req in [
        test::TestRequest::post()
            .uri(&format!("/users/{target}/bans"))
            .set_json(json!({"account_status": 3, "reason": "Replacement"})),
        test::TestRequest::patch()
            .uri(&format!("/users/{target}/bans/{ban_id}"))
            .set_json(json!({"reason": "Edited"})),
        test::TestRequest::post().uri(&format!("/users/{target}/bans/{ban_id}/revoke")),
    ] {
        let req = req
            .insert_header(("Authorization", format!("Bearer {token}")))
            .to_request();
        assert_error_response!(
            test::call_service(&app, req).await,
            StatusCode::FORBIDDEN,
            Some("You do not have the required permission (user_redact) to perform this action")
        );
    }
}

#[actix_web::test]
async fn ban_update_requires_higher_privilege() {
    let (app, db, auth, _) = init_test_app().await;
    let (staff, _) = create_test_user(&db, Some(Permission::UserBan)).await;
    let (peer, _) = create_test_user(&db, Some(Permission::UserBan)).await;
    let token = create_test_token(staff, &auth.jwt_encoding_key).unwrap();

    for target in [staff, peer] {
        let ban_id = create_test_ban(&db, target, AccountStatus::ListBanned);
        for req in [
            test::TestRequest::post()
                .uri(&format!("/users/{target}/bans"))
                .set_json(json!({"account_status": 3, "reason": "Replacement"})),
            test::TestRequest::patch()
                .uri(&format!("/users/{target}/bans/{ban_id}"))
                .set_json(json!({"reason": "Edited"})),
            test::TestRequest::post().uri(&format!("/users/{target}/bans/{ban_id}/revoke")),
        ] {
            let req = req
                .insert_header(("Authorization", format!("Bearer {token}")))
                .to_request();
            assert_error_response!(
                test::call_service(&app, req).await,
                StatusCode::FORBIDDEN,
                Some("You do not have sufficient privilege to affect this user.")
            );
        }
    }
}

#[actix_web::test]
async fn ban_requires_permission() {
    let (app, db, auth, _) = init_test_app().await;
    let (target, _) = create_test_user(&db, None).await;
    let (staff, _) = create_test_user(&db, Some(Permission::UserBan)).await;
    create_test_ban(&db, target, AccountStatus::ListBanned);

    let token = create_test_token(target, &auth.jwt_encoding_key).unwrap();
    let req = test::TestRequest::get()
        .uri(&format!("/users/{target}/bans"))
        .insert_header(("Authorization", format!("Bearer {token}")))
        .to_request();
    assert_error_response!(
        test::call_service(&app, req).await,
        StatusCode::FORBIDDEN,
        Some("You do not have the required permission (user_ban) to access this endpoint")
    );

    let token = create_test_token(staff, &auth.jwt_encoding_key).unwrap();
    let req = test::TestRequest::get()
        .uri(&format!("/users/{target}/bans"))
        .insert_header(("Authorization", format!("Bearer {token}")))
        .to_request();
    let response = test::call_service(&app, req).await;
    assert_eq!(response.status(), StatusCode::OK);
    let body: Value = read_body_json(response).await;
    assert_eq!(body["data"][0]["staff_notes"], "Staff notes");
    assert_eq!(body["data"][0].get("created_by"), Some(&Value::Null));
}
