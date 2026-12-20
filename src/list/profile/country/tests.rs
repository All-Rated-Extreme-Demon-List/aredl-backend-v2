#[cfg(test)]
use {
    crate::users::AccountStatus,
    crate::{
        list::{
            levels::LevelStatus,
            levels::test_utils::{
                add_test_level_creators, create_test_level, create_test_level_with_publisher,
                create_test_level_with_record, set_test_level_status,
            },
            profile::country::test_utils::refresh_test_country_created_levels,
            records::test_utils::{
                create_test_record, set_test_record_achieved_at, set_test_record_verification,
            },
        },
        test_utils::*,
        users::test_utils::{
            create_test_user, set_test_user_account_status, set_test_user_country,
        },
    },
    actix_web::test::{self, read_body_json},
    chrono::{DateTime, Utc},
    uuid::Uuid,
};

#[actix_web::test]
async fn get_country() {
    let (app, db, _, _) = init_test_app().await;
    let us_id = 840;

    let (user, _) = create_test_user(&db, None).await;
    let (_, record_id) = create_test_level_with_record(&db, user).await;

    set_test_user_country(&db, user, Some(us_id)).await;

    let req = test::TestRequest::get()
        .uri(format!("/classic/profile/country/{us_id}").as_str())
        .to_request();

    let resp = test::call_service(&app, req).await;
    assert!(resp.status().is_success(), "status is {}", resp.status());
    let body: serde_json::Value = read_body_json(resp).await;
    assert_eq!(
        body["country"].as_i64().unwrap(),
        i64::from(us_id),
        "Country codes do not match!"
    );

    let has_record = body["records"]
        .as_array()
        .unwrap()
        .iter()
        .any(|record_iter| record_iter["id"].as_str().unwrap() == record_id.to_string());

    assert!(has_record);
}

#[actix_web::test]
async fn get_country_includes_created_levels_and_matching_creators() {
    let (app, db, _, _) = init_test_app().await;
    let country_id = 840;

    let (creator_a, _) = create_test_user(&db, None).await;
    let (creator_b, _) = create_test_user(&db, None).await;
    let (outsider, _) = create_test_user(&db, None).await;

    set_test_user_country(&db, creator_a, Some(country_id)).await;
    set_test_user_country(&db, creator_b, Some(country_id)).await;

    let published_level_id = create_test_level_with_publisher(&db, creator_a).await;
    let created_level_id = create_test_level_with_publisher(&db, outsider).await;
    add_test_level_creators(&db, created_level_id, &[creator_a, creator_b, outsider]).await;
    refresh_test_country_created_levels(&db).await;

    let req = test::TestRequest::get()
        .uri(format!("/classic/profile/country/{country_id}").as_str())
        .to_request();

    let resp = test::call_service(&app, req).await;
    assert!(resp.status().is_success(), "status is {}", resp.status());
    let body: serde_json::Value = read_body_json(resp).await;

    let created = body["created"].as_array().unwrap();
    let published = body["published"].as_array().unwrap();

    let published_fallback = created
        .iter()
        .find(|entry| entry["id"].as_str() == Some(&published_level_id.to_string()))
        .expect("Published level without creators should appear in created");
    let fallback_creators = published_fallback["creators"].as_array().unwrap();
    let creator_a_id = creator_a.to_string();
    assert_eq!(fallback_creators.len(), 1);
    assert_eq!(
        fallback_creators[0]["id"].as_str(),
        Some(creator_a_id.as_str())
    );

    let shared_level = created
        .iter()
        .find(|entry| entry["id"].as_str() == Some(&created_level_id.to_string()))
        .expect("Explicitly created level should appear in created");
    let shared_creator_ids = shared_level["creators"]
        .as_array()
        .unwrap()
        .iter()
        .map(|creator| creator["id"].as_str().unwrap().to_owned())
        .collect::<Vec<_>>();
    let mut expected_creator_ids = vec![creator_a.to_string(), creator_b.to_string()];
    let mut actual_creator_ids = shared_creator_ids;
    expected_creator_ids.sort();
    actual_creator_ids.sort();
    assert_eq!(actual_creator_ids, expected_creator_ids);

    assert!(
        published
            .iter()
            .any(|entry| entry["id"].as_str() == Some(&published_level_id.to_string()))
    );
    assert!(
        !published
            .iter()
            .any(|entry| entry["id"].as_str() == Some(&created_level_id.to_string()))
    );
}

#[actix_web::test]
async fn get_country_includes_completion_counts_and_level_records() {
    let (app, db, _, _) = init_test_app().await;
    let country_id = 840;
    let other_country = 124;

    let (member_a, _) = create_test_user(&db, None).await;
    let (member_b, _) = create_test_user(&db, None).await;
    let (semi_unranked_member, _) = create_test_user(&db, None).await;
    let (unranked_member, _) = create_test_user(&db, None).await;
    let (outsider, _) = create_test_user(&db, None).await;

    set_test_user_country(&db, member_a, Some(country_id)).await;
    set_test_user_country(&db, member_b, Some(country_id)).await;
    set_test_user_country(&db, semi_unranked_member, Some(country_id)).await;
    set_test_user_country(&db, unranked_member, Some(country_id)).await;
    set_test_user_country(&db, outsider, Some(other_country)).await;

    let shared_level = create_test_level(&db).await;
    let member_a_shared = create_test_record(&db, member_a, shared_level).await;
    let member_b_shared = create_test_record(&db, member_b, shared_level).await;
    let semi_unranked_shared = create_test_record(&db, semi_unranked_member, shared_level).await;
    let _unranked_shared = create_test_record(&db, unranked_member, shared_level).await;
    let _outsider_shared = create_test_record(&db, outsider, shared_level).await;

    let legacy_level = create_test_level(&db).await;
    create_test_record(&db, member_b, legacy_level).await;

    let removed_level = create_test_level(&db).await;
    create_test_record(&db, member_a, removed_level).await;

    set_test_record_verification(&db, member_b_shared, true).await;
    set_test_user_account_status(&db, semi_unranked_member, AccountStatus::SemiUnranked).await;
    set_test_user_account_status(&db, unranked_member, AccountStatus::Unranked).await;
    set_test_level_status(&db, legacy_level, LevelStatus::Legacy, Some(3)).await;
    set_test_level_status(&db, removed_level, LevelStatus::Removed, None).await;

    let req = test::TestRequest::get()
        .uri(format!("/classic/profile/country/{country_id}").as_str())
        .to_request();

    let resp = test::call_service(&app, req).await;
    assert!(resp.status().is_success(), "status is {}", resp.status());
    let body: serde_json::Value = read_body_json(resp).await;

    let shared_record = find_profile_record_for_level(&body, shared_level);
    assert_eq!(shared_record["completion_count"].as_i64(), Some(3));
    assert_eq!(
        find_profile_record_for_level(&body, legacy_level)["completion_count"].as_i64(),
        Some(1)
    );
    assert!(
        !body["records"]
            .as_array()
            .unwrap()
            .iter()
            .any(|record| record["level"]["id"].as_str() == Some(&removed_level.to_string()))
    );

    assert!(body.get("members_points").is_none());

    let old_time: DateTime<Utc> = "2020-01-01T00:00:00Z".parse().unwrap();
    let middle_time: DateTime<Utc> = "2020-06-01T00:00:00Z".parse().unwrap();
    let new_time: DateTime<Utc> = "2021-01-01T00:00:00Z".parse().unwrap();
    set_test_record_achieved_at(&db, member_a_shared, old_time).await;
    set_test_record_achieved_at(&db, semi_unranked_shared, middle_time).await;
    set_test_record_achieved_at(&db, member_b_shared, new_time).await;

    let req = test::TestRequest::get()
        .uri(
            format!("/classic/profile/country/{country_id}/levels/{shared_level}/records").as_str(),
        )
        .to_request();

    let resp = test::call_service(&app, req).await;
    assert!(resp.status().is_success(), "status is {}", resp.status());
    let records: serde_json::Value = read_body_json(resp).await;
    let records = records.as_array().unwrap();
    assert_eq!(records.len(), 3);
    assert_eq!(
        records[0]["id"].as_str(),
        Some(member_a_shared.to_string().as_str())
    );
    assert_eq!(
        records[1]["id"].as_str(),
        Some(semi_unranked_shared.to_string().as_str())
    );
    assert_eq!(
        records[2]["id"].as_str(),
        Some(member_b_shared.to_string().as_str())
    );
}

fn find_profile_record_for_level(body: &serde_json::Value, level_id: Uuid) -> &serde_json::Value {
    body["records"]
        .as_array()
        .unwrap()
        .iter()
        .find(|record| record["level"]["id"].as_str() == Some(&level_id.to_string()))
        .expect("profile record not found")
}
