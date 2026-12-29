use chrono::{DateTime, Utc};
use diesel::pg::Pg;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::app_data::db::DbConnection;
use crate::audit::{AuditEntityType, AuditLogEntry, Auditable};
use crate::auth::Authenticated;
use crate::error_handler::ApiError;
use crate::page_helper::{PageQuery, Paginated};
use crate::schema::{merge_requests, users};
use crate::users::me::notifications::{Notification, NotificationType};
use crate::users::merge::merge_users;
use crate::users::{AccountStatus, BaseUser, user_filter};

use diesel::prelude::*;
#[derive(Serialize, Deserialize, Debug, ToSchema, Insertable)]
#[diesel(table_name = merge_requests, check_for_backend(Pg))]
pub struct MergeRequestInsert {
    pub primary_user: Uuid,
    pub secondary_user: Uuid,
}

#[derive(Serialize, Deserialize, Selectable, AsChangeset, Queryable, Debug, ToSchema)]
#[diesel(table_name = merge_requests, check_for_backend(Pg))]
pub struct MergeRequest {
    /// Internal UUID of the merge request
    pub id: Uuid,
    /// Internal UUID of the primary user who made the request
    pub primary_user: Uuid,
    /// Internal UUID of the secondary user whose data will be merged
    pub secondary_user: Uuid,
    /// Whether the request was rejected or not (still pending)
    pub is_rejected: bool,
    /// Whether the request was claimed and under review or not
    pub is_claimed: bool,
    /// Timestamp of when the request was made
    pub created_at: DateTime<Utc>,
    /// Timestamp of when the request was last updated
    pub updated_at: DateTime<Utc>,
}

#[derive(Serialize, Deserialize, Debug, ToSchema)]
pub struct ResolvedMergeRequest {
    /// Internal UUID of the merge request
    pub id: Uuid,
    /// Primary user who made the request
    pub primary_user: BaseUser,
    /// Secondary user whose data will be merged
    pub secondary_user: BaseUser,
    /// Whether the request was rejected or not (still pending)
    pub is_rejected: bool,
    /// Whether the request was claimed and under review or not
    pub is_claimed: bool,
    /// Timestamp of when the request was made
    pub created_at: DateTime<Utc>,
    /// Timestamp of when the request was last updated
    pub updated_at: DateTime<Utc>,
}

/// Kept separate from `User`, as this must only be visible to staff.
#[derive(Serialize, Deserialize, Selectable, Queryable, Debug, ToSchema)]
#[diesel(table_name = users, check_for_backend(Pg))]
pub struct MergeRequestBanStatus {
    /// Internal UUID of the user
    pub id: Uuid,
    /// Username of the user
    pub username: String,
    /// Global display name of the user
    pub global_name: String,
    /// Whether the user has been banned from submitting merge requests
    pub merge_request_banned: bool,
}

impl Auditable for MergeRequestBanStatus {
    const ENTITY_TYPE: AuditEntityType = AuditEntityType::User;

    fn entity_id(&self) -> Uuid {
        self.id
    }

    fn entity_display(&self, _conn: &mut DbConnection) -> Result<String, ApiError> {
        Ok(self.global_name.clone())
    }
}

#[derive(Serialize, Deserialize, ToSchema)]
pub struct MergeRequestQueryOptions {
    pub claimed_filter: Option<bool>,
    pub rejected_filter: Option<bool>,
    pub user_filter: Option<String>,
}

#[derive(Serialize, Deserialize, Debug, ToSchema)]
pub struct MergeRequestPage {
    /// Resolved merge requests for this page
    pub data: Vec<ResolvedMergeRequest>,
}

impl From<(MergeRequest, BaseUser, BaseUser)> for ResolvedMergeRequest {
    fn from(
        (merge_request, primary_user, secondary_user): (MergeRequest, BaseUser, BaseUser),
    ) -> Self {
        Self {
            id: merge_request.id,
            primary_user,
            secondary_user,
            is_rejected: merge_request.is_rejected,
            is_claimed: merge_request.is_claimed,
            created_at: merge_request.created_at,
            updated_at: merge_request.updated_at,
        }
    }
}

impl ResolvedMergeRequest {
    pub fn find_one(conn: &mut DbConnection, id: Uuid) -> Result<Self, ApiError> {
        let users2 = alias!(users as users2);
        let request: Self = merge_requests::table
            .inner_join(users::table)
            .inner_join(users2.on(merge_requests::secondary_user.eq(users2.field(users::id))))
            .filter(merge_requests::id.eq(id))
            .select((
                MergeRequest::as_select(),
                BaseUser::as_select(),
                users2.fields(<BaseUser as Selectable<Pg>>::construct_selection()),
            ))
            .first::<(MergeRequest, BaseUser, BaseUser)>(conn)?
            .into();

        Ok(request)
    }
}

impl MergeRequestPage {
    pub fn find_all<const D: i64>(
        conn: &mut DbConnection,
        page_query: PageQuery<D>,
        options: &MergeRequestQueryOptions,
    ) -> Result<Paginated<Self>, ApiError> {
        let users2 = alias!(users as users2);
        let build_filtered = || {
            let mut q = merge_requests::table
                .inner_join(users::table)
                .inner_join(users2.on(merge_requests::secondary_user.eq(users2.field(users::id))))
                .into_boxed::<Pg>();

            if let Some(claimed) = options.claimed_filter {
                q = q.filter(
                    merge_requests::is_claimed
                        .eq(claimed)
                        .and(merge_requests::is_rejected.eq(false)),
                );
            }

            if let Some(rejected) = options.rejected_filter {
                q = q.filter(merge_requests::is_rejected.eq(rejected));
            }

            if let Some(user) = &options.user_filter {
                q = q.filter(
                    merge_requests::primary_user
                        .eq_any(user_filter(user).select(users::id))
                        .or(merge_requests::secondary_user
                            .eq_any(user_filter(user).select(users::id))),
                );
            }

            q
        };

        let total_count: i64 = build_filtered().count().get_result(conn)?;

        let data: Vec<ResolvedMergeRequest> = build_filtered()
            .order(merge_requests::updated_at.desc())
            .limit(page_query.per_page())
            .offset(page_query.offset())
            .select((
                MergeRequest::as_select(),
                BaseUser::as_select(),
                users2.fields(<BaseUser as Selectable<Pg>>::construct_selection()),
            ))
            .load::<(MergeRequest, BaseUser, BaseUser)>(conn)?
            .into_iter()
            .map(ResolvedMergeRequest::from)
            .collect();

        Ok(Paginated::from_data(
            page_query,
            total_count,
            MergeRequestPage { data },
        ))
    }
}

impl MergeRequest {
    pub fn create(conn: &mut DbConnection, request: &MergeRequestInsert) -> Result<Self, ApiError> {
        let is_banned = users::table
            .find(request.primary_user)
            .select(users::merge_request_banned)
            .first::<bool>(conn)?;

        if is_banned {
            return Err(ApiError::Forbidden(
                "You have been banned from submitting merge requests.",
            ));
        }

        if request.primary_user == request.secondary_user {
            return Err(ApiError::UnprocessableEntity(
                "You cannot merge your account with itself.",
            ));
        }

        let secondary_user_data = users::table
            .filter(users::id.eq(request.secondary_user))
            .select((users::id, users::placeholder))
            .first::<(Uuid, bool)>(conn)
            .optional()?;

        if let Some((_user_id, is_placeholder)) = secondary_user_data {
            if !is_placeholder {
                return Err(ApiError::Conflict(
                    "You can only submit merge requests for placeholder users. To merge your account with a user that is already linked to another discord account, please make a support post on our discord server.",
                ));
            }
        } else {
            return Err(ApiError::NotFound("The secondary user does not exist."));
        }

        // pending requests first, as only those block requests for any other user
        let existing_is_rejected = merge_requests::table
            .filter(merge_requests::primary_user.eq(request.primary_user))
            .filter(
                merge_requests::is_rejected
                    .eq(false)
                    .or(merge_requests::secondary_user.eq(request.secondary_user)),
            )
            .order(merge_requests::is_rejected.asc())
            .select(merge_requests::is_rejected)
            .first::<bool>(conn)
            .optional()?;

        match existing_is_rejected {
            Some(false) => {
                return Err(ApiError::Conflict(
                    "You already submitted a merge request for your account. Please wait until it's either accepted or denied before submitting a new one.",
                ));
            }
            Some(true) => {
                return Err(ApiError::Conflict(
                    "Your previous request to merge with this user was denied. You cannot submit another one for the same user.",
                ));
            }
            None => {}
        }

        let new_request = diesel::insert_into(merge_requests::table)
            .values(request)
            .returning(Self::as_select())
            .get_result::<Self>(conn)?;

        Ok(new_request)
    }

    /// Bans or unbans a user from submitting merge requests.
    pub fn set_user_banned(
        conn: &mut DbConnection,
        user_id: Uuid,
        banned: bool,
        authenticated: &Authenticated,
    ) -> Result<MergeRequestBanStatus, ApiError> {
        authenticated.ensure_has_higher_privilege_than_user(conn, user_id)?;

        let before = users::table
            .find(user_id)
            .filter(users::account_status.ne(AccountStatus::Deleted))
            .for_update()
            .select(MergeRequestBanStatus::as_select())
            .first::<MergeRequestBanStatus>(conn)?;

        let after = diesel::update(users::table.find(user_id))
            .set(users::merge_request_banned.eq(banned))
            .returning(MergeRequestBanStatus::as_select())
            .get_result::<MergeRequestBanStatus>(conn)?;

        AuditLogEntry::log_update(conn, Some(authenticated.user_id), &before, &after)?;
        Ok(after)
    }

    pub fn claim(conn: &mut DbConnection) -> Result<Option<Self>, ApiError> {
        let next_id = merge_requests::table
            .filter(merge_requests::is_claimed.eq(false))
            .filter(merge_requests::is_rejected.eq(false))
            .select(merge_requests::id)
            .order(merge_requests::updated_at.asc())
            .for_update()
            .skip_locked()
            .first::<Uuid>(conn)
            .optional()?;

        let Some(next_id) = next_id else {
            return Ok(None);
        };

        let result = diesel::update(merge_requests::table)
            .set(merge_requests::is_claimed.eq(true))
            .filter(merge_requests::id.eq(next_id))
            .returning(Self::as_select())
            .get_result::<Self>(conn)
            .optional()?;
        Ok(result)
    }

    pub fn unclaim(conn: &mut DbConnection, id: Uuid) -> Result<Self, ApiError> {
        let result = diesel::update(merge_requests::table)
            .set(merge_requests::is_claimed.eq(false))
            .filter(merge_requests::id.eq(id))
            .returning(Self::as_select())
            .get_result::<Self>(conn)?;
        Ok(result)
    }

    pub fn accept(conn: &mut DbConnection, id: Uuid) -> Result<(), ApiError> {
        let merge_request = merge_requests::table
            .filter(merge_requests::id.eq(id))
            .select(MergeRequest::as_select())
            .get_result::<MergeRequest>(conn)?;
        merge_users(
            conn,
            merge_request.primary_user,
            merge_request.secondary_user,
        )?;

        Notification::create(
            conn,
            merge_request.primary_user,
            "Your merge request has been accepted!".to_owned(),
            NotificationType::Success,
        )?;

        diesel::delete(merge_requests::table)
            .filter(merge_requests::id.eq(id))
            .execute(conn)?;
        Ok(())
    }

    pub fn reject(conn: &mut DbConnection, id: Uuid) -> Result<MergeRequest, ApiError> {
        let result = diesel::update(merge_requests::table)
            .set(merge_requests::is_rejected.eq(true))
            .filter(merge_requests::id.eq(id))
            .returning(Self::as_select())
            .get_result(conn)?;

        Notification::create(
            conn,
            result.primary_user,
            "Your merge request has been rejected.".to_owned(),
            NotificationType::Failure,
        )?;
        Ok(result)
    }
}
