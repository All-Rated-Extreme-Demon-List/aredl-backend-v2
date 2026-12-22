#[macro_use]
extern crate diesel;
#[macro_use]
extern crate diesel_migrations;

mod app_data;
pub use app_data::providers;
mod error_handler;
mod schema;

#[cfg(test)]
mod tests;

#[cfg(test)]
mod test_utils;

mod audit;
mod auth;
mod cache_control;
mod clans;
mod docs;
mod health;
mod list;
mod notifications;
mod page_helper;
mod roles;
mod scheduled;
mod shifts;
mod users;
mod utils;

use crate::app_data::{auth as auth_data, db};
use crate::cache_control::CacheController;
use crate::docs::ApiDoc;
use crate::error_handler::{ConfigError, StartupError, configure_extractor_errors};
use crate::list::submissions::records_providers;
use crate::scheduled::{
    data_cleaner::start_data_cleaner, refresh_discord_avatars::start_discord_avatars_refresher,
    refresh_level_data::start_level_data_refresher, refresh_matviews::start_matviews_refresher,
    shifts_creator::start_recurrent_shift_creator, sync_patreon_plus::start_patreon_plus_sync,
};
use actix_cors::Cors;
use actix_http::StatusCode;
use actix_web::Error;
use actix_web::body::MessageBody;
use actix_web::dev::{ServiceRequest, ServiceResponse};
use actix_web::middleware::NormalizePath;
use actix_web::{App, HttpServer, web};
use actix_web_prom::PrometheusMetricsBuilder;

use dotenvy::dotenv;
use listenfd::ListenFd;
use notifications::WebsocketNotification;
use std::env;
use std::fs;
use std::sync::Arc;
use tokio::sync::broadcast;
use tracing::Span;
use tracing_actix_web::{DefaultRootSpanBuilder, RootSpanBuilder, TracingLogger, root_span};
use tracing_subscriber::EnvFilter;
use tracing_subscriber::fmt::format::FmtSpan;
use users::avatar::AvatarRefresher;
use utoipa::OpenApi as _;
use utoipa_rapidoc::RapiDoc;

#[actix_rt::main]
async fn main() -> Result<(), StartupError> {
    drop(dotenv());

    if cfg!(debug_assertions) {
        tracing_subscriber::fmt()
            .with_env_filter(EnvFilter::new(
                std::env::var("RUST_LOG").unwrap_or_else(|_| "info,tower_http=error".into()),
            ))
            .with_span_events(FmtSpan::NEW | FmtSpan::CLOSE)
            .pretty()
            .init();
    } else {
        tracing_subscriber::fmt()
            .with_env_filter(EnvFilter::new(
                std::env::var("RUST_LOG").unwrap_or_else(|_| "info,tower_http=error".into()),
            ))
            .with_span_events(FmtSpan::NEW | FmtSpan::CLOSE)
            .json()
            .flatten_event(true)
            .with_current_span(true)
            .with_span_list(false)
            .init();
    }

    tracing::info!("Initializing...");

    let (notify_tx, _notify_rx) = broadcast::channel::<WebsocketNotification>(100);

    let prometheus = PrometheusMetricsBuilder::new("api")
        .endpoint("/metrics")
        .exclude_status(StatusCode::NOT_FOUND)
        .mask_unmatched_patterns("/unmatched")
        .build()
        .map_err(|error| StartupError::Init(format!("Failed to start Prometheus: {error}")))?;

    let db_app_state = db::init_app_state()?;

    let auth_app_state = auth_data::init_app_state()?;

    let providers_app_state = providers::init_app_state(db_app_state.clone()).await;
    let records_providers_app_state = records_providers::init_app_state();

    let avatar_refresher = Arc::new(AvatarRefresher::new(&providers_app_state)?);

    db_app_state.run_pending_migrations()?;

    start_matviews_refresher(db_app_state.clone()).await?;

    start_data_cleaner(db_app_state.clone(), notify_tx.clone()).await?;

    start_level_data_refresher(db_app_state.clone(), providers_app_state.clone()).await?;

    start_recurrent_shift_creator(db_app_state.clone(), notify_tx.clone()).await?;

    start_discord_avatars_refresher(db_app_state.clone(), avatar_refresher.clone()).await?;

    start_patreon_plus_sync(db_app_state.clone(), providers_app_state.clone()).await?;

    let mut listenfd = ListenFd::from_env();
    let mut server = HttpServer::new(move || {
        let cors = Cors::permissive();

        let docs_html = "\
            <!doctype html><html><head><meta charset=\"utf-8\"><script type=\"module\" src=\"https://unpkg.com/rapidoc/dist/rapidoc-min.js\"></script></head><body><rapi-doc \
                spec-url = \"openapi.json\" \
                show-method-in-nav-bar = as-colored-block \
                render-style = focused \
                allow-spec-url-load = false \
                allow-spec-file-load = false \
                allow-spec-file-download = false \
                allow-server-selection = false \
                show-components = true \
                schema-description-expanded = true \
                persist-auth = true \
                default-schema-tab = schema \
                schema-expand-level = 1 \
                font-size = largest \
                bg-color = #1c1c1c \
                header-color = #ff6f00 \
                text-color =  #ffffff \
                primary-color = #ff6f00 \
                nav-bg-color = #424242 \
                nav-accent-color = #ff6f00 \
             >\
                <header style=\"color:white; font-weight: lighter; font-size: 1.5rem;\" slot=\"header\">All Rated Extreme Demons List | API v2 Documentation</header>\
                <img style=\"padding: 0.5rem; height: 3rem;\" slot=\"logo\"  src=\"https://aredl.net/assets/logo.webp\"/>
            </rapi-doc></body></html>";

        App::new()
            .wrap(prometheus.clone())
            .service(
                web::scope("/api")
                    .configure(configure_extractor_errors)
                    .app_data(web::Data::new(auth_app_state.clone()))
                    .app_data(web::Data::new(db_app_state.clone()))
                    .app_data(web::Data::new(providers_app_state.clone()))
                    .app_data(web::Data::new(records_providers_app_state.clone()))
                    .app_data(web::Data::new(avatar_refresher.clone()))
                    .app_data(web::Data::new(notify_tx.clone()))
                    .wrap(CacheController::default_no_store())
                    .wrap(NormalizePath::trim())
                    .wrap(TracingLogger::<AppRootSpanBuilder>::new())
                    .wrap(cors)
                    .configure(auth::init_routes)
                    .configure(users::init_routes)
                    .configure(roles::init_routes)
                    .configure(clans::init_routes)
                    .configure(notifications::init_routes)
                    .configure(health::init_routes)
                    .configure(shifts::init_routes)
                    .configure(utils::init_routes)
                    .configure(audit::init_routes)
                    .configure(scheduled::init_routes)
                    .configure(list::init_routes),
            )
            .service(
                RapiDoc::with_openapi("/openapi.json", ApiDoc::openapi())
                    .path("/docs")
                    .custom_html(docs_html),
            )
    });

    server = if let Some(listener) = listenfd.take_tcp_listener(0)? {
        server.listen(listener)?
    } else {
        let host = get_secret("HOST")?;
        let port = get_secret("PORT")?;
        server.bind(format!("{host}:{port}"))?
    };

    server.run().await?;

    Ok(())
}

pub struct AppRootSpanBuilder;

impl RootSpanBuilder for AppRootSpanBuilder {
    fn on_request_start(request: &ServiceRequest) -> Span {
        let query = request.query_string();

        {
            root_span!(request, user_id = tracing::field::Empty, query = %query, body = tracing::field::Empty)
        }
    }

    fn on_request_end<B: MessageBody>(span: Span, outcome: &Result<ServiceResponse<B>, Error>) {
        DefaultRootSpanBuilder::on_request_end(span, outcome);
    }
}

pub fn get_secret(var_name: &str) -> Result<String, ConfigError> {
    let value = env::var(var_name).map_err(|_err| ConfigError::MissingSecret {
        name: var_name.to_owned(),
    })?;

    if value.starts_with("/run/secrets/") {
        Ok(fs::read_to_string(value.trim())
            .map_err(|source| ConfigError::SecretFileRead {
                name: var_name.to_owned(),
                path: value.trim().to_owned(),
                source,
            })?
            .trim()
            .to_owned())
    } else {
        Ok(value)
    }
}

pub fn get_optional_secret(var_name: &str) -> Option<String> {
    let Ok(value) = env::var(var_name) else {
        tracing::warn!("Optional .env {} not set", var_name);
        return None;
    };
    if value.starts_with("/run/secrets/") {
        match fs::read_to_string(value.trim()) {
            Ok(v) => Some(v.trim().to_owned()),
            Err(e) => {
                tracing::warn!("Failed to read secret file for {}: {}", var_name, e);
                None
            }
        }
    } else {
        Some(value)
    }
}

pub fn create_client() -> Result<reqwest::Client, reqwest::Error> {
    let client = reqwest::Client::builder()
        .user_agent("AredlBackend/2.2 (+https://api.aredl.net)")
        .build()?;

    Ok(client)
}
