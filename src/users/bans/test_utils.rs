#[cfg(test)]
use {
    super::UserBan,
    crate::{
        app_data::db::DbAppState,
        schema::{user_bans, users},
        users::AccountStatus,
    },
    chrono::{Duration, Utc},
    diesel::prelude::*,
    std::sync::Arc,
    uuid::Uuid,
};

#[cfg(test)]
pub fn create_test_ban(db: &Arc<DbAppState>, user_id: Uuid, status: AccountStatus) -> Uuid {
    let conn = &mut db.connection().unwrap();
    conn.transaction(|conn| {
        diesel::update(users::table.find(user_id))
            .set(users::account_status.eq(status))
            .execute(conn)?;
        diesel::insert_into(user_bans::table)
            .values((
                user_bans::user_id.eq(user_id),
                user_bans::account_status.eq(status),
                user_bans::reason.eq("Test ban"),
                user_bans::staff_notes.eq("Staff notes"),
            ))
            .returning(user_bans::id)
            .get_result::<Uuid>(conn)
    })
    .expect("Failed to create test ban")
}

#[cfg(test)]
pub fn get_test_ban(db: &Arc<DbAppState>, ban_id: Uuid) -> UserBan {
    user_bans::table
        .find(ban_id)
        .select(UserBan::as_select())
        .first(&mut db.connection().unwrap())
        .expect("Failed to read test ban")
}

#[cfg(test)]
pub fn set_test_ban_to_expire(db: &Arc<DbAppState>, ban_id: Uuid) {
    let now = Utc::now();
    diesel::update(user_bans::table.find(ban_id))
        .set((
            user_bans::created_at.eq(now - Duration::days(2)),
            user_bans::expires_at.eq(Some(now - Duration::days(1))),
        ))
        .execute(&mut db.connection().unwrap())
        .expect("Failed to make test ban overdue");
}
