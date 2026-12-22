use crate::app_data::{
    auth::AuthAppState, db::DbAppState, providers::init_app_state as providers_init_app_state,
};
use crate::auth::oauth::OAuthProvider;
use crate::auth::test_utils::init_test_auth_state;
use crate::error_handler::configure_extractor_errors;
use crate::list::submissions::records_providers::{self, RecordsProviders};
use crate::providers::test_utils::test_oauth_providers;
use crate::users::avatar::AvatarRefresher;
use actix_http::{Request, StatusCode};
use actix_service::boxed::{BoxService, service as box_service};
#[cfg(test)]
use {crate::providers::ProvidersAppState, tokio::sync::broadcast::Sender};

use actix_web::{App, test, web::Data};
use actix_web::{
    Error,
    body::BoxBody,
    dev::{Service, ServiceRequest, ServiceResponse, Transform},
};

use actix_web::middleware::NormalizePath;
use futures_util::future::{LocalBoxFuture, Ready, ready};
use serde_json::{Value, from_slice};
use std::sync::Arc;
use tokio::sync::broadcast;
use tracing_actix_web::TracingLogger;

use crate::{
    AppRootSpanBuilder, app_data::db::init_test_db_state, notifications::WebsocketNotification,
};

pub(crate) fn read_dotenv_value(var_name: &str) -> Option<String> {
    dotenvy::dotenv_iter()
        .ok()?
        .map_while(Result::ok)
        .find_map(|(name, value)| (name == var_name).then_some(value))
}

pub struct BoxResponse;
impl<S, B> Transform<S, ServiceRequest> for BoxResponse
where
    S: Service<ServiceRequest, Response = ServiceResponse<B>, Error = Error> + 'static,
    B: actix_web::body::MessageBody + 'static,
{
    type Response = ServiceResponse<BoxBody>;
    type Error = Error;
    type Transform = BoxResponseMiddleware<S>;
    type InitError = ();
    type Future = Ready<Result<Self::Transform, Self::InitError>>;

    fn new_transform(&self, service: S) -> Self::Future {
        ready(Ok(BoxResponseMiddleware { service }))
    }
}

pub struct BoxResponseMiddleware<S> {
    service: S,
}

impl<S, B> Service<ServiceRequest> for BoxResponseMiddleware<S>
where
    S: Service<ServiceRequest, Response = ServiceResponse<B>, Error = Error> + 'static,
    B: actix_web::body::MessageBody + 'static,
{
    type Response = ServiceResponse<BoxBody>;
    type Error = Error;
    type Future = LocalBoxFuture<'static, Result<Self::Response, Self::Error>>;

    fn poll_ready(
        &self,
        cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<Result<(), Self::Error>> {
        self.service.poll_ready(cx)
    }

    fn call(&self, req: ServiceRequest) -> Self::Future {
        let fut = self.service.call(req);
        Box::pin(async move {
            let res = fut.await?;
            Ok(res.map_into_boxed_body())
        })
    }
}

pub(crate) type TestApp = (
    BoxService<Request, ServiceResponse<BoxBody>, Error>,
    Arc<DbAppState>,
    Arc<AuthAppState>,
    Sender<WebsocketNotification>,
);

#[derive(Default)]
pub(crate) struct TestAppOptions {
    pub providers: Option<Arc<ProvidersAppState>>,
    pub avatar_bot_token: Option<&'static str>,
    pub records_providers: Option<Arc<RecordsProviders>>,
}

impl TestAppOptions {
    pub fn with_oauth(provider: OAuthProvider, server_base: &str) -> Self {
        Self {
            providers: Some(Arc::new(test_oauth_providers(provider, server_base))),
            ..Self::default()
        }
    }
}

pub async fn init_test_app() -> TestApp {
    init_test_app_with(TestAppOptions::default()).await
}

pub async fn init_test_app_with_providers(providers: Arc<ProvidersAppState>) -> TestApp {
    init_test_app_with(TestAppOptions {
        providers: Some(providers),
        ..TestAppOptions::default()
    })
    .await
}

pub(crate) async fn init_test_app_with_oauth(
    provider: OAuthProvider,
    server_base: &str,
) -> TestApp {
    init_test_app_with(TestAppOptions::with_oauth(provider, server_base)).await
}

pub(crate) async fn init_test_app_with(options: TestAppOptions) -> TestApp {
    let auth_app_state = init_test_auth_state();
    let (notify_tx, _notify_rx) = broadcast::channel::<WebsocketNotification>(100);
    let db_app_state = init_test_db_state();

    let providers_app_state = match options.providers {
        Some(mut providers) => {
            if let Some(state) = Arc::get_mut(&mut providers) {
                state.context.db = Some(db_app_state.clone());
            }
            providers
        }
        None => providers_init_app_state(db_app_state.clone()).await,
    };
    let avatar_refresher = match options.avatar_bot_token {
        Some(token) => Some(Arc::new(
            AvatarRefresher::from_bot_token(&providers_app_state, token)
                .expect("Failed to initialize the test avatar refresher"),
        )),
        None => AvatarRefresher::new(&providers_app_state)
            .ok()
            .map(Arc::new),
    };
    let records_providers_app_state = options
        .records_providers
        .unwrap_or_else(records_providers::init_app_state);

    let app = test::init_service(
        App::new()
            .configure(configure_extractor_errors)
            .app_data(Data::new(db_app_state.clone()))
            .app_data(Data::new(auth_app_state.clone()))
            .app_data(Data::new(notify_tx.clone()))
            .app_data(Data::new(providers_app_state))
            .app_data(Data::new(records_providers_app_state))
            .configure(move |config| {
                if let Some(avatar_refresher) = avatar_refresher {
                    config.app_data(Data::new(avatar_refresher));
                }
            })
            .wrap(NormalizePath::trim())
            .wrap(TracingLogger::<AppRootSpanBuilder>::new())
            .wrap(BoxResponse)
            .configure(crate::users::init_routes)
            .configure(crate::auth::init_routes)
            .configure(crate::roles::init_routes)
            .configure(crate::clans::init_routes)
            .configure(crate::notifications::init_routes)
            .configure(crate::shifts::init_routes)
            .configure(crate::health::init_routes)
            .configure(crate::scheduled::init_routes)
            .configure(crate::list::init_routes),
    )
    .await;

    (box_service(app), db_app_state, auth_app_state, notify_tx)
}

pub async fn check_error_response(
    resp: ServiceResponse<BoxBody>,
    expected_status: StatusCode,
    expected_message: Option<&str>,
) -> Result<(), String> {
    let actual_status = resp.status().as_u16();
    let body_bytes = test::read_body(resp).await;
    let body_text = String::from_utf8_lossy(&body_bytes).to_string();

    let json_value = from_slice::<Value>(&body_bytes).ok();
    let message_from_json = json_value
        .as_ref()
        .and_then(|v| v.get("message"))
        .and_then(|v| v.as_str());

    let actual_message = message_from_json.unwrap_or(body_text.as_str());

    if actual_status != expected_status.as_u16() {
        return Err(format!(
            "Unexpected status.\nexpected: {}\nactual: {}\nmessage: {}",
            expected_status.as_u16(),
            actual_status,
            actual_message
        ));
    }

    if let Some(expected_message) = expected_message
        && actual_message != expected_message
    {
        return Err(format!(
            "Unexpected error message.\nexpected: {expected_message:?}\nactual: {actual_message:?}"
        ));
    }
    Ok(())
}

#[macro_export]
macro_rules! assert_error_response {
    ($resp:expr_2021, $expected_status:expr_2021, $expected_message:expr_2021 $(,)?) => {{
        match $crate::test_utils::check_error_response($resp, $expected_status, $expected_message)
            .await
        {
            Ok(()) => {}
            Err(message) => panic!("{message}"),
        }
    }};
}

pub use crate::assert_error_response;
