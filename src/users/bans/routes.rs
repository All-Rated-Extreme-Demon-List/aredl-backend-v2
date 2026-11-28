use crate::{
    app_data::db::DbAppState,
    auth::{Authenticated, Permission, UserAuth},
    error_handler::{ApiError, ErrorResponse},
    page_helper::{PageQuery, Paginated},
    users::{
        bans::{UserBan, UserBanCreate, UserBanPage, UserBanResolved, UserBanUpdate},
        User,
    },
};
use actix_web::{get, patch, post, web, HttpResponse};
use std::sync::Arc;
use tracing_actix_web::RootSpan;
use utoipa::OpenApi;
use uuid::Uuid;

#[utoipa::path(
    get,
    summary = "[Staff]Get user bans",
    description = "List all bans/redactions that a user has received",
    tag = "Users - Bans",
    params(("id" = String, Path, description = "Internal UUID, username, or Discord ID"), PageQuery<20>),
    responses((status = 200, body = Paginated<UserBanPage>), (status = 401, body = ErrorResponse), (status = 403, body = ErrorResponse), (status = 404, body = ErrorResponse)),
    security(("bearer_token" = ["UserBan"])),
)]
#[get("", wrap = "UserAuth::require(Permission::UserBan)")]
async fn list(
    db: web::Data<Arc<DbAppState>>,
    id: web::Path<String>,
    page: web::Query<PageQuery<20>>,
    authenticated: Authenticated,
) -> Result<HttpResponse, ApiError> {
    let result = db
        .run(move |conn| {
            let user = User::find_with_merge_fallback(conn, id.as_str())?;
            UserBan::find_all_user(conn, user.id, page.into_inner(), &authenticated)
        })
        .await?;
    Ok(HttpResponse::Ok().json(result))
}

#[utoipa::path(
    post,
    summary = "[Staff]Ban user",
    description = "Bans/Redacts a user. Your privilege level needs to be strictly higher than the one of the user you are trying to edit.    \n\
        \n\
        | Value | Account status |    \n\
        |---|---|    \n\
        | 0 | Normal (No restriction)|    \n\
        | 1 | Semi-unranked (Does not appear on user leaderboards, but still contributes records to country and clan leaderboards)|    \n\
        | 2 | Unranked (Does not want to appear on leaderboards, but is still able to submit records)|    \n\
        | 3 | List banned (Has been banned from the list. Does not appear on leaderboards, and isn't able to submit records)|    \n\
        | 4 | Redacted (Hidden users that have been removed from the site for various reasons, but whose account are kept for internal purposes)|    \n\
        | 5 | Deleted (Accounts that have been removed from the site. Cannot be manually set through this endpoint.)|    \n\
        \n\
        (Note that you can only use ListBanned and Redacted statuses here, Unranked ones are controlled by the user.",
    tag = "Users - Bans",
    params(("id" = String, Path, description = "The internal UUID, username or discord ID of the user")),
    request_body = UserBanCreate,
    responses(
        (status = 201, body = UserBan),
        (status = 400, description = "Bans must use account status 3 or 4. The ban expiry must be in the future.", body = ErrorResponse),
        (status = 403, description = "Insufficient privilege to affect this user, missing UserRedact permission, or the user has been deleted", body = ErrorResponse, examples(
            ("user_privilege" = (value = json!({"message": "You do not have sufficient privilege to affect this user."}))),
            ("redact_permission" = (value = json!({"message": "You do not have the required permission (UserRedact) to perform this action"})))
        )),
        (status = 404, description = "User not found", body = ErrorResponse)
    ),
    security(("bearer_token" = ["UserBan"])),
)]
#[post("", wrap = "UserAuth::require(Permission::UserBan)")]
async fn create(
    db: web::Data<Arc<DbAppState>>,
    id: web::Path<String>,
    body: web::Json<UserBanCreate>,
    authenticated: Authenticated,
    root_span: RootSpan,
) -> Result<HttpResponse, ApiError> {
    root_span.record("body", tracing::field::debug(&body));
    let result = db
        .transaction(move |conn| {
            let user = User::find(conn, id.as_str())?;
            UserBan::create(conn, user.id, body.into_inner(), &authenticated)
        })
        .await?;
    Ok(HttpResponse::Created().json(result))
}

#[utoipa::path(
    patch,
    summary = "[Staff]Edit a user ban",
    description = "Edits the reason/notes for a ban. Your privilege level needs to be strictly higher than the one of the user you are trying to edit.",
    tag = "Users - Bans",
    params(("id" = String, Path, description = "The internal UUID, username or discord ID of the user"), ("ban_id" = Uuid, Path, description = "Ban UUID")),
    request_body = UserBanUpdate,
    responses((status = 200, body = UserBan), (status = 400, description = "No changes were provided!", body = ErrorResponse), (status = 403, body = ErrorResponse), (status = 404, body = ErrorResponse)),
    security(("bearer_token" = ["UserBan"])),
)]
#[patch("/{ban_id}", wrap = "UserAuth::require(Permission::UserBan)")]
async fn update(
    db: web::Data<Arc<DbAppState>>,
    path: web::Path<(String, Uuid)>,
    body: web::Json<UserBanUpdate>,
    authenticated: Authenticated,
    root_span: RootSpan,
) -> Result<HttpResponse, ApiError> {
    root_span.record("body", tracing::field::debug(&body));
    let (id, ban_id) = path.into_inner();
    let result = db
        .transaction(move |conn| {
            let user = User::find(conn, id.as_str())?;
            UserBan::update(conn, user.id, ban_id, body.into_inner(), &authenticated)
        })
        .await?;
    Ok(HttpResponse::Ok().json(result))
}

#[utoipa::path(
    post,
    summary = "[Staff]Revoke a user ban",
    description = "Manually removes a user ban before it expires. Your privilege must be strictly higher than the target user's.",
    tag = "Users - Bans",
    params(("id" = String, Path, description = "Internal UUID, username, or Discord ID"), ("ban_id" = Uuid, Path, description = "Ban UUID")),
    responses((status = 200, body = UserBan), (status = 400, body = ErrorResponse), (status = 403, body = ErrorResponse), (status = 404, body = ErrorResponse)),
    security(("bearer_token" = ["UserBan"])),
)]
#[post("/{ban_id}/revoke", wrap = "UserAuth::require(Permission::UserBan)")]
async fn revoke(
    db: web::Data<Arc<DbAppState>>,
    path: web::Path<(String, Uuid)>,
    authenticated: Authenticated,
) -> Result<HttpResponse, ApiError> {
    let (id, ban_id) = path.into_inner();
    let result = db
        .transaction(move |conn| {
            let user = User::find(conn, id.as_str())?;
            UserBan::revoke(conn, user.id, ban_id, &authenticated)
        })
        .await?;
    Ok(HttpResponse::Ok().json(result))
}

#[derive(OpenApi)]
#[openapi(
    tags((name = "Users - Bans", description = "User bans/redactions")),
    components(schemas(UserBan, UserBanCreate, UserBanPage, UserBanResolved, UserBanUpdate)),
    paths(list, create, update, revoke)
)]
pub struct ApiDoc;

pub fn init_routes(config: &mut web::ServiceConfig) {
    config.service(
        web::scope("/{id}/bans")
            .service(list)
            .service(create)
            .service(update)
            .service(revoke),
    );
}
