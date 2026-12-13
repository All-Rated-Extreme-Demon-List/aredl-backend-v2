use std::collections::HashSet;

use crate::app_data::db::DbConnection;
use crate::audit::AuditLogEntry;
use crate::auth::Authenticated;
use crate::clans::{Clan, ClanInvite, ClanMember};
use crate::error_handler::ApiError;
use crate::schema::{clan_invites, clan_members, clans, users};
use crate::users::me::notifications::{Notification, NotificationType};
use crate::users::ExtendedBaseUser;
use chrono::{DateTime, Utc};
use diesel::pg::Pg;
use diesel::{delete, insert_into};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use diesel::prelude::*;
#[derive(Debug, Clone, Serialize, Deserialize, Insertable, Selectable, Queryable, ToSchema)]
#[diesel(table_name=clan_members, check_for_backend(Pg))]
pub struct ClanMemberAdd {
    /// Internal UUID of the clan to add the user to.
    pub clan_id: Uuid,
    /// Internal UUID of the user to add.
    pub user_id: Uuid,
}

#[derive(Debug, Clone, Serialize, Deserialize, Insertable, Selectable, Queryable, ToSchema)]
#[diesel(table_name=clan_members, check_for_backend(Pg))]
pub struct ClanMemberDelete {
    /// Internal UUID of the clan to remove the user from.
    pub clan_id: Uuid,
    /// Internal UUID of the user to remove.
    pub user_id: Uuid,
}

#[derive(Debug, Clone, Serialize, Deserialize, Insertable, Selectable, Queryable, ToSchema)]
#[diesel(table_name=clan_members, check_for_backend(Pg))]
pub struct ClanMemberUpdate {
    /// New Role of the user in the clan.
    pub role: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Insertable, Selectable, Queryable, ToSchema)]
#[diesel(table_name=clan_members, check_for_backend(Pg))]
pub struct ClanMemberInvite {
    /// Internal UUID of the user to invite
    pub user_id: Uuid,
}

#[derive(Debug, Serialize, Deserialize, Selectable, Insertable, Queryable, ToSchema)]
#[diesel(table_name=clan_invites, check_for_backend(Pg))]
pub struct ClanInviteCreate {
    /// Internal UUID of the clan to invite the user to.
    pub clan_id: Uuid,
    /// Internal UUID of the user to invite.
    pub user_id: Uuid,
    /// Internal UUID of the user who invited the user.
    pub invited_by: Uuid,
}

#[derive(Debug, Serialize, Deserialize, ToSchema, Queryable, Selectable)]
#[diesel(table_name=clan_members)]
pub struct ClanMemberMeta {
    /// Role of the user in the clan.
    pub role: i32,
    /// Timestamp of when the user joined the clan.
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Serialize, Deserialize, ToSchema, Queryable)]
pub struct ClanMemberResolved {
    #[serde(flatten)]
    pub user: ExtendedBaseUser,
    #[serde(flatten)]
    pub member: ClanMemberMeta,
}

impl ClanMember {
    pub fn find_all_clan_members(
        conn: &mut DbConnection,
        clan_id: Uuid,
    ) -> Result<Vec<ClanMemberResolved>, ApiError> {
        let members = clan_members::table
            .filter(clan_members::clan_id.eq(clan_id))
            .inner_join(users::table)
            .select((ExtendedBaseUser::as_select(), ClanMemberMeta::as_select()))
            .load::<ClanMemberResolved>(conn)?;
        Ok(members)
    }

    pub fn add_all(
        conn: &mut DbConnection,
        clan_id: Uuid,
        members: &[Uuid],
        authenticated: &Authenticated,
    ) -> Result<Vec<Uuid>, ApiError> {
        let result = conn.transaction(|connection| -> Result<Vec<Uuid>, ApiError> {
            let added = Self::add_members(clan_id, members, connection)?;
            for member in &added {
                AuditLogEntry::log_create(connection, Some(authenticated.user_id), member)?;
            }

            let members = clan_members::table
                .filter(clan_members::clan_id.eq(clan_id))
                .select(clan_members::user_id)
                .load::<Uuid>(connection)?;

            Ok(members)
        })?;

        Ok(result)
    }

    pub fn remove_all(
        conn: &mut DbConnection,
        clan_id: Uuid,
        members: &[Uuid],
        authenticated: &Authenticated,
    ) -> Result<Vec<Uuid>, ApiError> {
        let result = conn.transaction(|connection| -> Result<Vec<Uuid>, ApiError> {
            let removed = delete(clan_members::table)
                .filter(clan_members::clan_id.eq(clan_id))
                .filter(clan_members::user_id.eq_any(members))
                .returning(Self::as_select())
                .get_results::<Self>(connection)?;
            for member in &removed {
                AuditLogEntry::log_delete(connection, Some(authenticated.user_id), member)?;
            }

            let members = clan_members::table
                .filter(clan_members::clan_id.eq(clan_id))
                .select(clan_members::user_id)
                .load::<Uuid>(connection)?;

            Ok(members)
        })?;

        Ok(result)
    }

    pub(crate) fn remove_for_deleted_user(
        conn: &mut DbConnection,
        user_id: Uuid,
        actor_id: Uuid,
    ) -> Result<(), ApiError> {
        // removes the member from the clan before they are deleted
        // if they are the owner, transfer it to someone else; if they're the only person, delete the clan
        
        let clan_id = clans::table // (select through the clans table to lock the row)
            .filter(
                clans::id.eq_any(
                    clan_members::table
                        .filter(clan_members::user_id.eq(user_id))
                        .select(clan_members::clan_id),
                ),
            )
            .select(clans::id)
            .for_update()
            .first::<Uuid>(conn)
            .optional()?;


        let Some(clan_id) = clan_id else {
            return Ok(());
        };

        let removed = delete(clan_members::table)
            .filter(clan_members::clan_id.eq(clan_id))
            .filter(clan_members::user_id.eq(user_id))
            .returning(Self::as_select())
            .get_result::<Self>(conn)
            .optional()?;

        let Some(removed) = removed else {
            return Ok(());
        };

        AuditLogEntry::log_delete(conn, Some(actor_id), &removed)?;

        if removed.role != 2 {
            return Ok(());
        }

        let transfer_owner_to = clan_members::table
            .filter(clan_members::clan_id.eq(clan_id))
            .order_by((clan_members::role.desc(), clan_members::user_id.asc()))
            .select(Self::as_select())
            .for_update()
            .first::<Self>(conn)
            .optional()?;

        if let Some(transfer_owner_to) = transfer_owner_to {
            let new_owner = diesel::update(clan_members::table.find(transfer_owner_to.id))
                .set((
                    clan_members::role.eq(2),
                    clan_members::updated_at.eq(Utc::now()),
                ))
                .returning(Self::as_select())
                .get_result::<Self>(conn)?;
            AuditLogEntry::log_update(conn, Some(actor_id), &transfer_owner_to, &new_owner)?;
        } else {
            let deleted_clan = Clan::delete(conn, clan_id)?;
            AuditLogEntry::log_delete(conn, Some(actor_id), &deleted_clan)?;
        }
        Ok(())
    }

    pub fn set_all(
        conn: &mut DbConnection,
        clan_id: Uuid,
        members: Vec<Uuid>,
        authenticated: &Authenticated,
    ) -> Result<Vec<Uuid>, ApiError> {
        let result = conn.transaction(|connection| -> Result<Vec<Uuid>, ApiError> {
            let existing_members: Vec<ClanMember> = clan_members::table
                .filter(clan_members::clan_id.eq(clan_id))
                .select(ClanMember::as_select())
                .load(connection)?;

            let existing_user_ids: HashSet<Uuid> = existing_members
                .iter()
                .map(|member| member.user_id)
                .collect();
            let requested_user_ids: HashSet<Uuid> = members.iter().copied().collect();

            let users_to_remove: Vec<Uuid> = existing_user_ids
                .difference(&requested_user_ids)
                .copied()
                .collect();
            if !users_to_remove.is_empty() {
                let removed = delete(clan_members::table)
                    .filter(clan_members::clan_id.eq(clan_id))
                    .filter(clan_members::user_id.eq_any(&users_to_remove))
                    .returning(Self::as_select())
                    .get_results::<Self>(connection)?;
                for member in &removed {
                    AuditLogEntry::log_delete(connection, Some(authenticated.user_id), member)?;
                }
            }

            let users_to_add: Vec<Uuid> = requested_user_ids
                .difference(&existing_user_ids)
                .copied()
                .collect();
            if !users_to_add.is_empty() {
                let added = Self::add_members(clan_id, &users_to_add, connection)?;
                for member in &added {
                    AuditLogEntry::log_create(connection, Some(authenticated.user_id), member)?;
                }
            }

            Ok(members)
        })?;

        Ok(result)
    }

    pub fn edit_member_role(
        conn: &mut DbConnection,
        clan_id: Uuid,
        user_id: Uuid,
        member: &ClanMemberUpdate,
        authenticated: &Authenticated,
    ) -> Result<Self, ApiError> {
        conn.transaction(|conn| {
            let old_member = clan_members::table
                .filter(clan_members::clan_id.eq(clan_id))
                .filter(clan_members::user_id.eq(user_id))
                .select(Self::as_select())
                .first::<Self>(conn)?;
            if member.role == 2 {
                let owner = clan_members::table
                    .filter(clan_members::clan_id.eq(clan_id))
                    .filter(clan_members::role.eq(2))
                    .filter(clan_members::user_id.ne(user_id))
                    .select(Self::as_select())
                    .first::<Self>(conn)
                    .optional()?;
                if let Some(owner) = owner {
                    let demoted = diesel::update(clan_members::table.find(owner.id))
                        .set(clan_members::role.eq(1))
                        .returning(Self::as_select())
                        .get_result::<Self>(conn)?;
                    AuditLogEntry::log_update(conn, Some(authenticated.user_id), &owner, &demoted)?;
                }
            }

            let updated_member = diesel::update(clan_members::table)
                .filter(clan_members::clan_id.eq(clan_id))
                .filter(clan_members::user_id.eq(user_id))
                .set((
                    clan_members::role.eq(member.role),
                    clan_members::updated_at.eq(chrono::Utc::now()),
                ))
                .returning(Self::as_select())
                .get_result(conn)?;

            AuditLogEntry::log_update(
                conn,
                Some(authenticated.user_id),
                &old_member,
                &updated_member,
            )?;
            Ok(updated_member)
        })
    }

    fn add_members(
        clan_id: Uuid,
        members: &[Uuid],
        connection: &mut DbConnection,
    ) -> Result<Vec<Self>, ApiError> {
        let added = insert_into(clan_members::table)
            .values(
                members
                    .iter()
                    .map(|member| {
                        (
                            clan_members::clan_id.eq(clan_id),
                            clan_members::user_id.eq(member),
                        )
                    })
                    .collect::<Vec<_>>(),
            )
            .returning(Self::as_select())
            .get_results(connection)?;
        Ok(added)
    }
}

impl ClanInvite {
    pub fn create(
        conn: &mut DbConnection,
        invite: ClanInviteCreate,
    ) -> Result<ClanInvite, ApiError> {
        let user_in_clan = clan_members::table
            .filter(clan_members::user_id.eq(invite.user_id))
            .select(clan_members::user_id)
            .first::<Uuid>(conn)
            .optional()?;
        if user_in_clan.is_some() {
            return Err(ApiError::Conflict("This user is already in a clan"));
        }

        let invited_by = users::table
            .filter(users::id.eq(invite.invited_by))
            .select(users::global_name)
            .first::<String>(conn)?;

        let clan = clans::table
            .filter(clans::id.eq(invite.clan_id))
            .first::<Clan>(conn)?;

        let result = conn.transaction::<_, ApiError, _>(|connection| {
            let invite = insert_into(clan_invites::table)
                .values(invite)
                .returning(ClanInvite::as_select())
                .get_result(connection)?;

            let content = format!("{} invited you to join {}", invited_by, clan.global_name);
            Notification::create(connection, invite.user_id, content, NotificationType::Info)?;

            Ok(invite)
        })?;

        Ok(result)
    }
}
