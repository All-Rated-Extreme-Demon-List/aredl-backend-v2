use crate::app_data::{
    auth::{AuthAppState, init_app_state as auth_init_app_state},
    db::DbAppState,
    providers::init_app_state as providers_init_app_state,
};
use crate::error_handler::configure_extractor_errors;
use crate::users::avatar::AvatarRefresher;
use actix_http::{Request, StatusCode};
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

#[cfg(test)]
pub async fn init_test_app() -> (
    impl Service<Request, Response = ServiceResponse<BoxBody>, Error = Error>,
    Arc<DbAppState>,
    Arc<AuthAppState>,
    Sender<WebsocketNotification>,
) {
    drop(dotenvy::dotenv());

    let auth_app_state = auth_init_app_state().expect("Failed to initialize auth test state");

    let (notify_tx, _notify_rx) = broadcast::channel::<WebsocketNotification>(100);

    let db_app_state = init_test_db_state();

    let providers_app_state = providers_init_app_state(db_app_state.clone()).await;
    let avatar_refresher = AvatarRefresher::new(&providers_app_state)
        .ok()
        .map(Arc::new);

    let app = test::init_service(
        App::new()
            .configure(configure_extractor_errors)
            .app_data(Data::new(db_app_state.clone()))
            .app_data(Data::new(auth_app_state.clone()))
            .app_data(Data::new(notify_tx.clone()))
            .app_data(Data::new(providers_app_state.clone()))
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

    (app, db_app_state, auth_app_state, notify_tx)
}

#[cfg(test)]
pub async fn init_test_app_with_providers(
    providers_app_state: Arc<ProvidersAppState>,
) -> (
    impl Service<Request, Response = ServiceResponse<BoxBody>, Error = Error>,
    Arc<DbAppState>,
    Arc<AuthAppState>,
    Sender<WebsocketNotification>,
) {
    drop(dotenvy::dotenv());

    let auth_app_state = auth_init_app_state().expect("Failed to initialize auth test state");

    let (notify_tx, _notify_rx) = broadcast::channel::<WebsocketNotification>(100);

    let db_app_state = init_test_db_state();
    let providers_app_state = match Arc::try_unwrap(providers_app_state) {
        Ok(mut providers_app_state) => {
            providers_app_state.context.db = Some(db_app_state.clone());
            Arc::new(providers_app_state)
        }
        Err(providers_app_state) => providers_app_state,
    };
    let avatar_refresher = AvatarRefresher::new(&providers_app_state)
        .ok()
        .map(Arc::new);

    let app = test::init_service(
        App::new()
            .configure(configure_extractor_errors)
            .app_data(Data::new(db_app_state.clone()))
            .app_data(Data::new(auth_app_state.clone()))
            .app_data(Data::new(notify_tx.clone()))
            .app_data(Data::new(providers_app_state.clone()))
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

    (app, db_app_state, auth_app_state, notify_tx)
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

    if let Some(expected_message) = expected_message {
        if actual_message != expected_message {
            return Err(format!(
                "Unexpected error message.\nexpected: {expected_message:?}\nactual: {actual_message:?}"
            ));
        }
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
