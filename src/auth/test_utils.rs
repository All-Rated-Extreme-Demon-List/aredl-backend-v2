#[cfg(test)]
use {
    crate::app_data::auth::AuthAppState,
    crate::app_data::db::DbAppState,
    crate::auth::oauth::OAuthProvider,
    crate::auth::token::{UserClaims, create_token},
    crate::schema::{
        oauth_connected_accounts, oauth_requests,
        users::dsl::{access_valid_after, id as user_id_col, users},
    },
    chrono::{DateTime, Duration, Utc},
    diesel::prelude::*,
    jsonwebtoken::{DecodingKey, EncodingKey},
    std::sync::Arc,
    uuid::Uuid,
};

pub(crate) fn init_test_auth_state() -> Arc<AuthAppState> {
    const TEST_JWT_SECRET: &[u8] = b"test jwt signing key";

    Arc::new(AuthAppState {
        jwt_encoding_key: EncodingKey::from_secret(TEST_JWT_SECRET)
            .expect("Failed to initialize test JWT encoding key"),
        jwt_decoding_key: DecodingKey::from_secret(TEST_JWT_SECRET)
            .expect("Failed to initialize test JWT decoding key"),
        oauth_callback_allowed_domains: Ok("example.com".to_owned()),
        oauth_callback_allow_localhost: true,
    })
}

pub fn create_test_auth_token(
    user_id: Uuid,
    encoding_key: &EncodingKey,
    is_api_key: bool,
    token_type: &str,
) -> String {
    create_token(
        &UserClaims {
            user_id,
            is_api_key,
        },
        encoding_key,
        Duration::days(1),
        token_type,
    )
    .expect("Failed to create test auth token")
    .0
}

pub fn access_valid_after_for_user(db: &Arc<DbAppState>, user_id: Uuid) -> DateTime<Utc> {
    users
        .filter(user_id_col.eq(user_id))
        .select(access_valid_after)
        .first(&mut db.connection().unwrap())
        .unwrap()
}

pub fn patreon_connections_for_user(db: &Arc<DbAppState>, user_id: Uuid) -> Vec<String> {
    oauth_connected_accounts::table
        .filter(oauth_connected_accounts::provider.eq(OAuthProvider::Patreon))
        .filter(oauth_connected_accounts::user_id.eq(user_id))
        .select(oauth_connected_accounts::provider_user_id)
        .load::<String>(&mut db.connection().unwrap())
        .unwrap()
}

pub fn seed_connected_account(
    db: &Arc<DbAppState>,
    user_id: Uuid,
    provider: OAuthProvider,
    provider_user_id: &str,
    provider_user_name: Option<&str>,
) {
    diesel::insert_into(oauth_connected_accounts::table)
        .values((
            oauth_connected_accounts::user_id.eq(user_id),
            oauth_connected_accounts::provider.eq(provider),
            oauth_connected_accounts::provider_user_id.eq(provider_user_id),
            oauth_connected_accounts::provider_user_name.eq(provider_user_name.map(str::to_owned)),
        ))
        .execute(&mut db.connection().unwrap())
        .unwrap();
}

pub fn seed_oauth_request(
    db: &Arc<DbAppState>,
    provider: OAuthProvider,
    state: &str,
    pkce_verifier: Option<&str>,
    callback: Option<&str>,
    user_id: Option<Uuid>,
) {
    diesel::insert_into(oauth_requests::table)
        .values((
            oauth_requests::csrf_state.eq(state),
            oauth_requests::pkce_verifier.eq(pkce_verifier),
            oauth_requests::callback.eq(callback),
            oauth_requests::provider.eq(provider),
            oauth_requests::user_id.eq(user_id),
        ))
        .execute(&mut db.connection().unwrap())
        .unwrap();
}
