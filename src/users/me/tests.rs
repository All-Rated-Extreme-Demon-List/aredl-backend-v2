#[cfg(test)]
use {
    crate::{
        audit::AuditAction,
        auth::create_test_token,
        list::{
            List,
            levels::test_utils::{
                create_test_level as create_test_aredl_level,
                create_test_level_with_record as create_test_aredl_level_with_record,
                create_test_level_with_record_for_list, get_test_level as get_test_aredl_level,
                get_test_level as get_test_arepl_level,
            },
        },
        test_utils::{assert_error_response, init_test_app},
        users::{
            AccountStatus,
            bans::test_utils::create_test_ban,
            test_utils::{
                create_test_user, latest_audit_entry_for_user, set_test_user_account_status,
                set_test_user_background_level,
            },
        },
    },
    actix_http::StatusCode,
    actix_web::test::{self, read_body_json},
    serde_json::{Value, json},
};

#[actix_web::test]
async fn get_authenticated_user() {
    let (app, db, auth, _) = init_test_app().await;

    let (user_id, username) = create_test_user(&db, None).await;
    let token =
        create_test_token(user_id, &auth.jwt_encoding_key).expect("Failed to generate token");

    let req = test::TestRequest::get()
        .uri("/users/@me")
        .insert_header(("Authorization", format!("Bearer {token}")))
        .to_request();

    let resp = test::call_service(&app, req).await;
    assert!(resp.status().is_success());

    let user: serde_json::Value = read_body_json(resp).await;
    assert_eq!(user["username"], username);
}

#[actix_web::test]
async fn update_authenticated_user() {
    let (app, db, auth, _) = init_test_app().await;
    let (user_id, _) = create_test_user(&db, None).await;
    let user_token =
        create_test_token(user_id, &auth.jwt_encoding_key).expect("Failed to generate token");

    let update_payload = json!({
        "global_name": "Updated Name",
        "description": "Updated description",
        "account_status": 1,
        "country": 10
    });

    let req = test::TestRequest::patch()
        .uri("/users/@me")
        .insert_header(("Authorization", format!("Bearer {user_token}")))
        .set_json(&update_payload)
        .to_request();

    let resp = test::call_service(&app, req).await;
    assert!(resp.status().is_success());

    let updated_user: serde_json::Value = read_body_json(resp).await;

    assert_eq!(updated_user["global_name"], "Updated Name");
    assert_eq!(updated_user["description"], "Updated description");
    assert_eq!(updated_user["account_status"], 1);
    assert_eq!(updated_user["country"], 10);

    let req = test::TestRequest::get()
        .uri("/users/@me")
        .insert_header(("Authorization", format!("Bearer {user_token}")))
        .to_request();

    let resp = test::call_service(&app, req).await;
    assert!(resp.status().is_success());

    let user: serde_json::Value = read_body_json(resp).await;
    assert_eq!(user["global_name"], "Updated Name");
    assert_eq!(user["description"], "Updated description");
    assert_eq!(user["account_status"], 1);
    assert_eq!(user["country"], 10);

    let audit_log = latest_audit_entry_for_user(&db, user_id, AuditAction::Update);

    assert_eq!(audit_log.actor_id, Some(user_id));
    assert_eq!(
        audit_log
            .after
            .expect("Expected after snapshot in audit log for user update")["global_name"],
        "Updated Name"
    );
}

#[actix_web::test]
async fn update_authenticated_user_global_name_too_long() {
    let (app, db, auth, _) = init_test_app().await;
    let (user_id, _) = create_test_user(&db, None).await;
    let user_token =
        create_test_token(user_id, &auth.jwt_encoding_key).expect("Failed to generate token");

    let update_payload = json!({
        "global_name": "a".repeat(36)
    });

    let req = test::TestRequest::patch()
        .uri("/users/@me")
        .insert_header(("Authorization", format!("Bearer {user_token}")))
        .set_json(&update_payload)
        .to_request();

    let resp = test::call_service(&app, req).await;
    assert_eq!(resp.status().as_u16(), 400);
}

#[actix_web::test]
async fn update_authenticated_user_description_too_long() {
    let (app, db, auth, _) = init_test_app().await;
    let (user_id, _) = create_test_user(&db, None).await;
    let user_token =
        create_test_token(user_id, &auth.jwt_encoding_key).expect("Failed to generate token");

    let update_payload = json!({
        "description": "d".repeat(301)
    });

    let req = test::TestRequest::patch()
        .uri("/users/@me")
        .insert_header(("Authorization", format!("Bearer {user_token}")))
        .set_json(&update_payload)
        .to_request();

    let resp = test::call_service(&app, req).await;
    assert_eq!(resp.status().as_u16(), 400);
}

#[actix_web::test]
async fn update_authenticated_user_banned() {
    let (app, db, auth, _) = init_test_app().await;
    let (user_id, _) = create_test_user(&db, None).await;
    let user_token =
        create_test_token(user_id, &auth.jwt_encoding_key).expect("Failed to generate token");

    set_test_user_account_status(&db, user_id, AccountStatus::ListBanned).await;

    let update_payload = json!({
        "account_status": 1
    });

    let req = test::TestRequest::patch()
        .uri("/users/@me")
        .insert_header(("Authorization", format!("Bearer {user_token}")))
        .set_json(&update_payload)
        .to_request();

    let resp = test::call_service(&app, req).await;
    assert_eq!(resp.status().as_u16(), 403);
}

#[actix_web::test]
async fn update_authenticated_user_country_can_only_be_set_once() {
    let (app, db, auth, _) = init_test_app().await;
    let (user_id, _) = create_test_user(&db, None).await;
    let user_token =
        create_test_token(user_id, &auth.jwt_encoding_key).expect("Failed to generate token");

    let req = test::TestRequest::patch()
        .uri("/users/@me")
        .insert_header(("Authorization", format!("Bearer {user_token}")))
        .set_json(json!({ "country": 840 }))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert_eq!(resp.status(), StatusCode::OK);
    let updated_user: serde_json::Value = read_body_json(resp).await;
    assert_eq!(updated_user["country"], 840);

    let req = test::TestRequest::patch()
        .uri("/users/@me")
        .insert_header(("Authorization", format!("Bearer {user_token}")))
        .set_json(json!({ "country": 124 }))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert_error_response!(
        resp,
        StatusCode::BAD_REQUEST,
        Some("You can only set your country once. Please contact a staff member to change it.")
    );
}

#[actix_web::test]
async fn update_background_level_aredl() {
    let (app, db, auth, _) = init_test_app().await;
    let (user_id, _) = create_test_user(&db, None).await;
    let token =
        create_test_token(user_id, &auth.jwt_encoding_key).expect("Failed to generate token");

    let (level_uuid, _) = create_test_aredl_level_with_record(&db, user_id).await;

    let level_id = get_test_aredl_level(&db, level_uuid).await.level_id;

    let req = test::TestRequest::patch()
        .uri("/users/@me")
        .insert_header(("Authorization", format!("Bearer {token}")))
        .set_json(json!({ "background_level": level_id }))
        .to_request();

    let resp = test::call_service(&app, req).await;
    assert!(resp.status().is_success());

    let updated: serde_json::Value = read_body_json(resp).await;
    assert_eq!(updated["background_level"], level_id);
}

#[actix_web::test]
async fn update_background_level_arepl() {
    let (app, db, auth, _) = init_test_app().await;
    let (user_id, _) = create_test_user(&db, None).await;
    let token =
        create_test_token(user_id, &auth.jwt_encoding_key).expect("Failed to generate token");

    let (level_uuid, _) =
        create_test_level_with_record_for_list(&db, List::Platformer, user_id).await;

    let level_id = get_test_arepl_level(&db, level_uuid).await.level_id;

    let req = test::TestRequest::patch()
        .uri("/users/@me")
        .insert_header(("Authorization", format!("Bearer {token}")))
        .set_json(json!({ "background_level": level_id }))
        .to_request();

    let resp = test::call_service(&app, req).await;
    assert!(resp.status().is_success());

    let updated: serde_json::Value = read_body_json(resp).await;
    assert_eq!(updated["background_level"], level_id);
}

#[actix_web::test]
async fn update_background_level_not_beaten() {
    let (app, db, auth, _) = init_test_app().await;
    let (user_id, _) = create_test_user(&db, None).await;
    let token =
        create_test_token(user_id, &auth.jwt_encoding_key).expect("Failed to generate token");

    let level_uuid = create_test_aredl_level(&db).await;

    let level_id = get_test_aredl_level(&db, level_uuid).await.level_id;

    let req = test::TestRequest::patch()
        .uri("/users/@me")
        .insert_header(("Authorization", format!("Bearer {token}")))
        .set_json(json!({ "background_level": level_id }))
        .to_request();

    let resp = test::call_service(&app, req).await;
    assert_eq!(resp.status().as_u16(), 400);
}

#[actix_web::test]
async fn reset_background_level_to_null() {
    let (app, db, auth, _) = init_test_app().await;
    let (user_id, _) = create_test_user(&db, None).await;
    let token =
        create_test_token(user_id, &auth.jwt_encoding_key).expect("Failed to generate token");

    let (level_uuid, _) = create_test_aredl_level_with_record(&db, user_id).await;

    let level_id = get_test_aredl_level(&db, level_uuid).await.level_id;

    set_test_user_background_level(&db, user_id, level_id).await;

    let req = test::TestRequest::patch()
        .uri("/users/@me")
        .insert_header(("Authorization", format!("Bearer {token}")))
        .set_json(json!({ "background_level": null }))
        .to_request();

    let resp = test::call_service(&app, req).await;
    assert!(resp.status().is_success());

    let req = test::TestRequest::get()
        .uri("/users/@me")
        .insert_header(("Authorization", format!("Bearer {token}")))
        .to_request();
    let resp = test::call_service(&app, req).await;
    let updated: serde_json::Value = read_body_json(resp).await;
    assert!(updated["background_level"].is_null());
}

#[actix_web::test]
async fn sync_badges_and_feature_badge() {
    let (app, db, auth, _) = init_test_app().await;
    let (user_id, _) = create_test_user(&db, None).await;
    let token =
        create_test_token(user_id, &auth.jwt_encoding_key).expect("Failed to generate token");

    for _ in 0..5 {
        create_test_aredl_level_with_record(&db, user_id).await;
    }

    let sync_req = test::TestRequest::post()
        .uri("/users/@me/sync")
        .insert_header(("Authorization", format!("Bearer {token}")))
        .to_request();

    let sync_resp = test::call_service(&app, sync_req).await;
    assert!(sync_resp.status().is_success());

    let sync_body: serde_json::Value = read_body_json(sync_resp).await;
    let badge_code = "global.level_completion.5";
    assert!(
        sync_body
            .as_array()
            .unwrap()
            .iter()
            .any(|badge| badge["badge_code"] == badge_code)
    );

    let patch_req = test::TestRequest::patch()
        .uri("/users/@me")
        .insert_header(("Authorization", format!("Bearer {token}")))
        .set_json(json!({ "featured_badge_code": badge_code }))
        .to_request();

    let patch_resp = test::call_service(&app, patch_req).await;
    assert!(patch_resp.status().is_success());

    let me_req = test::TestRequest::get()
        .uri("/users/@me")
        .insert_header(("Authorization", format!("Bearer {token}")))
        .to_request();

    let me_resp = test::call_service(&app, me_req).await;
    assert!(me_resp.status().is_success());

    let me_body: serde_json::Value = read_body_json(me_resp).await;
    assert_eq!(me_body["featured_badge_code"], badge_code);
    assert!(
        me_body["badges"]
            .as_array()
            .unwrap()
            .iter()
            .any(|badge| badge["badge_code"] == badge_code)
    );
}

#[actix_web::test]
async fn cannot_feature_locked_badge() {
    let (app, db, auth, _) = init_test_app().await;
    let (user_id, _) = create_test_user(&db, None).await;
    let token =
        create_test_token(user_id, &auth.jwt_encoding_key).expect("Failed to generate token");

    let req = test::TestRequest::patch()
        .uri("/users/@me")
        .insert_header(("Authorization", format!("Bearer {token}")))
        .set_json(json!({ "featured_badge_code": "global.level_completion.5" }))
        .to_request();

    let resp = test::call_service(&app, req).await;
    assert_eq!(resp.status().as_u16(), 400);
}

#[actix_web::test]
async fn get_own_bans_hides_staff_notes() {
    let (app, db, auth, _) = init_test_app().await;
    let (user, _) = create_test_user(&db, None).await;
    let (other, _) = create_test_user(&db, None).await;
    let ban_id = create_test_ban(&db, user, AccountStatus::ListBanned);
    create_test_ban(&db, other, AccountStatus::ListBanned);
    let token = create_test_token(user, &auth.jwt_encoding_key).unwrap();

    let req = test::TestRequest::get()
        .uri("/users/@me/bans")
        .insert_header(("Authorization", format!("Bearer {token}")))
        .to_request();
    let response = test::call_service(&app, req).await;
    assert_eq!(response.status(), StatusCode::OK);
    let bans: Vec<Value> = read_body_json(response).await;
    assert_eq!(bans.len(), 1);
    assert_eq!(bans[0]["id"], ban_id.to_string());
    assert!(bans[0].get("staff_notes").is_none());
}

#[actix_web::test]
async fn geolocate_sets_country_from_cloudflare_header() {
    let (app, db, auth, _) = init_test_app().await;
    let (user_id, _) = create_test_user(&db, None).await;
    let user_token =
        create_test_token(user_id, &auth.jwt_encoding_key).expect("Failed to generate token");

    let req = test::TestRequest::post()
        .uri("/users/@me/geolocate")
        .insert_header(("Authorization", format!("Bearer {user_token}")))
        .insert_header(("CF-IPCountry", "DE"))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert_eq!(resp.status(), StatusCode::OK);
    let updated_user: Value = read_body_json(resp).await;
    assert_eq!(updated_user["country"], 276);

    let req = test::TestRequest::post()
        .uri("/users/@me/geolocate")
        .insert_header(("Authorization", format!("Bearer {user_token}")))
        .insert_header(("CF-IPCountry", "US"))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert_error_response!(
        resp,
        StatusCode::BAD_REQUEST,
        Some("You can only set your country once. Please contact a staff member to change it.")
    );
}

#[actix_web::test]
async fn geolocate_rejects_unknown_country() {
    let (app, db, auth, _) = init_test_app().await;
    let (user_id, _) = create_test_user(&db, None).await;
    let user_token =
        create_test_token(user_id, &auth.jwt_encoding_key).expect("Failed to generate token");

    for header in [None, Some("XX"), Some("T1")] {
        let mut req = test::TestRequest::post()
            .uri("/users/@me/geolocate")
            .insert_header(("Authorization", format!("Bearer {user_token}")));
        if let Some(value) = header {
            req = req.insert_header(("CF-IPCountry", value));
        }
        let resp = test::call_service(&app, req.to_request()).await;
        assert_error_response!(
            resp,
            StatusCode::BAD_REQUEST,
            Some("Could not determine your country from your location.")
        );
    }
}
