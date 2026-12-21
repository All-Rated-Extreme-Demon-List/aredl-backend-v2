#[cfg(test)]
use {
    crate::providers::context::backend_oauth::{
        BackendGrantType, BackendTokenState, OAuthProviderContext, oauth_token_aad,
    },
    crate::{
        app_data::{db::DbAppState, providers::context::decrypt_db_token_value},
        auth::oauth::{OAuthClientConfig, OAuthProvider},
        providers::{ProvidersAppState, context::ProviderContext},
        schema::oauth_tokens,
    },
    chrono::{DateTime, Utc},
    diesel::prelude::*,
    httpmock::{Mock, prelude::*},
    std::sync::Arc,
};

#[cfg(test)]
pub(crate) fn test_oauth_providers(
    provider: OAuthProvider,
    server_base: &str,
) -> ProvidersAppState {
    let mut context = ProviderContext::default();
    let oauth = Some(Arc::new(test_oauth_context(provider, server_base)));
    match provider {
        OAuthProvider::Discord => context.discord_auth = oauth,
        OAuthProvider::Patreon => context.patreon_auth = oauth,
        OAuthProvider::Google => context.google_auth = oauth,
        OAuthProvider::Twitch => context.twitch_auth = oauth,
    }

    ProvidersAppState::from_context(context)
}

#[cfg(test)]
pub(crate) fn test_oauth_context(
    provider: OAuthProvider,
    server_base: &str,
) -> OAuthProviderContext {
    let (service, token_path, grant, scopes): (_, _, _, &[_]) = match provider {
        OAuthProvider::Discord => ("discord", "/api/oauth2/token", None, &["identify"]),
        OAuthProvider::Google => (
            "google",
            "/token",
            Some(BackendGrantType::RefreshToken),
            &[],
        ),
        OAuthProvider::Patreon => (
            "patreon",
            "/api/oauth2/token",
            Some(BackendGrantType::RefreshToken),
            &["identity", "identity.memberships"],
        ),
        OAuthProvider::Twitch => (
            "twitch",
            "/oauth2/token",
            Some(BackendGrantType::ClientCredentials),
            &[],
        ),
    };
    let client_prefix = if provider == OAuthProvider::Google {
        "test".to_owned()
    } else {
        format!("test_{service}")
    };
    let config = OAuthClientConfig {
        client_id: format!("{client_prefix}_client_id"),
        client_secret: format!("{client_prefix}_client_secret"),
        authorize_uri: Some(format!("{server_base}/oauth2/authorize")),
        token_uri: format!("{server_base}{token_path}"),
        api_base_uri: None,
        redirect_uri: Some(format!("https://example.com/{service}/callback")),
        return_path: None,
        scopes: scopes.iter().map(|scope| (*scope).to_owned()).collect(),
        use_pkce: Some(provider == OAuthProvider::Discord),
        auth_type: None,
    };
    let context = match provider {
        OAuthProvider::Google | OAuthProvider::Twitch => OAuthProviderContext::new_backend_only(
            provider,
            config,
            server_base.to_owned(),
            BackendTokenState::new(grant.expect("expected a backend OAuth grant")),
        ),
        OAuthProvider::Discord | OAuthProvider::Patreon => OAuthProviderContext::new(
            provider,
            config,
            server_base.to_owned(),
            grant.map(BackendTokenState::new),
        ),
    };
    context.expect("Failed to initialize mock OAuth context")
}

#[cfg(test)]
pub async fn mock_google_token_endpoint<'a>(
    server: &'a MockServer,
    expires_in: u64,
    access_token: &str,
) -> Mock<'a> {
    let access_token = access_token.to_owned();

    server
        .mock_async(move |when, then| {
            when.method(POST)
                .path("/token")
                .body_includes("grant_type=refresh_token")
                .body_includes("client_id=test_client_id")
                .body_includes("client_secret=test_client_secret");

            then.status(200)
                .header("content-type", "application/json")
                .body(format!(
                    r#"{{"access_token":"{access_token}","expires_in":{expires_in}}}"#
                ));
        })
        .await
}

#[cfg(test)]
pub async fn mock_google_token_refresh_endpoint<'a>(
    server: &'a MockServer,
    expires_in: u64,
    access_token: &str,
    request_refresh_token: &str,
    response_refresh_token: Option<&str>,
) -> Mock<'a> {
    let access_token = access_token.to_owned();
    let request_refresh_token = request_refresh_token.to_owned();
    let response_refresh_token = response_refresh_token.map(str::to_owned);

    server
        .mock_async(move |when, then| {
            when.method(POST)
                .path("/token")
                .body_includes("grant_type=refresh_token")
                .body_includes(format!("refresh_token={request_refresh_token}"))
                .body_includes("client_id=test_client_id")
                .body_includes("client_secret=test_client_secret");

            let refresh_field = response_refresh_token
                .as_ref()
                .map(|refresh_token| format!(r#","refresh_token":"{refresh_token}""#))
                .unwrap_or_default();

            then.status(200)
                .header("content-type", "application/json")
                .body(format!(
                    r#"{{"access_token":"{access_token}","expires_in":{expires_in}{refresh_field}}}"#
                ));
        })
        .await
}

#[cfg(test)]
pub async fn mock_patreon_token_endpoint<'a>(
    server: &'a MockServer,
    expires_in: u64,
    access_token: &str,
    request_refresh_token: &str,
    response_refresh_token: &str,
) -> Mock<'a> {
    let access_token = access_token.to_owned();
    let request_refresh_token = request_refresh_token.to_owned();
    let response_refresh_token = response_refresh_token.to_owned();

    server
        .mock_async(move |when, then| {
            when.method(POST)
                .path("/api/oauth2/token")
                .body_includes("grant_type=refresh_token")
                .body_includes(format!("refresh_token={request_refresh_token}"))
                .body_includes("client_id=test_patreon_client_id")
                .body_includes("client_secret=test_patreon_client_secret");

            then.status(200)
                .header("content-type", "application/json")
                .body(format!(
                    r#"{{ "access_token": "{access_token}", "refresh_token": "{response_refresh_token}", "expires_in": {expires_in} }}"#
                ));
        })
        .await
}

#[cfg(test)]
pub fn seed_oauth_token(db: &DbAppState, provider: OAuthProvider, refresh_token: Option<&str>) {
    diesel::insert_into(oauth_tokens::table)
        .values((
            oauth_tokens::provider.eq(provider),
            oauth_tokens::access_token.eq::<Option<String>>(None),
            oauth_tokens::refresh_token.eq(refresh_token.map(str::to_owned)),
            oauth_tokens::expires_at.eq::<Option<DateTime<Utc>>>(None),
        ))
        .on_conflict(oauth_tokens::provider)
        .do_update()
        .set((
            oauth_tokens::access_token.eq::<Option<String>>(None),
            oauth_tokens::refresh_token.eq(refresh_token.map(str::to_owned)),
            oauth_tokens::expires_at.eq::<Option<DateTime<Utc>>>(None),
        ))
        .execute(&mut db.connection().unwrap())
        .unwrap();
}

#[cfg(test)]
pub fn stored_oauth_refresh_token(db: &DbAppState, provider: OAuthProvider) -> String {
    let refresh_token = raw_stored_oauth_refresh_token(db, provider);

    decrypt_db_token_value(&refresh_token, &oauth_token_aad(provider, "refresh_token")).unwrap()
}

#[cfg(test)]
pub fn raw_stored_oauth_refresh_token(db: &DbAppState, provider: OAuthProvider) -> String {
    oauth_tokens::table
        .filter(oauth_tokens::provider.eq(provider))
        .select(oauth_tokens::refresh_token)
        .first::<Option<String>>(&mut db.connection().unwrap())
        .unwrap()
        .expect("expected refresh token")
}

#[cfg(test)]
pub async fn mock_twitch_token_endpoint<'a>(
    server: &'a MockServer,
    expires_in: u64,
    access_token: &str,
) -> Mock<'a> {
    let access_token = access_token.to_owned();

    server
        .mock_async(move |when, then| {
            when.method(POST)
                .path("/oauth2/token")
                .body_includes("grant_type=client_credentials")
                .body_includes("client_id=test_twitch_client_id")
                .body_includes("client_secret=test_twitch_client_secret");

            then.status(200)
                .header("content-type", "application/json")
                .body(format!(
                    r#"{{"access_token":"{access_token}","expires_in":{expires_in},"token_type":"bearer"}}"#
                ));
        })
        .await
}

#[cfg(test)]
pub async fn mock_youtube_videos_endpoint<'a>(
    server: &'a MockServer,
    video_id: &str,
    published_at: &str,
) -> Mock<'a> {
    let video_id = video_id.to_owned();
    let published_at = published_at.to_owned();

    server
        .mock_async(move |when, then| {
            when.method(GET)
                .path("/youtube/v3/videos")
                .query_param("part", "snippet")
                .query_param("id", &video_id)
                .header_exists("Authorization");

            then.status(200)
                .header("content-type", "application/json")
                .body(format!(
                    r#"{{"items":[{{"snippet":{{"publishedAt":"{published_at}"}}}}]}}"#
                ));
        })
        .await
}

#[cfg(test)]
pub async fn mock_medal_content_endpoint<'a>(
    server: &'a MockServer,
    clip_id: &str,
    created_ms: i64,
) -> Mock<'a> {
    let clip_id = clip_id.to_owned();

    server
        .mock_async(move |when, then| {
            when.method(GET).path(format!("/content/{clip_id}"));

            then.status(200)
                .header("content-type", "application/json")
                .body(format!(r#"{{"created":{created_ms}}}"#));
        })
        .await
}

#[cfg(test)]
pub async fn mock_twitch_videos_endpoint<'a>(
    server: &'a MockServer,
    video_id: &str,
    published_at: &str,
) -> Mock<'a> {
    let video_id = video_id.to_owned();
    let published_at = published_at.to_owned();

    server
        .mock_async(move |when, then| {
            when.method(GET)
                .path("/videos")
                .query_param("id", &video_id)
                .header("Client-Id", "test_twitch_client_id")
                .header_exists("Authorization");

            then.status(200)
                .header("content-type", "application/json")
                .body(format!(
                    r#"{{"data":[{{"id":"{video_id}","published_at":"{published_at}"}}]}}"#
                ));
        })
        .await
}
