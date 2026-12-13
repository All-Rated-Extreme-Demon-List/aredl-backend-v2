use crate::app_data::db::DbConnection;
use crate::auth::Authenticated;
use crate::list::levels::ExtendedBaseLevel;
use crate::list::statistics::submissions::daily::routes::LeaderboardQuery;
use crate::list::List;
use crate::page_helper::{PageQuery, Paginated};
use crate::roles::ReviewerVisibility;
use crate::{
    error_handler::ApiError,
    schema::{
        levels, submission_daily_level_stats, submission_daily_reviewer_stats,
        submission_daily_total_stats, users,
    },
    users::{BaseUser, ExtendedBaseUser},
};
use chrono::NaiveDate;
use diesel::pg::Pg;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use utoipa::ToSchema;
use uuid::Uuid;

use diesel::prelude::*;
#[derive(Serialize, Deserialize, Queryable, Selectable, Debug, ToSchema, Clone)]
#[diesel(table_name = submission_daily_total_stats, check_for_backend(Pg))]
pub struct TotalDailyStats {
    pub day: NaiveDate,
    pub submitted: i64,
    pub accepted: i64,
    pub denied: i64,
    pub under_consideration: i64,
    pub reviewed: i64,
    pub reviewed_via_queue: i64,
    pub reviewed_outside_queue: i64,
}

#[derive(Serialize, Deserialize, Queryable, Selectable, Debug, ToSchema, Clone)]
#[diesel(table_name = submission_daily_reviewer_stats, check_for_backend(Pg))]
pub struct ReviewerDailyStats {
    pub day: NaiveDate,
    pub reviewer_id: Uuid,
    pub accepted: i64,
    pub denied: i64,
    pub under_consideration: i64,
    pub reviewed: i64,
    pub reviewed_via_queue: i64,
    pub reviewed_outside_queue: i64,
}

#[derive(Serialize, Deserialize, Queryable, Selectable, Debug, ToSchema, Clone)]
#[diesel(table_name = submission_daily_level_stats, check_for_backend(Pg))]
pub struct LevelDailyStats {
    pub day: NaiveDate,
    pub level_id: Uuid,
    pub submitted: i64,
    pub accepted: i64,
    pub denied: i64,
    pub under_consideration: i64,
    pub reviewed: i64,
    pub reviewed_via_queue: i64,
    pub reviewed_outside_queue: i64,
}

#[derive(Serialize, Deserialize, ToSchema)]
pub struct ResolvedLeaderboardRow {
    /// The reviewer for this leaderboard row.
    pub reviewer: ExtendedBaseUser,
    /// How many submissions this reviewer has accepted on this time period
    pub accepted: i64,
    /// How many submissions this reviewer has denied on this time period
    pub denied: i64,
    /// How many submissions this reviewer has put under consideration on this time period
    pub under_consideration: i64,
    /// How many total submissions this reviewer has reviewed on this time period (accepted + denied + under consideration)
    pub reviewed: i64,
    /// How many total submissions this reviewer reviewed through the queue claim system
    pub reviewed_via_queue: i64,
    /// How many total submissions this reviewer reviewed directly (so outside the queue claim system)
    pub reviewed_outside_queue: i64,
}

#[derive(Default, Serialize, Deserialize, ToSchema)]
pub struct ResolvedDailyStats {
    /// The date for which these stats apply (YYYY-MM-DD, based on UTC).
    pub date: NaiveDate,
    #[serde(skip_serializing_if = "Option::is_none")]
    /// If some, the reviewer for whom these stats apply.
    pub reviewer: Option<BaseUser>,
    #[serde(skip_serializing_if = "Option::is_none")]
    /// If some, the level for which these stats apply.
    pub level: Option<ExtendedBaseLevel>,
    #[serde(skip_serializing_if = "Option::is_none")]
    /// The number of newly submitted submissions on this day
    pub submitted: Option<i64>,
    /// The number of submissions that were accepted on this day
    pub accepted: i64,
    /// The number of submissions that were denied on this day
    pub denied: i64,
    /// The number of submissions that were put under consideration on this day
    pub under_consideration: i64,
    /// The total number of reviewed submissions on this day (accepted + denied + under consideration)
    pub reviewed: i64,
    /// How many total submissions this reviewer reviewed through the queue claim system
    pub reviewed_via_queue: i64,
    /// How many total submissions this reviewer reviewed directly (so outside the queue claim system)
    pub reviewed_outside_queue: i64,
}

#[derive(Serialize, Deserialize, ToSchema)]
pub struct DailyStatsPage {
    /// Daily submission statistics for this page
    pub data: Vec<ResolvedDailyStats>,
}

impl From<TotalDailyStats> for ResolvedDailyStats {
    fn from(stats: TotalDailyStats) -> Self {
        Self {
            date: stats.day,
            reviewer: None,
            level: None,
            submitted: Some(stats.submitted),
            accepted: stats.accepted,
            denied: stats.denied,
            under_consideration: stats.under_consideration,
            reviewed: stats.reviewed,
            reviewed_via_queue: stats.reviewed_via_queue,
            reviewed_outside_queue: stats.reviewed_outside_queue,
        }
    }
}

impl From<(ReviewerDailyStats, BaseUser)> for ResolvedDailyStats {
    fn from((stats, user): (ReviewerDailyStats, BaseUser)) -> Self {
        Self {
            date: stats.day,
            reviewer: Some(user),
            level: None,
            submitted: None,
            accepted: stats.accepted,
            denied: stats.denied,
            under_consideration: stats.under_consideration,
            reviewed: stats.reviewed,
            reviewed_via_queue: stats.reviewed_via_queue,
            reviewed_outside_queue: stats.reviewed_outside_queue,
        }
    }
}

impl From<(LevelDailyStats, ExtendedBaseLevel)> for ResolvedDailyStats {
    fn from((stats, level): (LevelDailyStats, ExtendedBaseLevel)) -> Self {
        Self {
            date: stats.day,
            reviewer: None,
            level: Some(level),
            submitted: Some(stats.submitted),
            accepted: stats.accepted,
            denied: stats.denied,
            under_consideration: stats.under_consideration,
            reviewed: stats.reviewed,
            reviewed_via_queue: stats.reviewed_via_queue,
            reviewed_outside_queue: stats.reviewed_outside_queue,
        }
    }
}

impl ResolvedDailyStats {
    pub fn rebuild(conn: &mut DbConnection, list: List) -> Result<(), ApiError> {
        diesel::sql_query("SELECT public.rebuild_submission_daily_stats($1)")
            .bind::<diesel::sql_types::SmallInt, _>(list)
            .execute(conn)?;
        Ok(())
    }
}

impl DailyStatsPage {
    pub fn find<const D: i64, const M: i64>(
        conn: &mut DbConnection,
        list: List,
        page_query: PageQuery<D, M>,
        reviewer_id: Option<Uuid>,
        level_id: Option<Uuid>,
        authenticated: &Authenticated,
    ) -> Result<Paginated<Self>, ApiError> {
        match (reviewer_id, level_id) {
            (Some(_), Some(_)) => Err(ApiError::BadRequest(
                "You can not filter by both reviewer and level at the same time",
            )),
            (Some(reviewer_filter), None) => {
                let visibility = ReviewerVisibility::new(conn, authenticated)?;

                if !visibility.can_see_stats(reviewer_filter, false) {
                    return Ok(Paginated::from_data(
                        page_query,
                        0,
                        Self { data: Vec::new() },
                    ));
                }

                let build_filtered_query = || {
                    submission_daily_reviewer_stats::table
                        .filter(submission_daily_reviewer_stats::list_id.eq(list))
                        .inner_join(users::table)
                        .filter(submission_daily_reviewer_stats::reviewer_id.eq(reviewer_filter))
                        .into_boxed::<Pg>()
                };

                let count: i64 = build_filtered_query().count().get_result(conn)?;

                let data: Vec<ResolvedDailyStats> = build_filtered_query()
                    .select((ReviewerDailyStats::as_select(), BaseUser::as_select()))
                    .order(submission_daily_reviewer_stats::day.desc())
                    .limit(page_query.per_page())
                    .offset(page_query.offset())
                    .load::<(ReviewerDailyStats, BaseUser)>(conn)?
                    .into_iter()
                    .map(ResolvedDailyStats::from)
                    .collect();

                Ok(Paginated::from_data(page_query, count, Self { data }))
            }
            (None, Some(level_filter)) => {
                let build_filtered_query = || {
                    submission_daily_level_stats::table
                        .filter(submission_daily_level_stats::list_id.eq(list))
                        .inner_join(levels::table)
                        .filter(submission_daily_level_stats::level_id.eq(level_filter))
                        .into_boxed::<Pg>()
                };

                let count: i64 = build_filtered_query().count().get_result(conn)?;

                let data: Vec<ResolvedDailyStats> = build_filtered_query()
                    .select((LevelDailyStats::as_select(), ExtendedBaseLevel::as_select()))
                    .order(submission_daily_level_stats::day.desc())
                    .limit(page_query.per_page())
                    .offset(page_query.offset())
                    .load::<(LevelDailyStats, ExtendedBaseLevel)>(conn)?
                    .into_iter()
                    .map(ResolvedDailyStats::from)
                    .collect();

                Ok(Paginated::from_data(page_query, count, Self { data }))
            }
            (None, None) => {
                let count: i64 = submission_daily_total_stats::table
                    .filter(submission_daily_total_stats::list_id.eq(list))
                    .count()
                    .get_result(conn)?;

                let data: Vec<ResolvedDailyStats> = submission_daily_total_stats::table
                    .filter(submission_daily_total_stats::list_id.eq(list))
                    .select(TotalDailyStats::as_select())
                    .order(submission_daily_total_stats::day.desc())
                    .limit(page_query.per_page())
                    .offset(page_query.offset())
                    .load(conn)?
                    .into_iter()
                    .map(ResolvedDailyStats::from)
                    .collect();

                Ok(Paginated::from_data(page_query, count, Self { data }))
            }
        }
    }
}

pub fn stats_mod_leaderboard(
    conn: &mut DbConnection,
    list: List,
    options: &LeaderboardQuery,
    authenticated: &Authenticated,
) -> Result<Vec<ResolvedLeaderboardRow>, ApiError> {
    let visibility = ReviewerVisibility::new(conn, authenticated)?;

    let mut query = submission_daily_reviewer_stats::table
        .filter(submission_daily_reviewer_stats::list_id.eq(list))
        .inner_join(users::table)
        .select((
            ReviewerDailyStats::as_select(),
            ExtendedBaseUser::as_select(),
        ))
        .filter(submission_daily_reviewer_stats::reviewed.gt(0))
        .into_boxed::<Pg>();

    if let Some(date) = options.since {
        query = query.filter(submission_daily_reviewer_stats::day.ge(date));
    }

    if let Some(date) = options.until {
        query = query.filter(submission_daily_reviewer_stats::day.le(date));
    }

    if let Some(reviewer_id) = options.reviewer_id {
        query = query.filter(submission_daily_reviewer_stats::reviewer_id.eq(reviewer_id));
    }

    if !visibility.can_see_other_stats {
        query =
            query.filter(submission_daily_reviewer_stats::reviewer_id.eq(authenticated.user_id));
    }

    let all_rows: Vec<(ReviewerDailyStats, ExtendedBaseUser)> = query.load(conn)?;

    let rows = all_rows.into_iter().filter(|(_, user)| {
        if options.only_active.unwrap_or(false) && !visibility.is_reviewer(user.id) {
            return false;
        }

        visibility.can_see_stats(user.id, !options.include_hidden_reviewers.unwrap_or(false))
    });

    let acc: HashMap<Uuid, ResolvedLeaderboardRow> =
        rows.into_iter()
            .fold(HashMap::new(), |mut map, (stats, user)| {
                map.entry(user.id)
                    .and_modify(|row| {
                        row.accepted += stats.accepted;
                        row.denied += stats.denied;
                        row.under_consideration += stats.under_consideration;
                        row.reviewed += stats.reviewed;
                        row.reviewed_via_queue += stats.reviewed_via_queue;
                        row.reviewed_outside_queue += stats.reviewed_outside_queue;
                    })
                    .or_insert_with(|| ResolvedLeaderboardRow {
                        reviewer: user,
                        accepted: stats.accepted,
                        denied: stats.denied,
                        under_consideration: stats.under_consideration,
                        reviewed: stats.reviewed,
                        reviewed_via_queue: stats.reviewed_via_queue,
                        reviewed_outside_queue: stats.reviewed_outside_queue,
                    });
                map
            });

    let mut leaderboard = acc.into_values().collect::<Vec<_>>();
    leaderboard.sort_unstable_by_key(|b| std::cmp::Reverse(b.reviewed));

    Ok(leaderboard)
}
