use crate::{
    app_data::db::DbConnection,
    audit::{AuditEntityType, AuditLogEntry, Auditable},
    auth::{Authenticated, Permission},
    error_handler::ApiError,
    list::submissions::SubmissionStatus,
    page_helper::{PageQuery, Paginated},
    schema::{submissions, user_bans, users},
    users::{AccountStatus, BaseUser, User},
};
use chrono::{DateTime, Utc};
use diesel::{pg::Pg, prelude::*};
use serde::{Deserialize, Serialize};
use serde_with::rust::double_option;
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize, Queryable, Selectable, ToSchema)]
#[diesel(table_name = user_bans, check_for_backend(Pg))]
pub struct UserBan {
    pub id: Uuid,
    pub user_id: Uuid,
    pub account_status: AccountStatus,
    /// Public reason for the ban (shown to the user)
    pub reason: String,
    /// Staff only additional note
    #[serde(skip_serializing_if = "Option::is_none")]
    pub staff_notes: Option<String>,
    /// The moderator who added this ban
    pub created_by: Option<Uuid>,
    pub created_at: DateTime<Utc>,
    /// When this ban should expire (permanent ban if null)
    pub expires_at: Option<DateTime<Utc>>,
    /// When this ban was revoked (either by staff or automatically after `expires_at`)
    pub ended_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct UserBanCreate {
    #[schema(minimum = 3, maximum = 4)]
    pub account_status: AccountStatus,
    /// Public reason for the ban (shown to the user)
    pub reason: String,
    /// Staff only additional note
    pub staff_notes: Option<String>,
    /// When this ban should expire (permanent ban if null)
    pub expires_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Serialize, Deserialize, AsChangeset, ToSchema)]
#[diesel(table_name = user_bans, check_for_backend(Pg))]
pub struct UserBanUpdate {
    /// Public reason for the ban (shown to the user)
    pub reason: Option<String>,
    /// Staff only additional note
    #[serde(default, with = "double_option")]
    pub staff_notes: Option<Option<String>>,
}

#[derive(Serialize, ToSchema)]
pub struct UserBanResolved {
    pub id: Uuid,
    pub user_id: Uuid,
    pub account_status: AccountStatus,
    /// Public reason for the ban (shown to the user)
    pub reason: String,
    /// Staff only additional note
    #[serde(skip_serializing_if = "Option::is_none")]
    pub staff_notes: Option<String>,
    /// The moderator who added this ban
    pub created_by: Option<BaseUser>,
    pub created_at: DateTime<Utc>,
    /// When this ban should expire (permanent ban if null)
    pub expires_at: Option<DateTime<Utc>>,
    /// When this ban was revoked (either by staff or automatically after `expires_at`)
    pub ended_at: Option<DateTime<Utc>>,
}

impl From<(UserBan, Option<BaseUser>)> for UserBanResolved {
    fn from((ban, created_by): (UserBan, Option<BaseUser>)) -> Self {
        Self {
            id: ban.id,
            user_id: ban.user_id,
            account_status: ban.account_status,
            reason: ban.reason,
            staff_notes: ban.staff_notes,
            created_by,
            created_at: ban.created_at,
            expires_at: ban.expires_at,
            ended_at: ban.ended_at,
        }
    }
}

#[derive(Serialize, ToSchema)]
pub struct UserBanPage {
    pub data: Vec<UserBanResolved>,
}

impl Auditable for UserBan {
    const ENTITY_TYPE: AuditEntityType = AuditEntityType::UserBan;

    fn entity_id(&self) -> Uuid {
        self.id
    }

    fn parent_entity_id(&self) -> Option<Uuid> {
        Some(self.user_id)
    }

    fn entity_display(&self, _conn: &mut DbConnection) -> Result<String, ApiError> {
        Ok(self.account_status.to_string())
    }

    fn parent_display(&self, conn: &mut DbConnection) -> Result<Option<String>, ApiError> {
        Ok(Some(User::find(conn, self.user_id)?.global_name))
    }
}

impl UserBan {
    pub fn find_all_user(
        conn: &mut DbConnection,
        user_id: Uuid,
        page: PageQuery<20>,
        authenticated: &Authenticated,
    ) -> Result<Paginated<UserBanPage>, ApiError> {
        let can_view_notes = authenticated.has_permission(conn, Permission::UserBan)?;
        let mut data = user_bans::table
            .left_join(users::table)
            .filter(user_bans::user_id.eq(user_id))
            .order((user_bans::created_at.desc(), user_bans::id.desc()))
            .limit(page.per_page())
            .offset(page.offset())
            .select((Self::as_select(), Option::<BaseUser>::as_select()))
            .load::<(Self, Option<BaseUser>)>(conn)?
            .into_iter()
            .map(UserBanResolved::from)
            .collect::<Vec<_>>();

        if !can_view_notes {
            for ban in &mut data {
                ban.staff_notes = None;
            }
        }

        let count = user_bans::table
            .filter(user_bans::user_id.eq(user_id))
            .count()
            .get_result(conn)?;

        Ok(Paginated::from_data(page, count, UserBanPage { data }))
    }

    pub fn create(
        conn: &mut DbConnection,
        user_id: Uuid,
        body: UserBanCreate,
        authenticated: &Authenticated,
    ) -> Result<Self, ApiError> {
        authenticated.ensure_has_higher_privilege_than_user(conn, user_id)?;

        let user_before = User::find(conn, user_id)?;

        if !matches!(
            body.account_status,
            AccountStatus::ListBanned | AccountStatus::Redacted
        ) {
            return Err(ApiError::BadRequest(
                "Ban status can either be ListBanned or Redacted",
            ));
        }

        let now = Utc::now();
        if body.expires_at.is_some_and(|expires_at| expires_at <= now) {
            return Err(ApiError::BadRequest("Ban expiry must be in the future"));
        }

        if user_before.account_status == AccountStatus::Redacted
            || body.account_status == AccountStatus::Redacted
        {
            authenticated.ensure_has_permission(conn, Permission::UserRedact)?;
        }

        let user_after = diesel::update(
            users::table
                .find(user_id)
                .filter(users::account_status.ne(AccountStatus::Deleted)),
        )
        .set(users::account_status.eq(body.account_status))
        .returning(User::as_select())
        .get_result::<User>(conn)?;

        let userban_before = user_bans::table
            .filter(user_bans::user_id.eq(user_id))
            .filter(user_bans::ended_at.is_null())
            .select(Self::as_select())
            .first::<Self>(conn)
            .optional()?;

        // expire previous active ban if any for that user
        if let Some(before) = userban_before {
            if before.account_status == AccountStatus::Redacted {
                authenticated.ensure_has_permission(conn, Permission::UserRedact)?;
            }

            let ended = diesel::update(user_bans::table.find(before.id))
                .set(user_bans::ended_at.eq(now))
                .returning(Self::as_select())
                .get_result::<Self>(conn)?;

            AuditLogEntry::log_update(conn, Some(authenticated.user_id), &before, &ended)?;
        }

        let new_ban = diesel::insert_into(user_bans::table)
            .values((
                user_bans::user_id.eq(user_id),
                user_bans::account_status.eq(body.account_status),
                user_bans::reason.eq(body.reason),
                user_bans::staff_notes.eq(body.staff_notes),
                user_bans::created_by.eq(Some(authenticated.user_id)),
                user_bans::created_at.eq(now),
                user_bans::expires_at.eq(body.expires_at),
            ))
            .returning(Self::as_select())
            .get_result::<Self>(conn)?;

        diesel::update(submissions::table.filter(submissions::submitted_by.eq(user_id)))
            .set((
                submissions::status.eq(SubmissionStatus::Denied),
                submissions::reviewer_id.eq(Some(authenticated.user_id)),
                submissions::reviewer_notes.eq("This submission has been automatically rejected because this player has been list banned."),
            )).execute(conn)?;

        AuditLogEntry::log_update(conn, Some(authenticated.user_id), &user_before, &user_after)?;
        AuditLogEntry::log_create(conn, Some(authenticated.user_id), &new_ban)?;
        Ok(new_ban)
    }

    pub fn update(
        conn: &mut DbConnection,
        user_id: Uuid,
        ban_id: Uuid,
        body: UserBanUpdate,
        authenticated: &Authenticated,
    ) -> Result<Self, ApiError> {
        authenticated.ensure_has_higher_privilege_than_user(conn, user_id)?;

        let before = user_bans::table
            .find(ban_id)
            .filter(user_bans::user_id.eq(user_id))
            .for_update()
            .select(Self::as_select())
            .first::<Self>(conn)?;

        if before.account_status == AccountStatus::Redacted {
            authenticated.ensure_has_permission(conn, Permission::UserRedact)?;
        }

        if body.reason.is_none() && body.staff_notes.is_none() {
            return Err(ApiError::BadRequest("No changes were provided!"));
        }

        let after = diesel::update(
            user_bans::table
                .find(ban_id)
                .filter(user_bans::user_id.eq(user_id)),
        )
        .set(body)
        .returning(Self::as_select())
        .get_result::<Self>(conn)?;

        AuditLogEntry::log_update(conn, Some(authenticated.user_id), &before, &after)?;
        Ok(after)
    }

    pub fn revoke(
        conn: &mut DbConnection,
        user_id: Uuid,
        ban_id: Uuid,
        authenticated: &Authenticated,
    ) -> Result<Self, ApiError> {
        authenticated.ensure_has_higher_privilege_than_user(conn, user_id)?;

        let ban_before = user_bans::table
            .find(ban_id)
            .filter(user_bans::user_id.eq(user_id))
            .select(Self::as_select())
            .first::<Self>(conn)?;

        if ban_before.account_status == AccountStatus::Redacted {
            authenticated.ensure_has_permission(conn, Permission::UserRedact)?;
        }

        if ban_before.ended_at.is_some() {
            return Err(ApiError::BadRequest(
                "This ban was already revoked or expired.",
            ));
        }

        let ended_at = Utc::now();
        let user_before = User::find(conn, ban_before.user_id)?;

        let user_after = diesel::update(
            users::table
                .find(ban_before.user_id)
                .filter(users::account_status.ne(AccountStatus::Deleted)),
        )
        .set(users::account_status.eq(users::preferred_account_status))
        .returning(User::as_select())
        .get_result::<User>(conn)?;

        let ban_after = diesel::update(user_bans::table.find(ban_before.id))
            .set(user_bans::ended_at.eq(ended_at))
            .returning(Self::as_select())
            .get_result::<Self>(conn)?;

        AuditLogEntry::log_update(conn, Some(authenticated.user_id), &ban_before, &ban_after)?;
        AuditLogEntry::log_update(conn, Some(authenticated.user_id), &user_before, &user_after)?;

        Ok(ban_after)
    }
}
