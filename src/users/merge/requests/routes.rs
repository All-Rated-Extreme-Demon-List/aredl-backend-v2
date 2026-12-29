use crate::app_data::db::DbAppState;
use crate::auth::Authenticated;
use crate::auth::{Permission, UserAuth};
use crate::error_handler::{ApiError, ErrorResponse};
use crate::page_helper::{PageQuery, Paginated};
use crate::users::User;
use crate::users::merge::requests::{
    MergeRequest, MergeRequestBanStatus, MergeRequestInsert, MergeRequestPage,
    MergeRequestQueryOptions, ResolvedMergeRequest,
};
use actix_web::web;
use actix_web::{HttpResponse, Result, delete, get, post};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tracing_actix_web::RootSpan;
use utoipa::{OpenApi, ToSchema};
use uuid::Uuid;

#[derive(Serialize, Deserialize, Debug, ToSchema)]
pub struct MergeRequestOptions {
    /// The secondary user to merge, whose data will be merged into the authenticated user.
    pub secondary_user: Uuid,
}

#[utoipa::path(
    get,
    summary = "[Staff]Get merge request",
    description = "Get information about a specific merge request",
    tag = "Users - Merges",
    params(
		("id" = Uuid, Path, description = "Internal UUID of the merge request to find"),
	),
    responses(
        (status = 200, body = ResolvedMergeRequest),
        (status = 404, description = "Merge request not found", body = ErrorResponse)
    ),
    security(("bearer_token" = ["MergeReview"])),
)]
#[get("/{id}", wrap = "UserAuth::require(Permission::MergeReview)")]
async fn find_one(
    db: web::Data<Arc<DbAppState>>,
    id: web::Path<Uuid>,
) -> Result<HttpResponse, ApiError> {
    let result = db
        .run(move |conn| ResolvedMergeRequest::find_one(conn, id.into_inner()))
        .await?;
    Ok(HttpResponse::Ok().json(result))
}

#[utoipa::path(
    get,
    summary = "[Staff]Get merge requests",
    description = "Paginated list of pending/denied merge requests",
    tag = "Users - Merges",
    params(
        ("claimed_filter" = Option<bool>, Query, description = "Filter merge requests to claimed/unclaimed requests"),
        ("rejected_filter" = Option<bool>, Query, description = "Filter merge requests to rejected/pending requests"),
        ("user_filter" = Option<String>, Query, description = "Filter merge requests involving a specific user (UUID, discord ID, or username)"),
		PageQuery<20>,
	),
    responses(
        (status = 200, body = Paginated<MergeRequestPage>),
    ),
    security(("bearer_token" = ["MergeReview"])),
)]
#[get("", wrap = "UserAuth::require(Permission::MergeReview)")]
async fn list(
    db: web::Data<Arc<DbAppState>>,
    page_query: web::Query<PageQuery<20>>,
    options: web::Query<MergeRequestQueryOptions>,
) -> Result<HttpResponse, ApiError> {
    let result = db
        .run(move |conn| {
            MergeRequestPage::find_all(conn, page_query.into_inner(), &options.into_inner())
        })
        .await?;
    Ok(HttpResponse::Ok().json(result))
}

#[utoipa::path(
    post,
    summary = "[Staff]Claim merge request",
    description = "Finds the oldest unclaimed merge request, marks it as claimed and returns it.",
    tag = "Users - Merges",
    responses(
        (status = 200, body = MergeRequest),
        (status = 204, description = "There are no merge requests available to claim"),
    ),
    security(("bearer_token" = ["MergeReview"])),
)]
#[post("/claim", wrap = "UserAuth::require(Permission::MergeReview)")]
async fn claim(db: web::Data<Arc<DbAppState>>) -> Result<HttpResponse, ApiError> {
    let result = db.transaction(MergeRequest::claim).await?;
    Ok(match result {
        Some(item) => HttpResponse::Ok().json(item),
        None => HttpResponse::NoContent().finish(),
    })
}

#[utoipa::path(
    post,
    summary = "[Auth]Create merge request",
    description = "Creates a new merge request for the given user (secondary user) to be merged into the authenticated user (primary user).",
    tag = "Users - Merges",
    request_body = MergeRequestOptions,
    responses(
        (status = 200, body = MergeRequest),
        (status = 403, description = "You have been banned from the list, or from submitting merge requests", body = ErrorResponse, examples(
            ("list_banned" = (value = json!({"message": "You have been banned from the list."}))),
            ("merge_request_banned" = (value = json!({"message": "You have been banned from submitting merge requests."})))
        )),
        (status = 404, description = "Requesting or secondary user not found", body = ErrorResponse, examples(
            ("requesting_user" = (value = json!({"message": "Not found"}))),
            ("secondary_user" = (value = json!({"message": "The secondary user does not exist."})))
        )),
        (status = 409, description = "Secondary user is not a placeholder, you already have a pending merge request, or your previous request for this user was denied", body = ErrorResponse, examples(
            ("not_placeholder" = (value = json!({"message": "You can only submit merge requests for placeholder users. To merge your account with a user that is already linked to another discord account, please make a support post on our discord server."}))),
            ("pending_request" = (value = json!({"message": "You already submitted a merge request for your account. Please wait until it's either accepted or denied before submitting a new one."}))),
            ("denied_request" = (value = json!({"message": "Your previous request to merge with this user was denied. You cannot submit another one for the same user."})))
        )),
        (status = 422, description = "You cannot merge your account with itself", body = ErrorResponse)
    ),
    security(("bearer_token" = [])),
)]
#[post("", wrap = "UserAuth::load()")]
async fn create(
    db: web::Data<Arc<DbAppState>>,
    options: web::Json<MergeRequestOptions>,
    authenticated: Authenticated,
    root_span: RootSpan,
) -> Result<HttpResponse, ApiError> {
    root_span.record("body", tracing::field::debug(&options));
    let result = db
        .run(move |conn| {
            authenticated.ensure_not_banned(conn)?;

            MergeRequest::create(
                conn,
                &MergeRequestInsert {
                    primary_user: authenticated.user_id,
                    secondary_user: options.secondary_user,
                },
            )
        })
        .await?;

    Ok(HttpResponse::Ok().json(result))
}

#[utoipa::path(
    post,
    summary = "[Staff]Accept merge request",
    description = "Accepts an existing merge request, merges both users and deletes the request.",
    tag = "Users - Merges",
    params(
		("id" = Uuid, Path, description = "Internal UUID of the merge request to accept"),
	),
    responses(
        (status = 204),
        (status = 404, description = "Merge request not found", body = ErrorResponse)
    ),
    security(("bearer_token" = ["MergeReview"])),
)]
#[post("/{id}/accept", wrap = "UserAuth::require(Permission::MergeReview)")]
async fn accept(
    db: web::Data<Arc<DbAppState>>,
    id: web::Path<Uuid>,
) -> Result<HttpResponse, ApiError> {
    db.transaction(move |conn| MergeRequest::accept(conn, id.into_inner()))
        .await?;

    Ok(HttpResponse::NoContent().finish())
}

#[utoipa::path(
    post,
    summary = "[Staff]Deny merge request",
    description = "Rejects an existing merge request. Does not delete the request, but marks it as rejected.",
    tag = "Users - Merges",
    params(
		("id" = Uuid, Path, description = "Internal UUID of the merge request to reject"),
	),
    responses(
        (status = 200, body = MergeRequest),
        (status = 404, description = "Merge request not found", body = ErrorResponse)
    ),
    security(("bearer_token" = ["MergeReview"])),
)]
#[post("/{id}/reject", wrap = "UserAuth::require(Permission::MergeReview)")]
async fn reject(
    db: web::Data<Arc<DbAppState>>,
    id: web::Path<Uuid>,
) -> Result<HttpResponse, ApiError> {
    let result = db
        .transaction(move |conn| MergeRequest::reject(conn, id.into_inner()))
        .await?;

    Ok(HttpResponse::Ok().json(result))
}

#[utoipa::path(
    post,
    summary = "[Staff]Unclaim merge request",
    description = "Unclaims an existing merge request to make it available again",
    tag = "Users - Merges",
    params(
		("id" = Uuid, Path, description = "Internal UUID of the merge request to unclaim"),
	),
    responses(
        (status = 200, body = MergeRequest),
        (status = 404, description = "Merge request not found", body = ErrorResponse)
    ),
    security(("bearer_token" = ["MergeReview"])),
)]
#[post("/{id}/unclaim", wrap = "UserAuth::require(Permission::MergeReview)")]
async fn unclaim(
    db: web::Data<Arc<DbAppState>>,
    id: web::Path<Uuid>,
) -> Result<HttpResponse, ApiError> {
    let result = db
        .run(move |conn| MergeRequest::unclaim(conn, id.into_inner()))
        .await?;
    Ok(HttpResponse::Ok().json(result))
}

#[utoipa::path(
    post,
    summary = "[Staff]Ban user from merge requests",
    description = "Prevents a user from submitting new merge requests. Requests they already submitted are not affected. Your privilege level needs to be strictly higher than the one of the target user.",
    tag = "Users - Merges",
    params(
        ("id" = String, Path, description = "The internal UUID, username or discord ID of the user"),
    ),
    responses(
        (status = 200, body = MergeRequestBanStatus),
        (status = 403, description = "Insufficient privilege to affect this user", body = ErrorResponse),
        (status = 404, description = "User not found", body = ErrorResponse)
    ),
    security(("bearer_token" = ["MergeReview"])),
)]
#[post("/bans/{id}", wrap = "UserAuth::require(Permission::MergeReview)")]
async fn ban_user(
    db: web::Data<Arc<DbAppState>>,
    id: web::Path<String>,
    authenticated: Authenticated,
) -> Result<HttpResponse, ApiError> {
    let result = db
        .transaction(move |conn| {
            let user = User::find(conn, id.as_str())?;
            MergeRequest::set_user_banned(conn, user.id, true, &authenticated)
        })
        .await?;
    Ok(HttpResponse::Ok().json(result))
}

#[utoipa::path(
    delete,
    summary = "[Staff]Unban user from merge requests",
    description = "Allows a user to submit merge requests again. Your privilege level needs to be strictly higher than the one of the target user.",
    tag = "Users - Merges",
    params(
        ("id" = String, Path, description = "The internal UUID, username or discord ID of the user"),
    ),
    responses(
        (status = 200, body = MergeRequestBanStatus),
        (status = 403, description = "Insufficient privilege to affect this user", body = ErrorResponse),
        (status = 404, description = "User not found", body = ErrorResponse)
    ),
    security(("bearer_token" = ["MergeReview"])),
)]
#[delete("/bans/{id}", wrap = "UserAuth::require(Permission::MergeReview)")]
async fn unban_user(
    db: web::Data<Arc<DbAppState>>,
    id: web::Path<String>,
    authenticated: Authenticated,
) -> Result<HttpResponse, ApiError> {
    let result = db
        .transaction(move |conn| {
            let user = User::find(conn, id.as_str())?;
            MergeRequest::set_user_banned(conn, user.id, false, &authenticated)
        })
        .await?;
    Ok(HttpResponse::Ok().json(result))
}

#[derive(OpenApi)]
#[openapi(
    components(schemas(
        ResolvedMergeRequest,
        MergeRequest,
        MergeRequestBanStatus,
        MergeRequestPage,
        MergeRequestOptions
    )),
    paths(
        list, find_one, claim, create, accept, reject, unclaim, ban_user, unban_user
    )
)]
pub struct ApiDoc;
pub fn init_routes(config: &mut web::ServiceConfig) {
    config.service(
        web::scope("/requests")
            .service(list)
            .service(claim)
            .service(find_one)
            .service(create)
            .service(accept)
            .service(reject)
            .service(unclaim)
            .service(ban_user)
            .service(unban_user),
    );
}
