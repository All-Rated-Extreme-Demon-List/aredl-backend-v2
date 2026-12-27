use crate::list::List;
use crate::list::submissions::sync;
use crate::{
    app_data::db::DbAppState,
    auth::{Authenticated, Permission, UserAuth},
    cache_control::CacheController,
    error_handler::{ApiError, ErrorResponse},
    list::{
        records::Record,
        submissions::{
            Submission, SubmissionPage, SubmissionResolved, SubmissionStatus,
            patch::{SubmissionPatchMod, SubmissionPatchUser},
            post::{SubmissionInsert, SubmissionPostMod},
            resolved::{ResolvedSubmissionPage, SubmissionQueryOptions, SubmissionsSortField},
        },
    },
    notifications::WebsocketNotification,
    page_helper::{PageQuery, Paginated},
    providers::ProvidersAppState,
};
use actix_web::{HttpResponse, delete, get, patch, post, web};
use std::sync::Arc;
use tokio::sync::broadcast;
use tracing_actix_web::RootSpan;
use utoipa::OpenApi;
use uuid::Uuid;

use super::{
    history, queue,
    settings::{SubmissionSettings, SubmissionSettingsResolved, SubmissionSettingsUpdate},
};

#[utoipa::path(
    get,
    summary = "[Staff]List submissions",
    description = "Get a possibly filtered list of resolved submissions.",
    tag = "List - Submissions",
    responses(
        (status = 200, body = Paginated<ResolvedSubmissionPage>),
    ),
    params(
        ("list" = List, Path, description = "The selected list (classic / aredl or platformer / arepl)"),
        ("sort" = Option<SubmissionsSortField>, Query, description = "The sorting type to use. Sorting by completion time is only possible for platformer"),
        PageQuery<50>,
        ("level_filter" = Option<Uuid>, Query, description = "Filter submissions to a specific level UUID"),
        ("status_filter" = Option<SubmissionStatus>, Query, description = "Filter submissions to specific statuses"),
        ("mobile_filter" = Option<bool>, Query, description = "Filter submissions to mobile/desktop submissions only"),
        ("submitter_filter" = Option<String>, Query, description = "Filter submissions to a specific submitter (UUID, discord ID, or username)"),
        ("submitter_opinion_perms_filter" = Option<bool>, Query, description = "Filter submissions by submitters who have 9+ extremes"),
        ("submitter_high_extremes_filter" = Option<bool>, Query, description = "Filter submissions by submitters who have 49+ extremes"),
        ("priority_filter" = Option<bool>, Query, description = "Filter submissions to priority/non-priority submissions"),
        ("reviewer_filter" = Option<String>, Query, description = "Filter submissions to a specific reviewer (UUID, discord ID, or username)"),
        ("note_filter" = Option<String>, Query, description = "Filter submissions that contain a specific note substring"),
),
    security(("bearer_token" = ["SubmissionReview"])),
)]
#[get("", wrap = "UserAuth::require(Permission::SubmissionReview)")]
async fn find_all(
    list: web::Path<List>,
    db: web::Data<Arc<DbAppState>>,
    page_query: web::Query<PageQuery<50>>,
    options: web::Query<SubmissionQueryOptions>,
    authenticated: Authenticated,
) -> Result<HttpResponse, ApiError> {
    let submissions = db
        .run(move |conn| {
            ResolvedSubmissionPage::find_all(
                conn,
                *list,
                page_query.into_inner(),
                options.into_inner(),
                &authenticated,
            )
        })
        .await?;
    Ok(HttpResponse::Ok().json(submissions))
}

#[utoipa::path(
    get,
    summary = "[Auth]Get a resolved submission",
    description = "Get a specific submission by its ID. If you aren't staff, the submission must be yours.",
    tag = "List - Submissions",
    responses(
        (status = 200, body = SubmissionResolved),
        (status = 404, description = "Submission not found or not visible to this user", body = ErrorResponse)
    ),
    params(
        ("list" = List, Path, description = "The selected list (classic / aredl or platformer / arepl)"),
        ("id" = Uuid, description = "The ID of the submission")
    ),
    security(("bearer_token" = [])),
)]
#[get("/{id}", wrap = "UserAuth::load()")]
async fn find_one(
    db: web::Data<Arc<DbAppState>>,
    path: web::Path<SubmissionPath>,
    authenticated: Authenticated,
) -> Result<HttpResponse, ApiError> {
    let submission = db
        .run(move |conn| SubmissionResolved::find_one(conn, path.list, path.id, &authenticated))
        .await?;
    Ok(HttpResponse::Ok().json(submission))
}

#[utoipa::path(
    get,
    summary = "[Staff]Find duplicated videos",
    description = "Find submissions using the same video link as the specified one and that were not sent by the same user",
    tag = "List - Submissions",
    responses(
        (status = 200, body = Vec<SubmissionResolved>),
        (status = 401, description = "Authentication required", body = ErrorResponse),
        (status = 403, description = "SubmissionReview permission required", body = ErrorResponse),
        (status = 404, description = "Submission not found in the selected list", body = ErrorResponse)
    ),
    params(
        ("list" = List, Path, description = "The selected list (classic / aredl or platformer / arepl)"),
        ("id" = Uuid, Path, description = "The ID of the submission")
    ),
    security(("bearer_token" = ["SubmissionReview"])),
)]
#[get(
    "/{id}/video-duplicates",
    wrap = "UserAuth::require(Permission::SubmissionReview)"
)]
async fn find_video_duplicates(
    db: web::Data<Arc<DbAppState>>,
    path: web::Path<SubmissionPath>,
) -> Result<HttpResponse, ApiError> {
    let records = db
        .run(move |conn| Submission::find_video_duplicates(conn, path.list, path.id))
        .await?;
    Ok(HttpResponse::Ok().json(records))
}

#[utoipa::path(
    get,
    summary = "[Auth]Get own submissions",
    description = "List all submissions submitted by the logged in user.",
    tag = "List - Submissions",
    responses(
        (status = 200, body = Paginated<ResolvedSubmissionPage>),
    ),
    params(
        ("list" = List, Path, description = "The selected list (classic / aredl or platformer / arepl)"),
        ("sort" = Option<SubmissionsSortField>, Query, description = "The sorting type to use. Completion-time sorting is only available for platformer."),
        ("priority_filter" = Option<bool>, Query, description = "Filter submissions to priority/non-priority submissions"),
        ("note_filter" = Option<String>, Query, description = "Filter submissions that contain a specific note substring"),
        PageQuery<50>,
        ("level_filter" = Option<Uuid>, Query, description = "Filter submissions to a specific level UUID"),
        ("status_filter" = Option<SubmissionStatus>, Query, description = "Filter submissions to specific statuses"),
        ("mobile_filter" = Option<bool>, Query, description = "Filter submissions to mobile/desktop submissions only")
),
    security(("bearer_token" = [])),
)]
#[get("/@me", wrap = "UserAuth::load()")]
async fn find_me(
    list: web::Path<List>,
    db: web::Data<Arc<DbAppState>>,
    page_query: web::Query<PageQuery<50>>,
    options: web::Query<SubmissionQueryOptions>,
    authenticated: Authenticated,
) -> Result<HttpResponse, ApiError> {
    let submissions = db
        .run(move |conn| {
            ResolvedSubmissionPage::find_own(
                conn,
                *list,
                page_query.into_inner(),
                options.into_inner(),
                &authenticated,
            )
        })
        .await?;
    Ok(HttpResponse::Ok().json(submissions))
}

#[utoipa::path(
    post,
    summary = "[Auth]Create a submission",
    description = "Create a submission to be checked by a reviewer.",
    tag = "List - Submissions",
    params(("list" = List, Path, description = "The selected list (classic / aredl or platformer / arepl)")),
    responses(
        (status = 201, body = Submission),
        (status = 400, description = "Invalid completion video or raw footage URL", body = ErrorResponse, examples(
            ("invalid_video_url" = (value = json!({"message": "Invalid completion video URL: Malformed URL"}))),
            ("invalid_raw_url" = (value = json!({"message": "Invalid raw footage URL: Malformed URL"})))
        )),
        (status = 403, description = "You have been banned from the list, or submissions are currently disabled", body = ErrorResponse, examples(
            ("banned" = (value = json!({"message": "You have been banned from the list."}))),
            ("disabled" = (value = json!({"message": "Submissions are currently disabled"})))
        )),
        (status = 404, description = "User or level not found", body = ErrorResponse),
        (status = 409, description = "You already have a submission for this level", body = ErrorResponse),
        (status = 410, description = "This level has been removed from the list", body = ErrorResponse),
        (status = 422, description = "This level is on the legacy list, required raw footage is missing, the completion time does not match the selected list, or the completion video provider is unsupported or not allowed", body = ErrorResponse, examples(
            ("legacy_level" = (value = json!({"message": "This level is on the legacy list and is not accepting records."}))),
            ("raw_footage_required" = (value = json!({"message": "This level requires raw footage"}))),
            ("unsupported_video_url" = (value = json!({"message": "Invalid completion video URL: URL does not match any known supported providers. Please refer to our guidelines for a list of supported websites."}))),
            ("disallowed_video_provider" = (value = json!({"message": "Invalid completion video URL: This provider is not allowed for this field"})))
        ))
    ),
    request_body = SubmissionPostMod,
    security(("bearer_token" = [])),
)]
#[post("", wrap = "UserAuth::load()")]
async fn create(
    list: web::Path<List>,
    db: web::Data<Arc<DbAppState>>,
    body: web::Json<SubmissionPostMod>,
    authenticated: Authenticated,
    providers: web::Data<Arc<ProvidersAppState>>,
    root_span: RootSpan,
    notify_tx: web::Data<broadcast::Sender<WebsocketNotification>>,
) -> Result<HttpResponse, ApiError> {
    root_span.record("body", tracing::field::debug(&body));
    let created = db
        .run(move |conn| {
            authenticated.ensure_not_banned(conn)?;
            Submission::create(
                conn,
                *list,
                body.into_inner(),
                &authenticated,
                providers.get_ref(),
                notify_tx.get_ref(),
            )
        })
        .await?;
    Ok(HttpResponse::Created().json(created))
}

#[utoipa::path(
    patch,
    summary = "[Auth]Edit a submission",
    description = "Edit a submission. If you aren't staff, the submission must be yours and not being actively reviewed.",
    tag = "List - Submissions",
    responses(
        (status = 200, body = Submission),
        (status = 400, description = "Invalid completion video or raw footage URL, no changes provided, or editing a non-pending submission while submissions are closed", body = ErrorResponse, examples(
            ("invalid_video_url" = (value = json!({"message": "Invalid completion video URL: Malformed URL"}))),
            ("invalid_raw_url" = (value = json!({"message": "Invalid raw footage URL: Malformed URL"}))),
            ("no_changes" = (value = json!({"message": "No changes were provided!"}))),
            ("submissions_closed" = (value = json!({"message": "Submissions are currently closed. You can only edit pending submissions."})))
        )),
        (status = 403, description = "User is banned, submission is locked or belongs to another user, or reviewer permissions are insufficient", body = ErrorResponse, examples(
            ("banned" = (value = json!({"message": "You have been banned from submitting records."}))),
            ("not_submitter" = (value = json!({"message": "You can only edit your own submissions."}))),
            ("locked" = (value = json!({"message": "This submission has been locked and cannot be edited"}))),
            ("reviewer_permissions" = (value = json!({"message": "You do not have permission to edit this submission."})))
        )),
        (status = 404, description = "User, submission or level not found", body = ErrorResponse),
        (status = 409, description = "This submission is currently being reviewed and cannot be edited", body = ErrorResponse),
        (status = 410, description = "This level has been removed from the list", body = ErrorResponse),
        (status = 422, description = "Required raw footage is missing, the completion time does not match the selected list, or the completion video provider is unsupported or not allowed", body = ErrorResponse, examples(
            ("required_raw_footage" = (value = json!({"message": "This level requires raw footage"}))),
            ("platformer_raw_footage" = (value = json!({"message": "Platformer submissions require raw footage"}))),
            ("classic_completion_time" = (value = json!({"message": "Classic submissions cannot have a completion time"}))),
            ("platformer_completion_time" = (value = json!({"message": "Platformer submissions require a completion time"}))),
            ("unsupported_video_url" = (value = json!({"message": "Invalid completion video URL: URL does not match any known supported providers. Please refer to our guidelines for a list of supported websites."}))),
            ("disallowed_video_provider" = (value = json!({"message": "Invalid completion video URL: This provider is not allowed for this field"})))
        ))
    ),
    params(
        ("list" = List, Path, description = "The selected list (classic / aredl or platformer / arepl)"),
        ("id" = Uuid, description = "The ID of the submission")
    ),
    request_body = SubmissionPatchMod,
    security(("bearer_token" = [])),
)]
#[patch("/{id}", wrap = "UserAuth::load()")]
async fn patch(
    db: web::Data<Arc<DbAppState>>,
    path: web::Path<SubmissionPath>,
    body: web::Json<SubmissionPatchMod>,
    authenticated: Authenticated,
    root_span: RootSpan,
    notify_tx: web::Data<broadcast::Sender<WebsocketNotification>>,
    providers: web::Data<Arc<ProvidersAppState>>,
) -> Result<HttpResponse, ApiError> {
    root_span.record("body", tracing::field::debug(&body));
    let list = path.list;
    let providers_clone = providers.clone();
    let patched = db
        .run(move |conn| {
            if authenticated.has_permission(conn, Permission::SubmissionReview)? {
                SubmissionPatchMod::patch(
                    body.into_inner(),
                    path.id,
                    conn,
                    path.list,
                    &authenticated,
                    notify_tx.get_ref(),
                    providers.get_ref(),
                )
            } else {
                let user_patch = SubmissionPatchUser::from(body.into_inner());
                SubmissionPatchUser::patch(
                    user_patch,
                    path.id,
                    conn,
                    path.list,
                    &authenticated,
                    providers.get_ref(),
                )
            }
        })
        .await?;

    // if the status submission is changed to accepted, trigger other actions (timestamp update, badges, bounties, etc)
    if patched.status == SubmissionStatus::Accepted {
        Record::post_accept_actions(db, list, std::slice::from_ref(&patched), providers_clone);
    }
    Ok(HttpResponse::Ok().json(patched))
}

#[utoipa::path(
    post,
    summary = "[Staff]Claim a submission",
    description = "Claim the oldest eligible submission from a queue selected using the configured percentages. Reviewers without raw footage permission use the short queue. If the selected queue is empty, the full queue is tried when permitted, followed by the opposite priority category.",
    tag = "List - Submissions",
    params(("list" = List, Path, description = "The selected list (classic / aredl or platformer / arepl)")),
    responses(
        (status = 200, body = SubmissionResolved),
        (status = 204, description = "There are no submissions available to claim")
    ),
    security(("bearer_token" = ["SubmissionReview"])),
)]
#[post("/claim", wrap = "UserAuth::require(Permission::SubmissionReview)")]
async fn claim(
    list: web::Path<List>,
    db: web::Data<Arc<DbAppState>>,
    authenticated: Authenticated,
) -> Result<HttpResponse, ApiError> {
    let claimed = db
        .run(move |conn| Submission::claim_next(conn, *list, &authenticated))
        .await?;

    Ok(match claimed {
        Some(item) => HttpResponse::Ok().json(item),
        None => HttpResponse::NoContent().finish(),
    })
}

#[utoipa::path(
    get,
    summary = "Get submission status",
    description = "Get the current status of submissions.",
    tag = "List - Submissions",
    params(("list" = List, Path, description = "The selected list (classic / aredl or platformer / arepl)")),
    responses(
        (status = 200, body = bool, content_type = "application/json"),
    ),
)]
#[get("/status", wrap = "CacheController::public_with_max_age(60)")]
async fn get_status(
    list: web::Path<List>,
    db: web::Data<Arc<DbAppState>>,
) -> Result<HttpResponse, ApiError> {
    let res = db
        .run(move |conn| SubmissionSettings::is_enabled(conn, *list))
        .await?;
    Ok(HttpResponse::Ok().json(res))
}

#[utoipa::path(
    get,
    summary = "[Staff]Get submission settings",
    tag = "List - Submissions",
    params(("list" = List, Path, description = "The selected list (classic / aredl or platformer / arepl)")),
    responses((status = 200, body = SubmissionSettingsResolved)),
    security(("bearer_token" = ["SubmissionStatusManage"])),
)]
#[actix_web::routes]
#[get(
    "/settings",
    wrap = "UserAuth::require(Permission::SubmissionStatusManage)"
)]
async fn get_settings(
    list: web::Path<List>,
    db: web::Data<Arc<DbAppState>>,
) -> Result<HttpResponse, ApiError> {
    let settings = db
        .run(move |conn| SubmissionSettingsResolved::get(conn, *list))
        .await?;
    Ok(HttpResponse::Ok().json(settings))
}

#[utoipa::path(
    put,
    summary = "[Staff]Update submission settings",
    tag = "List - Submissions",
    params(("list" = List, Path, description = "The selected list (classic / aredl or platformer / arepl)")),
    request_body = SubmissionSettingsUpdate,
    responses((status = 200, body = SubmissionSettingsResolved), (status = 400, body = ErrorResponse)),
    security(("bearer_token" = ["SubmissionStatusManage"])),
)]
#[actix_web::routes]
#[put(
    "/settings",
    wrap = "UserAuth::require(Permission::SubmissionStatusManage)"
)]
async fn update_settings(
    list: web::Path<List>,
    db: web::Data<Arc<DbAppState>>,
    authenticated: Authenticated,
    settings: web::Json<SubmissionSettingsUpdate>,
) -> Result<HttpResponse, ApiError> {
    let settings = db
        .run(move |conn| SubmissionSettings::update(conn, *list, authenticated.user_id, &settings))
        .await?;
    Ok(HttpResponse::Ok().json(settings))
}

#[utoipa::path(
    delete,
    summary = "[Auth]Delete a submission",
    description = "Delete a submission by its ID. If you aren't staff, the submission must be yours and in the pending state.",
    tag = "List - Submissions",
    responses(
        (status = 204),
    ),
    params(
        ("list" = List, Path, description = "The selected list (classic / aredl or platformer / arepl)"),
        ("id" = Uuid, description = "The ID of the submission")
    ),
    security(("bearer_token" = [])),
)]
#[delete("/{id}", wrap = "UserAuth::load()")]
async fn delete(
    db: web::Data<Arc<DbAppState>>,
    path: web::Path<SubmissionPath>,
    authenticated: Authenticated,
) -> Result<HttpResponse, ApiError> {
    db.run(move |conn| Submission::delete(conn, path.list, path.id, &authenticated))
        .await?;
    Ok(HttpResponse::NoContent().finish())
}

#[derive(OpenApi)]
#[openapi(
    tags(
        (name = "List - Submissions", description = "Endpoints for fetching and managing submissions")
    ),
    nest(
        (path = "/", api=history::ApiDoc),
        (path = "/", api=queue::ApiDoc),
        (path = "/sync", api=sync::ApiDoc)
    ),
    components(
        schemas(
            Submission,
            SubmissionPage,
            SubmissionResolved,
            SubmissionSettingsResolved,
            SubmissionSettingsUpdate,
            SubmissionStatus,
            Record,
            SubmissionPatchMod,
            SubmissionPatchUser,
            SubmissionInsert,
            SubmissionPage,
            SubmissionQueryOptions,
            SubmissionResolved,
            ResolvedSubmissionPage,
        )
    ),
    paths(
        find_all,
        find_one,
        find_video_duplicates,
        find_me,
        claim,
        get_status,
        get_settings,
        update_settings,
        create,
        patch,
        delete,
    )
)]
pub struct ApiDoc;
pub fn init_routes(config: &mut web::ServiceConfig) {
    config.service(
        web::scope("/submissions")
            .service(claim)
            .service(get_settings)
            .service(update_settings)
            .service(find_me)
            .service(get_status)
            .configure(history::init_routes)
            .configure(queue::init_routes)
            .configure(sync::init_routes)
            .service(find_one)
            .service(find_video_duplicates)
            .service(patch)
            .service(delete)
            .service(create)
            .service(find_all),
    );
}

#[derive(serde::Deserialize)]
pub struct SubmissionPath {
    pub list: List,
    pub id: Uuid,
}
