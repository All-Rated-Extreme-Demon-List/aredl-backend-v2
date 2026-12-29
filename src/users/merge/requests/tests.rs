#[cfg(test)]
use {
    crate::{
        audit::AuditAction,
        auth::{Permission, create_test_token},
        list::{
            levels::test_utils::create_test_level_with_record,
            records::test_utils::test_records_for_user,
        },
        test_utils::*,
        users::{
            merge::requests::test_utils::{
                create_test_merge_req, get_test_merge_request, get_test_merge_request_optional,
                is_test_user_merge_request_banned, set_test_merge_request_claimed,
                set_test_merge_request_rejected,
            },
            test_utils::{
                create_test_placeholder_user, create_test_user, latest_audit_entry_for_user,
            },
        },
    },
    actix_http::StatusCode,
    actix_web::test::{self, read_body_json},
    serde_json::json,
};

#[actix_web::test]
async fn create_merge_request() {
    let (app, db, auth, _) = init_test_app().await;

    let (user_1_id, _) = create_test_user(&db, Some(Permission::MergeReview)).await;
    let (user_2_id, _) = create_test_placeholder_user(&db).await;
    let token =
        create_test_token(user_1_id, &auth.jwt_encoding_key).expect("Failed to generate token");

    let req_data = json!({
        "secondary_user": user_2_id.to_string()
    });

    let req = test::TestRequest::post()
        .uri("/users/merge/requests")
        .insert_header(("Authorization", format!("Bearer {token}")))
        .set_json(&req_data)
        .to_request();

    let resp = test::call_service(&app, req).await;
    assert!(resp.status().is_success(), "status is {}", resp.status());

    let body: serde_json::Value = read_body_json(resp).await;

    assert_eq!(
        body["secondary_user"].as_str().unwrap().to_owned(),
        user_2_id.to_string(),
        "Secondary users do not match!"
    );
    assert_eq!(
        body["primary_user"].as_str().unwrap().to_owned(),
        user_1_id.to_string(),
        "Primary users do not match!"
    );
    assert!(
        !body["is_rejected"].as_bool().unwrap(),
        "Request is rejected!"
    );
    assert!(
        !body["is_claimed"].as_bool().unwrap(),
        "Request is claimed!"
    );
}

#[actix_web::test]
async fn accept_merge_request() {
    let (app, db, auth, _) = init_test_app().await;

    let (user_1_id, _) = create_test_user(&db, None).await;
    let (user_2_id, _) = create_test_placeholder_user(&db).await;
    let (mod_id, _) = create_test_user(&db, Some(Permission::MergeReview)).await;
    let token =
        create_test_token(mod_id, &auth.jwt_encoding_key).expect("Failed to generate token");

    let (_, user_1_record_id) = create_test_level_with_record(&db, user_1_id).await;
    let (_, user_2_record_id) = create_test_level_with_record(&db, user_2_id).await;

    let merge = create_test_merge_req(&db, user_1_id, user_2_id).await;

    let req = test::TestRequest::post()
        .uri(format!("/users/merge/requests/{merge}/accept").as_str())
        .insert_header(("Authorization", format!("Bearer {token}")))
        .to_request();

    let res = test::call_service(&app, req).await;
    assert_eq!(res.status(), StatusCode::NO_CONTENT);
    assert!(test::read_body(res).await.is_empty());

    let records = test_records_for_user(&db, user_1_id);

    assert_eq!(records.len(), 2, "User does not have exactly 2 records!");
    assert!(
        records.iter().any(|x| x.id == user_1_record_id),
        "Did not return first record!"
    );
    assert!(
        records.iter().any(|x| x.id == user_2_record_id),
        "Did not return second record!"
    );

    let merge_exists = get_test_merge_request_optional(&db, merge).is_some();

    assert!(!merge_exists, "Merge request exists!");
}

#[actix_web::test]
async fn reject_merge_request() {
    let (app, db, auth, _) = init_test_app().await;

    let (user_1_id, _) = create_test_user(&db, None).await;
    let (user_2_id, _) = create_test_placeholder_user(&db).await;
    let (mod_id, _) = create_test_user(&db, Some(Permission::MergeReview)).await;
    let token =
        create_test_token(mod_id, &auth.jwt_encoding_key).expect("Failed to generate token");

    create_test_level_with_record(&db, user_1_id).await;
    create_test_level_with_record(&db, user_2_id).await;

    let merge = create_test_merge_req(&db, user_1_id, user_2_id).await;

    let req = test::TestRequest::post()
        .uri(format!("/users/merge/requests/{merge}/reject").as_str())
        .insert_header(("Authorization", format!("Bearer {token}")))
        .to_request();

    let res = test::call_service(&app, req).await;
    assert!(res.status().is_success(), "status is {}", res.status());
    let body: serde_json::Value = read_body_json(res).await;

    let records = test_records_for_user(&db, user_1_id).len();

    assert_eq!(records, 1, "User does not have exactly 1 record!");

    assert!(
        body["is_rejected"].as_bool().unwrap(),
        "Request is not marked as rejected!"
    );
}

#[actix_web::test]
async fn create_merge_request_rejects_self_merge() {
    let (app, db, auth, _) = init_test_app().await;

    let (user_id, _) = create_test_user(&db, Some(Permission::MergeReview)).await;
    let token =
        create_test_token(user_id, &auth.jwt_encoding_key).expect("Failed to generate token");

    let req_data = json!({
        "secondary_user": user_id.to_string()
    });

    let req = test::TestRequest::post()
        .uri("/users/merge/requests")
        .insert_header(("Authorization", format!("Bearer {token}")))
        .set_json(&req_data)
        .to_request();

    let resp = test::call_service(&app, req).await;
    assert_error_response!(
        resp,
        StatusCode::UNPROCESSABLE_ENTITY,
        Some("You cannot merge your account with itself."),
    );
}

#[actix_web::test]
async fn create_merge_request_rejects_unknown_user() {
    let (app, db, auth, _) = init_test_app().await;

    let (user_id, _) = create_test_user(&db, Some(Permission::MergeReview)).await;
    let token =
        create_test_token(user_id, &auth.jwt_encoding_key).expect("Failed to generate token");

    let req_data = json!({
        "secondary_user": uuid::Uuid::new_v4().to_string()
    });

    let req = test::TestRequest::post()
        .uri("/users/merge/requests")
        .insert_header(("Authorization", format!("Bearer {token}")))
        .set_json(&req_data)
        .to_request();

    let resp = test::call_service(&app, req).await;
    assert_error_response!(
        resp,
        StatusCode::NOT_FOUND,
        Some("The secondary user does not exist."),
    );
}

#[actix_web::test]
async fn create_merge_request_rejects_non_placeholder_user() {
    let (app, db, auth, _) = init_test_app().await;

    let (user_id, _) = create_test_user(&db, Some(Permission::MergeReview)).await;
    let (secondary_id, _) = create_test_user(&db, None).await;
    let token =
        create_test_token(user_id, &auth.jwt_encoding_key).expect("Failed to generate token");

    let req_data = json!({
        "secondary_user": secondary_id.to_string()
    });

    let req = test::TestRequest::post()
        .uri("/users/merge/requests")
        .insert_header(("Authorization", format!("Bearer {token}")))
        .set_json(&req_data)
        .to_request();

    let resp = test::call_service(&app, req).await;
    assert_error_response!(
        resp,
        StatusCode::CONFLICT,
        Some(
            "You can only submit merge requests for placeholder users. To merge your account with a user that is already linked to another discord account, please make a support post on our discord server."
        ),
    );
}

#[actix_web::test]
async fn create_merge_request_rejects_duplicate_submission() {
    let (app, db, auth, _) = init_test_app().await;

    let (user_1_id, _) = create_test_user(&db, Some(Permission::MergeReview)).await;
    let (user_2_id, _) = create_test_placeholder_user(&db).await;
    let token =
        create_test_token(user_1_id, &auth.jwt_encoding_key).expect("Failed to generate token");

    create_test_merge_req(&db, user_1_id, user_2_id).await;

    let req_data = json!({
        "secondary_user": user_2_id.to_string()
    });

    let req = test::TestRequest::post()
        .uri("/users/merge/requests")
        .insert_header(("Authorization", format!("Bearer {token}")))
        .set_json(&req_data)
        .to_request();

    let resp = test::call_service(&app, req).await;
    assert_error_response!(
        resp,
        StatusCode::CONFLICT,
        Some(
            "You already submitted a merge request for your account. Please wait until it's either accepted or denied before submitting a new one."
        ),
    );
}

#[actix_web::test]
async fn create_merge_request_after_denial() {
    let (app, db, auth, _) = init_test_app().await;

    let (user_id, _) = create_test_user(&db, None).await;
    let (denied_id, _) = create_test_placeholder_user(&db).await;
    let (other_id, _) = create_test_placeholder_user(&db).await;
    let token =
        create_test_token(user_id, &auth.jwt_encoding_key).expect("Failed to generate token");

    let submit = |secondary_id: uuid::Uuid| {
        test::TestRequest::post()
            .uri("/users/merge/requests")
            .insert_header(("Authorization", format!("Bearer {token}")))
            .set_json(json!({ "secondary_user": secondary_id }))
            .to_request()
    };

    let denied_merge = create_test_merge_req(&db, user_id, denied_id).await;
    set_test_merge_request_rejected(&db, denied_merge, true);

    let resp = test::call_service(&app, submit(denied_id)).await;
    assert_error_response!(
        resp,
        StatusCode::CONFLICT,
        Some(
            "Your previous request to merge with this user was denied. You cannot submit another one for the same user."
        ),
    );

    let resp = test::call_service(&app, submit(other_id)).await;
    assert_eq!(resp.status(), StatusCode::OK);
    let body: serde_json::Value = read_body_json(resp).await;
    assert_ne!(body["id"], denied_merge.to_string());
    assert!(get_test_merge_request(&db, denied_merge).is_rejected);

    let resp = test::call_service(&app, submit(denied_id)).await;
    assert_error_response!(
        resp,
        StatusCode::CONFLICT,
        Some(
            "You already submitted a merge request for your account. Please wait until it's either accepted or denied before submitting a new one."
        ),
    );
}

#[actix_web::test]
async fn list_merge_requests() {
    let (app, db, auth, _) = init_test_app().await;

    let (user_1_id, _) = create_test_user(&db, None).await;
    let (user_2_id, _) = create_test_placeholder_user(&db).await;
    let (mod_id, _) = create_test_user(&db, Some(Permission::MergeReview)).await;
    let token =
        create_test_token(mod_id, &auth.jwt_encoding_key).expect("Failed to generate token");

    let merge = create_test_merge_req(&db, user_1_id, user_2_id).await;

    let req = test::TestRequest::get()
        .uri("/users/merge/requests")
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
            .any(|r| r["id"] == merge.to_string())
    );
}

#[actix_web::test]
async fn find_merge_request() {
    let (app, db, auth, _) = init_test_app().await;

    let (user_1_id, _) = create_test_user(&db, None).await;
    let (user_2_id, _) = create_test_placeholder_user(&db).await;
    let (mod_id, _) = create_test_user(&db, Some(Permission::MergeReview)).await;
    let token =
        create_test_token(mod_id, &auth.jwt_encoding_key).expect("Failed to generate token");

    let merge = create_test_merge_req(&db, user_1_id, user_2_id).await;

    let req = test::TestRequest::get()
        .uri(&format!("/users/merge/requests/{merge}"))
        .insert_header(("Authorization", format!("Bearer {token}")))
        .to_request();

    let resp = test::call_service(&app, req).await;
    assert!(resp.status().is_success(), "status is {}", resp.status());
    let body: serde_json::Value = read_body_json(resp).await;
    assert_eq!(body["id"].as_str().unwrap(), merge.to_string());
}

#[actix_web::test]
async fn list_merge_requests_filter_is_claimed() {
    let (app, db, auth, _) = init_test_app().await;

    let (user_1_id, _) = create_test_user(&db, None).await;
    let (user_2_id, _) = create_test_placeholder_user(&db).await;
    let (user_3_id, _) = create_test_user(&db, None).await;
    let (mod_id, _) = create_test_user(&db, Some(Permission::MergeReview)).await;
    let token =
        create_test_token(mod_id, &auth.jwt_encoding_key).expect("Failed to generate token");

    let claimed_merge = create_test_merge_req(&db, user_1_id, user_2_id).await;
    let unclaimed_merge = create_test_merge_req(&db, user_3_id, user_2_id).await;

    set_test_merge_request_claimed(&db, claimed_merge, true);

    let req = test::TestRequest::get()
        .uri("/users/merge/requests?claimed_filter=true")
        .insert_header(("Authorization", format!("Bearer {token}")))
        .to_request();

    let resp = test::call_service(&app, req).await;
    assert!(resp.status().is_success(), "status is {}", resp.status());

    let body: serde_json::Value = read_body_json(resp).await;
    let ids: Vec<String> = body["data"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["id"].as_str().unwrap().to_owned())
        .collect();
    assert!(ids.contains(&claimed_merge.to_string()));
    assert!(!ids.contains(&unclaimed_merge.to_string()));
}

#[actix_web::test]
async fn list_merge_requests_filter_is_rejected() {
    let (app, db, auth, _) = init_test_app().await;

    let (user_1_id, _) = create_test_user(&db, None).await;
    let (user_2_id, _) = create_test_placeholder_user(&db).await;
    let (user_3_id, _) = create_test_user(&db, None).await;
    let (mod_id, _) = create_test_user(&db, Some(Permission::MergeReview)).await;
    let token =
        create_test_token(mod_id, &auth.jwt_encoding_key).expect("Failed to generate token");

    let rejected_merge = create_test_merge_req(&db, user_1_id, user_2_id).await;
    let pending_merge = create_test_merge_req(&db, user_3_id, user_2_id).await;

    set_test_merge_request_rejected(&db, rejected_merge, true);

    let req = test::TestRequest::get()
        .uri("/users/merge/requests?rejected_filter=true")
        .insert_header(("Authorization", format!("Bearer {token}")))
        .to_request();

    let resp = test::call_service(&app, req).await;
    assert!(resp.status().is_success(), "status is {}", resp.status());

    let body: serde_json::Value = read_body_json(resp).await;
    let ids: Vec<String> = body["data"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["id"].as_str().unwrap().to_owned())
        .collect();
    assert!(ids.contains(&rejected_merge.to_string()));
    assert!(!ids.contains(&pending_merge.to_string()));
}

#[actix_web::test]
async fn list_merge_requests_filter_user() {
    let (app, db, auth, _) = init_test_app().await;

    let (user_1_id, user_1_name) = create_test_user(&db, None).await;
    let (user_2_id, _) = create_test_placeholder_user(&db).await;
    let (user_3_id, _) = create_test_user(&db, None).await;
    let (user_4_id, _) = create_test_placeholder_user(&db).await;
    let (mod_id, _) = create_test_user(&db, Some(Permission::MergeReview)).await;
    let token =
        create_test_token(mod_id, &auth.jwt_encoding_key).expect("Failed to generate token");

    let matching_merge = create_test_merge_req(&db, user_1_id, user_2_id).await;
    let other_merge = create_test_merge_req(&db, user_3_id, user_4_id).await;

    let req = test::TestRequest::get()
        .uri(&format!("/users/merge/requests?user_filter={user_1_name}"))
        .insert_header(("Authorization", format!("Bearer {token}")))
        .to_request();

    let resp = test::call_service(&app, req).await;
    assert!(resp.status().is_success(), "status is {}", resp.status());

    let body: serde_json::Value = read_body_json(resp).await;
    let ids: Vec<String> = body["data"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["id"].as_str().unwrap().to_owned())
        .collect();
    assert!(ids.contains(&matching_merge.to_string()));
    assert!(!ids.contains(&other_merge.to_string()));
}

#[actix_web::test]
async fn claim_merge_request() {
    let (app, db, auth, _) = init_test_app().await;

    let (user_1_id, _) = create_test_user(&db, None).await;
    let (user_2_id, _) = create_test_placeholder_user(&db).await;
    let (user_3_id, _) = create_test_user(&db, None).await;
    let (mod_id, _) = create_test_user(&db, Some(Permission::MergeReview)).await;
    let token =
        create_test_token(mod_id, &auth.jwt_encoding_key).expect("Failed to generate token");

    let merge_1 = create_test_merge_req(&db, user_1_id, user_2_id).await;
    create_test_merge_req(&db, user_3_id, user_2_id).await;

    let req = test::TestRequest::post()
        .uri("/users/merge/requests/claim")
        .insert_header(("Authorization", format!("Bearer {token}")))
        .to_request();

    let resp = test::call_service(&app, req).await;
    assert!(resp.status().is_success(), "status is {}", resp.status());

    let body: serde_json::Value = read_body_json(resp).await;
    assert!(
        body["id"].as_str().unwrap() == merge_1.to_string(),
        "Claimed merge request does not match oldest request ID!"
    );
}

#[actix_web::test]
async fn claim_merge_request_when_none_exist() {
    let (app, db, auth, _) = init_test_app().await;

    let (mod_id, _) = create_test_user(&db, Some(Permission::MergeReview)).await;
    let token =
        create_test_token(mod_id, &auth.jwt_encoding_key).expect("Failed to generate token");

    let req = test::TestRequest::post()
        .uri("/users/merge/requests/claim")
        .insert_header(("Authorization", format!("Bearer {token}")))
        .to_request();

    let resp = test::call_service(&app, req).await;
    assert_eq!(resp.status(), StatusCode::NO_CONTENT);

    assert!(test::read_body(resp).await.is_empty());
}

#[actix_web::test]
async fn unclaim_merge_request() {
    let (app, db, auth, _) = init_test_app().await;

    let (user_1_id, _) = create_test_user(&db, None).await;
    let (user_2_id, _) = create_test_placeholder_user(&db).await;
    let (mod_id, _) = create_test_user(&db, Some(Permission::MergeReview)).await;
    let token =
        create_test_token(mod_id, &auth.jwt_encoding_key).expect("Failed to generate token");

    let merge = create_test_merge_req(&db, user_1_id, user_2_id).await;

    set_test_merge_request_claimed(&db, merge, true);

    let req = test::TestRequest::post()
        .uri(&format!("/users/merge/requests/{merge}/unclaim"))
        .insert_header(("Authorization", format!("Bearer {token}")))
        .to_request();

    let resp = test::call_service(&app, req).await;
    assert!(resp.status().is_success(), "status is {}", resp.status());

    let claimed = get_test_merge_request(&db, merge).is_claimed;
    assert!(!claimed, "Request should be unclaimed");
}

#[actix_web::test]
async fn merge_request_ban_and_unban() {
    let (app, db, auth, _) = init_test_app().await;

    let (user_id, _) = create_test_user(&db, None).await;
    let (placeholder_id, _) = create_test_placeholder_user(&db).await;
    let (mod_id, _) = create_test_user(&db, Some(Permission::MergeReview)).await;
    let user_token = create_test_token(user_id, &auth.jwt_encoding_key).unwrap();
    let mod_token = create_test_token(mod_id, &auth.jwt_encoding_key).unwrap();

    let submit = || {
        test::TestRequest::post()
            .uri("/users/merge/requests")
            .insert_header(("Authorization", format!("Bearer {user_token}")))
            .set_json(json!({ "secondary_user": placeholder_id }))
            .to_request()
    };

    let req = test::TestRequest::post()
        .uri(&format!("/users/merge/requests/bans/{user_id}"))
        .insert_header(("Authorization", format!("Bearer {mod_token}")))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert_eq!(resp.status(), StatusCode::OK);
    let body: serde_json::Value = read_body_json(resp).await;
    assert_eq!(body["merge_request_banned"], true);

    let entry = latest_audit_entry_for_user(&db, user_id, AuditAction::Update);
    assert_eq!(entry.actor_id, Some(mod_id));
    assert_eq!(entry.after.unwrap()["merge_request_banned"], true);

    let resp = test::call_service(&app, submit()).await;
    assert_eq!(resp.status(), StatusCode::FORBIDDEN);
    let body: serde_json::Value = read_body_json(resp).await;
    assert_eq!(
        body["message"],
        "You have been banned from submitting merge requests."
    );

    let req = test::TestRequest::delete()
        .uri(&format!("/users/merge/requests/bans/{user_id}"))
        .insert_header(("Authorization", format!("Bearer {mod_token}")))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert_eq!(resp.status(), StatusCode::OK);
    assert!(!is_test_user_merge_request_banned(&db, user_id));

    let resp = test::call_service(&app, submit()).await;
    assert_eq!(resp.status(), StatusCode::OK);
}

#[actix_web::test]
async fn merge_request_ban_requires_permission_and_privilege() {
    let (app, db, auth, _) = init_test_app().await;

    let (user_id, _) = create_test_user(&db, None).await;
    let (mod_id, _) = create_test_user(&db, Some(Permission::MergeReview)).await;
    let (peer_id, _) = create_test_user(&db, Some(Permission::MergeReview)).await;

    // no permission, then a target with an equal privilege level
    for (actor_id, target_id) in [(user_id, peer_id), (mod_id, peer_id)] {
        let token = create_test_token(actor_id, &auth.jwt_encoding_key).unwrap();
        for method in [test::TestRequest::post(), test::TestRequest::delete()] {
            let req = method
                .uri(&format!("/users/merge/requests/bans/{target_id}"))
                .insert_header(("Authorization", format!("Bearer {token}")))
                .to_request();
            let resp = test::call_service(&app, req).await;
            assert_eq!(resp.status(), StatusCode::FORBIDDEN);
        }
        assert!(!is_test_user_merge_request_banned(&db, target_id));
    }
}

#[actix_web::test]
async fn merge_request_ban_carries_over_on_merge() {
    let (app, db, auth, _) = init_test_app().await;

    let (primary_id, _) = create_test_user(&db, None).await;
    let (secondary_id, _) = create_test_user(&db, None).await;
    let (ban_mod_id, _) = create_test_user(&db, Some(Permission::MergeReview)).await;
    let (merge_mod_id, _) = create_test_user(&db, Some(Permission::DirectMerge)).await;
    let ban_token = create_test_token(ban_mod_id, &auth.jwt_encoding_key).unwrap();
    let merge_token = create_test_token(merge_mod_id, &auth.jwt_encoding_key).unwrap();

    let req = test::TestRequest::post()
        .uri(&format!("/users/merge/requests/bans/{secondary_id}"))
        .insert_header(("Authorization", format!("Bearer {ban_token}")))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert_eq!(resp.status(), StatusCode::OK);

    let req = test::TestRequest::post()
        .uri("/users/merge")
        .insert_header(("Authorization", format!("Bearer {merge_token}")))
        .set_json(json!({ "primary_user": primary_id, "secondary_user": secondary_id }))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert_eq!(resp.status(), StatusCode::NO_CONTENT);

    assert!(is_test_user_merge_request_banned(&db, primary_id));
}

#[actix_web::test]
async fn merge_request_ban_is_only_visible_to_staff() {
    let (app, db, auth, _) = init_test_app().await;

    let (user_id, _) = create_test_user(&db, None).await;
    let (mod_id, _) = create_test_user(&db, Some(Permission::MergeReview)).await;
    let (other_staff_id, _) = create_test_user(&db, Some(Permission::UserModify)).await;
    let user_token = create_test_token(user_id, &auth.jwt_encoding_key).unwrap();
    let mod_token = create_test_token(mod_id, &auth.jwt_encoding_key).unwrap();
    let other_staff_token = create_test_token(other_staff_id, &auth.jwt_encoding_key).unwrap();

    let req = test::TestRequest::post()
        .uri(&format!("/users/merge/requests/bans/{user_id}"))
        .insert_header(("Authorization", format!("Bearer {mod_token}")))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert_eq!(resp.status(), StatusCode::OK);

    let user_uri = format!("/users/{user_id}");
    for (uri, token, expected) in [
        (user_uri.as_str(), Some(&mod_token), Some(true)),
        (user_uri.as_str(), None, None),
        (user_uri.as_str(), Some(&user_token), None),
        (user_uri.as_str(), Some(&other_staff_token), None),
        ("/users/@me", Some(&user_token), None),
    ] {
        let mut req = test::TestRequest::get().uri(uri);
        if let Some(token) = token {
            req = req.insert_header(("Authorization", format!("Bearer {token}")));
        }
        let resp = test::call_service(&app, req.to_request()).await;
        assert_eq!(resp.status(), StatusCode::OK);
        let body: serde_json::Value = read_body_json(resp).await;
        assert_eq!(
            body.get("merge_request_banned")
                .and_then(serde_json::Value::as_bool),
            expected,
            "unexpected visibility on {uri}"
        );
    }

    let req = test::TestRequest::get().uri("/users").to_request();
    let body = test::read_body(test::call_service(&app, req).await).await;
    assert!(!String::from_utf8_lossy(&body).contains("merge_request_banned"));
}
