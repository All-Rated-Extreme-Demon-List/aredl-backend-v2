use crate::{
    app_data::db::DbConnection,
    audit::{AuditEntityType, Auditable},
    auth::Authenticated,
    error_handler::ApiError,
    list::List,
    page_helper::{PageQuery, Paginated},
    schema::{shifts, users},
    users::ExtendedBaseUser,
};
use chrono::{DateTime, Datelike as _, NaiveDate, Timelike as _, Utc, Weekday as ChronoWeekday};
use diesel::{pg::Pg, AsChangeset, Identifiable, Queryable};
use diesel_derive_enum::DbEnum;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use diesel::prelude::*;
#[derive(Debug, Serialize, Deserialize, ToSchema, DbEnum, Clone, PartialEq)]
#[ExistingTypePath = "crate::schema::sql_types::ShiftStatus"]
#[DbValueStyle = "PascalCase"]
pub enum ShiftStatus {
    Running,
    Completed,
    Expired,
    Excused,
}

#[derive(Debug, Serialize, Deserialize, ToSchema, DbEnum, Clone, PartialEq)]
#[ExistingTypePath = "crate::schema::sql_types::Weekday"]
#[DbValueStyle = "PascalCase"]
pub enum Weekday {
    Monday,
    Tuesday,
    Wednesday,
    Thursday,
    Friday,
    Saturday,
    Sunday,
}

impl From<NaiveDate> for Weekday {
    fn from(date: NaiveDate) -> Self {
        match date.weekday() {
            ChronoWeekday::Mon => Weekday::Monday,
            ChronoWeekday::Tue => Weekday::Tuesday,
            ChronoWeekday::Wed => Weekday::Wednesday,
            ChronoWeekday::Thu => Weekday::Thursday,
            ChronoWeekday::Fri => Weekday::Friday,
            ChronoWeekday::Sat => Weekday::Saturday,
            ChronoWeekday::Sun => Weekday::Sunday,
        }
    }
}

impl Weekday {
    pub fn prev(&self) -> Self {
        match self {
            Weekday::Monday => Weekday::Sunday,
            Weekday::Tuesday => Weekday::Monday,
            Weekday::Wednesday => Weekday::Tuesday,
            Weekday::Thursday => Weekday::Wednesday,
            Weekday::Friday => Weekday::Thursday,
            Weekday::Saturday => Weekday::Friday,
            Weekday::Sunday => Weekday::Saturday,
        }
    }

    pub fn next(&self) -> Self {
        match self {
            Weekday::Monday => Weekday::Tuesday,
            Weekday::Tuesday => Weekday::Wednesday,
            Weekday::Wednesday => Weekday::Thursday,
            Weekday::Thursday => Weekday::Friday,
            Weekday::Friday => Weekday::Saturday,
            Weekday::Saturday => Weekday::Sunday,
            Weekday::Sunday => Weekday::Monday,
        }
    }
}

#[derive(
    Serialize, Deserialize, Debug, Selectable, Clone, Queryable, Identifiable, AsChangeset, ToSchema,
)]
#[diesel(table_name = shifts)]
pub struct Shift {
    /// Internal UUID of the shift.
    pub id: Uuid,
    /// UUID of the user this shift is assigned to.
    pub user_id: Uuid,
    /// The list this shift is for. Only reviews on this list count towards it.
    pub list_id: List,
    /// The target number of submissions to review for this shift.
    pub target_count: i32,
    /// The number of submissions that have been reviewed for this shift.
    pub completed_count: i32,
    /// The start time of the shift.
    pub start_at: DateTime<Utc>,
    /// The end time of the shift.
    pub end_at: DateTime<Utc>,
    /// The current status of the shift.
    pub status: ShiftStatus,
    /// Timestamp of when the shift was created.
    pub created_at: DateTime<Utc>,
    /// Timestamp of when the shift was last updated.
    pub updated_at: DateTime<Utc>,
}

#[derive(Serialize, Deserialize, Debug, ToSchema)]
pub struct ResolvedShift {
    /// Internal UUID of the shift.
    pub id: Uuid,
    /// User this shift is assigned to.
    pub user: ExtendedBaseUser,
    /// The list this shift is for. Only reviews on this list count towards it.
    pub list_id: List,
    /// The target number of submissions to review for this shift.
    pub target_count: i32,
    /// The number of submissions that have been reviewed for this shift.
    pub completed_count: i32,
    /// The start time of the shift.
    pub start_at: DateTime<Utc>,
    /// The end time of the shift.
    pub end_at: DateTime<Utc>,
    /// The current status of the shift.
    pub status: ShiftStatus,
    /// Timestamp of when the shift was created.
    pub created_at: DateTime<Utc>,
    /// Timestamp of when the shift was last updated.
    pub updated_at: DateTime<Utc>,
}

#[derive(Deserialize, Debug, ToSchema)]
pub struct ShiftFilterQuery {
    pub user_id: Option<Uuid>,
    pub list_id: Option<List>,
    pub status: Option<ShiftStatus>,
}

#[derive(Serialize, Deserialize, Debug, ToSchema)]
pub struct ShiftPage {
    /// Resolved shifts for this page
    pub data: Vec<ResolvedShift>,
}

#[derive(Deserialize, ToSchema, AsChangeset, Debug)]
#[diesel(table_name = shifts)]
pub struct ShiftPatch {
    /// UUID of the user this shift is assigned to.
    pub user_id: Option<Uuid>,
    /// The list this shift is for.
    pub list_id: Option<List>,
    /// The current status of the shift.
    pub status: Option<ShiftStatus>,
    /// The number of submissions that have been reviewed for this shift.
    pub completed_count: Option<i32>,
}

#[derive(Insertable, Serialize, Clone, ToSchema)]
#[diesel(table_name = shifts)]
pub struct ShiftInsert {
    /// UUID of the user this shift is assigned to.
    pub user_id: Uuid,
    /// The list this shift is for.
    pub list_id: List,
    /// The target number of submissions to review for this shift.
    pub target_count: i32,
    /// The start time of the shift.
    pub start_at: DateTime<Utc>,
    /// The end time of the shift.
    pub end_at: DateTime<Utc>,
}

#[derive(Serialize, Deserialize, Debug, ToSchema)]
pub struct ShiftCreate {
    /// UUID of the user this shift is assigned to.
    pub user_id: Option<Uuid>,
    /// The list this shift is for. Only reviews on this list count towards it.
    pub list_id: List,
    /// The target number of submissions to review for this shift.
    pub target_count: i32,
    /// How long this shift should last, in hours.
    pub length: i32,
}

impl Shift {
    pub fn find_for_update(conn: &mut DbConnection, id: Uuid) -> Result<Self, ApiError> {
        Ok(shifts::table
            .find(id)
            .for_update()
            .select(Self::as_select())
            .first(conn)?)
    }

    pub fn create(
        conn: &mut DbConnection,
        new_shift: &ShiftCreate,
        authenticated: &Authenticated,
    ) -> Result<Self, ApiError> {
        let mut end_at = Utc::now().with_second(0).expect("Constant should not fail")
            + chrono::Duration::hours(new_shift.length.into());
        if end_at.minute() != 0 {
            end_at = end_at.with_minute(0).expect("Constant should not fail")
                + chrono::Duration::hours(1);
        }

        let created = diesel::insert_into(shifts::table)
            .values((
                shifts::user_id.eq(new_shift.user_id.unwrap_or(authenticated.user_id)),
                shifts::list_id.eq(new_shift.list_id),
                shifts::target_count.eq(new_shift.target_count),
                shifts::start_at.eq(Utc::now()),
                shifts::end_at.eq(end_at),
            ))
            .returning(Self::as_select())
            .get_result::<Shift>(conn)?;
        Ok(created)
    }

    pub fn patch(conn: &mut DbConnection, id: Uuid, patch: &ShiftPatch) -> Result<Self, ApiError> {
        let updated = diesel::update(shifts::table.filter(shifts::id.eq(id)))
            .set(patch)
            .returning(Self::as_select())
            .get_result::<Shift>(conn)?;
        Ok(updated)
    }

    pub fn delete(conn: &mut DbConnection, id: Uuid) -> Result<Self, ApiError> {
        let deleted = diesel::delete(shifts::table.filter(shifts::id.eq(id)))
            .returning(Self::as_select())
            .get_result::<Shift>(conn)?;
        Ok(deleted)
    }
}

impl Auditable for Shift {
    const ENTITY_TYPE: AuditEntityType = AuditEntityType::Shift;

    fn entity_id(&self) -> Uuid {
        self.id
    }

    fn parent_entity_id(&self) -> Option<Uuid> {
        Some(self.user_id)
    }

    fn entity_display(&self, _conn: &mut DbConnection) -> Result<String, ApiError> {
        Ok(self.start_at.to_rfc3339())
    }

    fn parent_display(&self, conn: &mut DbConnection) -> Result<Option<String>, ApiError> {
        Ok(Some(
            users::table
                .find(self.user_id)
                .select(users::global_name)
                .first(conn)?,
        ))
    }
}

impl From<(Shift, ExtendedBaseUser)> for ResolvedShift {
    fn from(shift_row: (Shift, ExtendedBaseUser)) -> Self {
        let (shift, user) = shift_row;
        Self {
            id: shift.id,
            user,
            list_id: shift.list_id,
            target_count: shift.target_count,
            completed_count: shift.completed_count,
            start_at: shift.start_at,
            end_at: shift.end_at,
            status: shift.status,
            created_at: shift.created_at,
            updated_at: shift.updated_at,
        }
    }
}

impl ShiftPage {
    pub fn find_me<const D: i64>(
        conn: &mut DbConnection,
        page_query: PageQuery<D>,
        user_id: Uuid,
    ) -> Result<Paginated<ShiftPage>, ApiError> {
        let total = shifts::table
            .filter(shifts::user_id.eq(user_id))
            .count()
            .get_result::<i64>(conn)?;

        let data = shifts::table
            .inner_join(users::table)
            .filter(shifts::user_id.eq(user_id))
            .order(shifts::start_at.desc())
            .limit(page_query.per_page())
            .offset(page_query.offset())
            .select((Shift::as_select(), ExtendedBaseUser::as_select()))
            .load::<(Shift, ExtendedBaseUser)>(conn)?
            .into_iter()
            .map(ResolvedShift::from)
            .collect();

        Ok(Paginated::from_data(page_query, total, ShiftPage { data }))
    }

    pub fn find_all<const D: i64>(
        conn: &mut DbConnection,
        page_query: PageQuery<D>,
        options: &ShiftFilterQuery,
    ) -> Result<Paginated<ShiftPage>, ApiError> {
        let build_filtered = || {
            let mut q = shifts::table.into_boxed::<Pg>();
            if let Some(user_id) = options.user_id {
                q = q.filter(shifts::user_id.eq(user_id));
            }
            if let Some(list_id) = options.list_id {
                q = q.filter(shifts::list_id.eq(list_id));
            }
            if let Some(status) = options.status.clone() {
                q = q.filter(shifts::status.eq(status));
            }
            q
        };

        let total_count: i64 = build_filtered().count().get_result(conn)?;

        let data: Vec<ResolvedShift> = build_filtered()
            .inner_join(users::table)
            .order(shifts::start_at.desc())
            .limit(page_query.per_page())
            .offset(page_query.offset())
            .select((Shift::as_select(), ExtendedBaseUser::as_select()))
            .load::<(Shift, ExtendedBaseUser)>(conn)?
            .into_iter()
            .map(ResolvedShift::from)
            .collect();

        Ok(Paginated::from_data(
            page_query,
            total_count,
            ShiftPage { data },
        ))
    }
}
