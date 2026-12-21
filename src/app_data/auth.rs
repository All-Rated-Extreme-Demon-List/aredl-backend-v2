use jsonwebtoken::{DecodingKey, EncodingKey};
use std::sync::Arc;

use crate::error_handler::{ConfigError, StartupError};
use crate::{get_optional_secret, get_secret};

pub struct AuthAppState {
    pub jwt_encoding_key: EncodingKey,
    pub jwt_decoding_key: DecodingKey,
    pub oauth_callback_allowed_domains: Result<String, ConfigError>,
    pub oauth_callback_allow_localhost: bool,
}

pub fn init_app_state() -> Result<Arc<AuthAppState>, StartupError> {
    let jwt_secret = get_secret("JWT_SECRET")?;

    Ok(Arc::new(AuthAppState {
        jwt_encoding_key: EncodingKey::from_base64_secret(jwt_secret.as_ref()).map_err(
            |error| StartupError::Init(format!("Failed to start JWT encoding key: {error}")),
        )?,
        jwt_decoding_key: DecodingKey::from_base64_secret(jwt_secret.as_ref()).map_err(
            |error| StartupError::Init(format!("Failed to start JWT decoding key: {error}")),
        )?,
        oauth_callback_allowed_domains: get_secret("AUTH_CALLBACK_ALLOWED_DOMAINS"),
        oauth_callback_allow_localhost: get_optional_secret("AUTH_CALLBACK_ALLOW_LOCALHOST")
            .is_none_or(|value| value != "0" && !value.eq_ignore_ascii_case("false")),
    }))
}
