#[cfg(test)]
use {
    crate::{
        auth::{Permission, create_test_token},
        clans::test_utils::{create_test_clan, create_test_clan_member},
        list::{
            List,
            levels::custom_copies::test_utils::create_test_custom_copy,
            levels::test_utils::{
                add_test_level_creators, add_test_level_to_pack, clear_test_position_history,
                create_test_level, create_test_level_with_record,
                latest_test_position_history_created_at, refresh_test_position_history,
                set_test_level_gd_id,
            },
            levels::updates::test_utils::create_test_update,
            packs::test_utils::create_test_pack,
        },
        test_utils::*,
        users::test_utils::create_test_user,
    },
    actix_web::test::{self, read_body_json},
    serde_json::json,
    tokio::time::{Duration, sleep},
};

#[actix_web::test]
async fn create_level() {
    let (app, db, auth, _) = init_test_app().await;

    let (user_id, _) = create_test_user(&db, Some(Permission::LevelModify)).await;
    let token =
        create_test_token(user_id, &auth.jwt_encoding_key).expect("Failed to generate token");

    let level_data = json!({
        "name": "Test Level",
        "position": 1,
        "level_id": 123_456,
        "publisher_id": user_id.to_string(),
        "status": "MainList",
        "two_player": false
    });
    let req = test::TestRequest::post()
        .uri("/classic/levels")
        .insert_header(("Authorization", format!("Bearer {token}")))
        .set_json(&level_data)
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert_eq!(resp.status(), actix_http::StatusCode::CREATED);

    let body: serde_json::Value = read_body_json(resp).await;
    assert_eq!(
        level_data["level_id"].as_i64().unwrap(),
        body["level_id"].as_i64().unwrap(),
        "Level IDs do not match!"
    );
}

#[actix_web::test]
async fn rebuild_position_history() {
    let (app, db, auth, _) = init_test_app().await;
    let (user, _) = create_test_user(&db, Some(Permission::MaintenanceRun)).await;
    let token = create_test_token(user, &auth.jwt_encoding_key).unwrap();
    let level = create_test_level(&db).await;
    refresh_test_position_history(&db).await;
    let uri = format!("/classic/levels/{level}/history");
    let response = test::call_service(&app, test::TestRequest::get().uri(&uri).to_request()).await;
    assert_eq!(response.status(), actix_http::StatusCode::OK);
    let expected: serde_json::Value = read_body_json(response).await;
    assert!(!expected.as_array().unwrap().is_empty());

    clear_test_position_history(&db);
    let request = test::TestRequest::post()
        .uri("/classic/levels/history/rebuild")
        .insert_header(("Authorization", format!("Bearer {token}")))
        .to_request();
    let response = test::call_service(&app, request).await;
    assert_eq!(response.status(), actix_http::StatusCode::NO_CONTENT);
    let response = test::call_service(&app, test::TestRequest::get().uri(&uri).to_request()).await;
    let restored: serde_json::Value = read_body_json(response).await;
    assert_eq!(restored, expected);
}

#[actix_web::test]
async fn list_levels() {
    let (app, db, _, _) = init_test_app().await;

    create_test_level(&db).await;
    create_test_level(&db).await;
    create_test_level(&db).await;

    let req = test::TestRequest::get().uri("/classic/levels").to_request();
    let resp = test::call_service(&app, req).await;
    assert!(resp.status().is_success(), "status is {}", resp.status());

    let body: serde_json::Value = read_body_json(resp).await;
    assert_eq!(
        body.as_array().unwrap().len(),
        3,
        "Response doesn't have 3 levels!"
    );
    assert_eq!(
        body[0].as_object().unwrap()["position"].as_i64().unwrap(),
        1,
        "First level returned is not the top 1!"
    );
    assert!(
        body[0]
            .as_object()
            .unwrap()
            .get("completed_by_user")
            .is_none(),
        "Unauthenticated response should not include completed_by_user"
    );
    assert!(body[0].get("completed_by_clan").is_none());
}

#[actix_web::test]
async fn list_levels_with_completion_status_when_authenticated() {
    let (app, db, auth, _) = init_test_app().await;
    let (user_id, _) = create_test_user(&db, None).await;
    let token =
        create_test_token(user_id, &auth.jwt_encoding_key).expect("Failed to generate token");
    let (completed_level_id, _) = create_test_level_with_record(&db, user_id).await;
    let incomplete_level_id = create_test_level(&db).await;

    let req = test::TestRequest::get()
        .uri("/classic/levels")
        .insert_header(("Authorization", format!("Bearer {token}")))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert!(resp.status().is_success(), "status is {}", resp.status());

    let body: serde_json::Value = read_body_json(resp).await;
    let levels = body.as_array().expect("Response should be an array");
    assert!(
        levels
            .iter()
            .all(|level| level.get("completed_by_clan").is_none())
    );

    let completed_level = levels
        .iter()
        .find(|level| level["id"].as_str() == Some(completed_level_id.to_string().as_str()))
        .expect("Completed level should be present");
    assert_eq!(
        completed_level["completed_by_user"].as_bool(),
        Some(true),
        "Completed level should be marked as completed"
    );

    let incomplete_level = levels
        .iter()
        .find(|level| level["id"].as_str() == Some(incomplete_level_id.to_string().as_str()))
        .expect("Incomplete level should be present");
    assert_eq!(
        incomplete_level["completed_by_user"].as_bool(),
        Some(false),
        "Incomplete level should be marked as not completed"
    );
}

#[actix_web::test]
async fn list_levels_with_clan_completion_status() {
    let (app, db, auth, _) = init_test_app().await;
    let (user_id, _) = create_test_user(&db, None).await;
    let (member_id, _) = create_test_user(&db, None).await;
    let (outsider_id, _) = create_test_user(&db, None).await;
    let clan_id = create_test_clan(&db).await;
    create_test_clan_member(&db, clan_id, user_id, 2).await;
    create_test_clan_member(&db, clan_id, member_id, 0).await;
    let other_clan_id = create_test_clan(&db).await;
    create_test_clan_member(&db, other_clan_id, outsider_id, 2).await;
    let token = create_test_token(user_id, &auth.jwt_encoding_key).unwrap();

    let (own_level_id, _) = create_test_level_with_record(&db, user_id).await;
    let (member_level_id, _) = create_test_level_with_record(&db, member_id).await;
    let (outsider_level_id, _) = create_test_level_with_record(&db, outsider_id).await;
    let incomplete_level_id = create_test_level(&db).await;

    let req = test::TestRequest::get()
        .uri("/classic/levels")
        .insert_header(("Authorization", format!("Bearer {token}")))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert_eq!(resp.status(), actix_http::StatusCode::OK);
    let body: serde_json::Value = read_body_json(resp).await;
    let levels = body.as_array().unwrap();
    assert_eq!(levels.len(), 4);

    let own_level = levels
        .iter()
        .find(|level| level["id"] == own_level_id.to_string())
        .unwrap();
    assert_eq!(own_level["completed_by_user"], true);
    assert_eq!(own_level["completed_by_clan"], true);
    let member_level = levels
        .iter()
        .find(|level| level["id"] == member_level_id.to_string())
        .unwrap();
    assert_eq!(member_level["completed_by_user"], false);
    assert_eq!(member_level["completed_by_clan"], true);
    let outsider_level = levels
        .iter()
        .find(|level| level["id"] == outsider_level_id.to_string())
        .unwrap();
    assert_eq!(outsider_level["completed_by_user"], false);
    assert_eq!(outsider_level["completed_by_clan"], false);
    let incomplete_level = levels
        .iter()
        .find(|level| level["id"] == incomplete_level_id.to_string())
        .unwrap();
    assert_eq!(incomplete_level["completed_by_user"], false);
    assert_eq!(incomplete_level["completed_by_clan"], false);

    let req = test::TestRequest::delete()
        .uri(&format!("/clans/{clan_id}/members"))
        .insert_header(("Authorization", format!("Bearer {token}")))
        .set_json(json!([member_id]))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert_eq!(resp.status(), actix_http::StatusCode::OK);

    let req = test::TestRequest::get()
        .uri("/classic/levels")
        .insert_header(("Authorization", format!("Bearer {token}")))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert_eq!(resp.status(), actix_http::StatusCode::OK);
    let body: serde_json::Value = read_body_json(resp).await;
    let member_level = body
        .as_array()
        .unwrap()
        .iter()
        .find(|level| level["id"] == member_level_id.to_string())
        .unwrap();
    assert_eq!(member_level["completed_by_clan"], false);
}

#[actix_web::test]
async fn list_levels_at_timestamp() {
    let (app, db, _, _) = init_test_app().await;

    let first_level = create_test_level(&db).await;
    refresh_test_position_history(&db).await;

    let at = latest_test_position_history_created_at(&db, first_level);

    sleep(Duration::from_millis(50)).await;
    let second_level = create_test_level(&db).await;
    refresh_test_position_history(&db).await;

    let second_at = latest_test_position_history_created_at(&db, second_level);

    let req = test::TestRequest::get()
        .uri(&format!(
            "/classic/levels?at={}",
            at.to_rfc3339_opts(chrono::SecondsFormat::Nanos, true)
        ))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert!(resp.status().is_success(), "status is {}", resp.status());

    let body: serde_json::Value = read_body_json(resp).await;
    let previous_list = body
        .as_array()
        .expect("Time machine response should be an array");

    let first_level = first_level.to_string();
    let second_level = second_level.to_string();
    let returned_ids = previous_list
        .iter()
        .filter_map(|entry| entry["id"].as_str().map(str::to_owned))
        .collect::<Vec<_>>();

    assert!(
        previous_list
            .iter()
            .any(|entry| entry["id"].as_str() == Some(first_level.as_str())),
        "time machine response should contain the first level; first_at={at:?}; second_at={second_at:?}; returned_ids={returned_ids:?}"
    );
    assert!(
        !previous_list
            .iter()
            .any(|entry| entry["id"].as_str() == Some(second_level.as_str())),
        "time machine response should not contain the second level; first_at={at:?}; second_at={second_at:?}; returned_ids={returned_ids:?}"
    );
}

#[actix_web::test]
async fn update_level() {
    let (app, db, auth, _) = init_test_app().await;
    let (user_id, _) = create_test_user(&db, Some(Permission::LevelModify)).await;
    let token =
        create_test_token(user_id, &auth.jwt_encoding_key).expect("Failed to generate token");
    let level_id = create_test_level(&db).await;
    let update_data = json!({
        "name": "Updated Level Name"
    });
    let req = test::TestRequest::patch()
        .uri(&format!("/classic/levels/{level_id}"))
        .insert_header(("Authorization", format!("Bearer {token}")))
        .set_json(&update_data)
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert!(resp.status().is_success(), "status is {}", resp.status());

    let body: serde_json::Value = read_body_json(resp).await;
    assert_eq!(body["name"].to_string(), update_data["name"].to_string());
}

#[actix_web::test]
async fn find_level() {
    let (app, db, _, _) = init_test_app().await;
    let level_id = create_test_level(&db).await;
    let req = test::TestRequest::get()
        .uri(&format!("/classic/levels/{level_id}"))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert!(resp.status().is_success(), "status is {}", resp.status());

    let body: serde_json::Value = read_body_json(resp).await;
    assert_eq!(
        level_id.to_string(),
        body["id"].as_str().unwrap().to_owned(),
        "IDs do not match!"
    );
    for field in ["creators", "updates", "packs", "custom_copies"] {
        assert_eq!(body[field], json!([]), "{field} should be an empty array");
    }
}

#[actix_web::test]
async fn find_level_with_resolved_data() {
    let (app, db, _, _) = init_test_app().await;
    let level_id = create_test_level(&db).await;
    set_test_level_gd_id(&db, level_id, 123_456_789).await;
    let (creator_id, _) = create_test_user(&db, None).await;
    let (second_creator_id, _) = create_test_user(&db, None).await;
    add_test_level_creators(&db, level_id, &[creator_id, second_creator_id]).await;
    let update_id = create_test_update(&db, level_id).await;
    let pack_id = create_test_pack(&db).await;
    add_test_level_to_pack(&db, level_id, pack_id);
    let copy_id = create_test_custom_copy(&db, List::Classic, level_id, creator_id).await;

    let other_level_id = create_test_level(&db).await;
    let (other_creator_id, _) = create_test_user(&db, None).await;
    add_test_level_creators(&db, other_level_id, &[other_creator_id]).await;
    create_test_update(&db, other_level_id).await;
    let other_pack_id = create_test_pack(&db).await;
    add_test_level_to_pack(&db, other_level_id, other_pack_id);
    create_test_custom_copy(&db, List::Classic, other_level_id, other_creator_id).await;

    for identifier in [level_id.to_string(), "2".to_owned(), "123456789".to_owned()] {
        let req = test::TestRequest::get()
            .uri(&format!("/classic/levels/{identifier}"))
            .to_request();
        let resp = test::call_service(&app, req).await;
        assert_eq!(resp.status(), actix_http::StatusCode::OK);
        let body: serde_json::Value = read_body_json(resp).await;
        assert_eq!(body["id"], json!(level_id));
        assert_eq!(body["creators"].as_array().unwrap().len(), 2);
        assert!(
            body["creators"]
                .as_array()
                .unwrap()
                .iter()
                .any(|creator| creator["id"] == json!(creator_id))
        );
        assert!(
            body["creators"]
                .as_array()
                .unwrap()
                .iter()
                .any(|creator| creator["id"] == json!(second_creator_id))
        );
        assert_eq!(body["updates"].as_array().unwrap().len(), 1);
        assert_eq!(body["updates"][0]["id"], json!(update_id));
        assert_eq!(body["packs"].as_array().unwrap().len(), 1);
        assert_eq!(body["packs"][0]["id"], json!(pack_id));
        assert!(body["packs"][0]["tier"].is_object());
        assert_eq!(body["custom_copies"].as_array().unwrap().len(), 1);
        assert_eq!(body["custom_copies"][0]["id"], json!(copy_id));
    }
}

#[actix_web::test]
async fn find_level_by_position() {
    let (app, db, _, _) = init_test_app().await;
    let level_id = create_test_level(&db).await;
    set_test_level_gd_id(&db, level_id, 123_456_789).await;

    let req = test::TestRequest::get()
        .uri("/classic/levels/1")
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert!(resp.status().is_success(), "status is {}", resp.status());

    let body: serde_json::Value = read_body_json(resp).await;
    assert_eq!(
        level_id.to_string(),
        body["id"].as_str().unwrap().to_owned(),
        "Position did not resolve to the expected level"
    );
}

#[actix_web::test]
async fn list_creators() {
    let (app, db, _, _) = init_test_app().await;
    let level_id = create_test_level(&db).await;
    let (creator_id, _) = create_test_user(&db, None).await;

    add_test_level_creators(&db, level_id, &[creator_id]).await;

    let req = test::TestRequest::get()
        .uri(&format!("/classic/levels/{level_id}/creators"))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert!(resp.status().is_success(), "status is {}", resp.status());
    let body: serde_json::Value = read_body_json(resp).await;
    assert_eq!(
        body.as_array().unwrap()[0].as_object().unwrap()["id"]
            .as_str()
            .unwrap()
            .to_owned(),
        creator_id.to_string(),
        "Creators do not match!"
    );
}

#[actix_web::test]
async fn set_creators() {
    let (app, db, auth, _) = init_test_app().await;
    let (user_id, _) = create_test_user(&db, Some(Permission::LevelModify)).await;
    let token =
        create_test_token(user_id, &auth.jwt_encoding_key).expect("Failed to generate token");
    let level_id = create_test_level(&db).await;
    let new_creator_id = user_id;
    let req = test::TestRequest::post()
        .uri(&format!("/classic/levels/{level_id}/creators"))
        .insert_header(("Authorization", format!("Bearer {token}")))
        .set_json(vec![new_creator_id])
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert!(resp.status().is_success(), "status is {}", resp.status());
    let body: serde_json::Value = read_body_json(resp).await;
    assert!(body.is_array(), "Response is not an array");
    assert_eq!(body[0].as_str().unwrap(), new_creator_id.to_string());
}

#[actix_web::test]
async fn add_and_remove_creators() {
    let (app, db, auth, _) = init_test_app().await;
    let (user_id, _) = create_test_user(&db, Some(Permission::LevelModify)).await;
    let token =
        create_test_token(user_id, &auth.jwt_encoding_key).expect("Failed to generate token");
    let level_id = create_test_level(&db).await;
    // Add creator
    let req = test::TestRequest::patch()
        .uri(&format!("/classic/levels/{level_id}/creators"))
        .insert_header(("Authorization", format!("Bearer {token}")))
        .set_json(vec![user_id])
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert!(resp.status().is_success(), "status is {}", resp.status());
    let body: serde_json::Value = read_body_json(resp).await;
    assert!(body.is_array(), "Response is not an array");
    assert!(
        body.as_array()
            .unwrap()
            .iter()
            .any(|u| u.as_str().unwrap() == user_id.to_string())
    );
    // Remove creator
    let req = test::TestRequest::delete()
        .uri(&format!("/classic/levels/{level_id}/creators"))
        .insert_header(("Authorization", format!("Bearer {token}")))
        .set_json(vec![user_id])
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert!(resp.status().is_success(), "status is {}", resp.status());
    let body: serde_json::Value = read_body_json(resp).await;
    assert!(body.is_array(), "Response is not an array");
    assert!(
        !body
            .as_array()
            .unwrap()
            .iter()
            .any(|u| u["id"].as_str().unwrap() == user_id.to_string()),
        "Creator was not removed"
    );
}

#[actix_web::test]
async fn get_level_history() {
    let (app, db, _, _) = init_test_app().await;
    let level_id = create_test_level(&db).await;
    // move this level by placing a new one at #1
    let other_level = create_test_level(&db).await;

    let req = test::TestRequest::get()
        .uri(&format!("/classic/levels/{level_id}/history"))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert!(resp.status().is_success(), "status is {}", resp.status());
    let body: serde_json::Value = read_body_json(resp).await;
    let move_entry = &body.as_array().unwrap()[0];
    let place_entry = &body.as_array().unwrap()[1];
    assert_eq!(move_entry["event"].as_str().unwrap(), "OtherPlaced");
    assert_eq!(
        move_entry["cause"].as_object().unwrap()["id"]
            .as_str()
            .unwrap()
            .to_owned(),
        other_level.to_string()
    );
    assert_eq!(move_entry["position_diff"].as_i64().unwrap(), 1);
    assert_eq!(place_entry["event"].as_str().unwrap(), "Placed");
}

#[actix_web::test]
async fn get_level_pack() {
    let (app, db, _, _) = init_test_app().await;
    let level = create_test_level(&db).await;
    let pack = create_test_pack(&db).await;
    // insert the pack into the level
    add_test_level_to_pack(&db, level, pack);

    let req = test::TestRequest::get()
        .uri(&format!("/classic/levels/{level}/packs"))
        .to_request();

    let res = test::call_service(&app, req).await;
    assert!(res.status().is_success(), "status is {}", res.status());
    let body: serde_json::Value = read_body_json(res).await;
    let arr = body.as_array().unwrap();
    assert_eq!(arr.len(), 1, "This level is in more than 1 pack!");
    assert_eq!(
        arr[0].as_object().unwrap()["id"]
            .as_str()
            .unwrap()
            .to_owned(),
        pack.to_string(),
        "Pack IDs do not match!"
    );
}

#[actix_web::test]
async fn get_level_records() {
    let (app, db, _, _) = init_test_app().await;
    let (submitter, _) = create_test_user(&db, None).await;
    let (level_id, record_id) = create_test_level_with_record(&db, submitter).await;

    let req = test::TestRequest::get()
        .uri(&format!("/classic/levels/{level_id}/records"))
        .to_request();

    let res = test::call_service(&app, req).await;
    assert!(res.status().is_success(), "status is {}", res.status());
    let body: serde_json::Value = read_body_json(res).await;
    let arr = body["data"].as_array().unwrap();
    assert_eq!(arr.len(), 1, "This level has more than 1 record!");
    assert_eq!(
        arr[0].as_object().unwrap()["id"]
            .as_str()
            .unwrap()
            .to_owned(),
        record_id.to_string(),
        "Record IDs do not match!"
    );
}

#[actix_web::test]
async fn create_level_with_out_of_range_position_returns_422() {
    let (app, db, auth, _) = init_test_app().await;
    let (user_id, _) = create_test_user(&db, Some(Permission::LevelModify)).await;
    let token = create_test_token(user_id, &auth.jwt_encoding_key).unwrap();
    let req = test::TestRequest::post()
        .uri("/classic/levels")
        .insert_header(("Authorization", format!("Bearer {token}")))
        .set_json(json!({"name": "Invalid position", "level_id": 123_456, "publisher_id": user_id, "status": "MainList", "two_player": false, "position": json!(0)}))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert_error_response!(
        resp,
        actix_http::StatusCode::UNPROCESSABLE_ENTITY,
        Some("Position 0 outside of range 1 to 1")
    );
}

#[actix_web::test]
async fn update_level_with_out_of_range_position_returns_422() {
    let (app, db, auth, _) = init_test_app().await;
    let (user_id, _) = create_test_user(&db, Some(Permission::LevelModify)).await;
    let token = create_test_token(user_id, &auth.jwt_encoding_key).unwrap();
    let level_id = create_test_level(&db).await;
    let req = test::TestRequest::patch()
        .uri(&format!("/classic/levels/{level_id}"))
        .insert_header(("Authorization", format!("Bearer {token}")))
        .set_json(json!({"position": json!(0)}))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert_error_response!(
        resp,
        actix_http::StatusCode::UNPROCESSABLE_ENTITY,
        Some("Position 0 outside of range 1 to 1")
    );
}
