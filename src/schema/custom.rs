// this should be used to declare things like joins that Diesel cannot infer from fkeys

use crate::schema::{
    audit_logs, bounties, bounty_completed, clan_invites, clan_member_points, clans,
    clans_created_levels, clans_leaderboard, completed_packs, country_created_levels,
    country_leaderboard, last_gddl_update, level_custom_copies, level_notes, level_updates, levels,
    levels_created, merge_requests, min_placement_clans_records, pack_levels, pack_tiers, packs,
    packs_points, permissions, position_history, position_history_full_view, record_totals,
    records, role_permissions_full, roles, submission_daily_level_stats, submission_history,
    submission_totals, submissions, user_bans, user_leaderboard, users,
};

diesel::joinable!(role_permissions_full -> roles (role_id));
diesel::joinable!(role_permissions_full -> permissions (permission));
diesel::joinable!(user_leaderboard -> users (user_id));
diesel::joinable!(user_leaderboard -> levels (hardest));
diesel::joinable!(user_leaderboard -> clans (clan_id));
diesel::joinable!(country_leaderboard -> levels (hardest));
diesel::joinable!(clans_leaderboard -> levels (hardest));
diesel::joinable!(clans_leaderboard -> clans (clan_id));
diesel::joinable!(min_placement_clans_records -> clans (clan_id));
diesel::joinable!(country_created_levels -> levels (level_id));
diesel::joinable!(country_created_levels -> users (creator_id));
diesel::joinable!(clans_created_levels -> clans (clan_id));
diesel::joinable!(clans_created_levels -> levels (level_id));
diesel::joinable!(clans_created_levels -> users (creator_id));
diesel::joinable!(completed_packs -> users (user_id));
diesel::joinable!(completed_packs -> packs (pack_id));
diesel::joinable!(packs_points -> pack_tiers (tier));
diesel::joinable!(pack_levels -> packs_points (pack_id));
diesel::joinable!(clan_member_points -> clans (clan_id));
diesel::joinable!(clan_member_points -> users (submitted_by));
diesel::joinable!(record_totals -> levels (level_id));
diesel::joinable!(submission_totals -> levels (level_id));

// allows for direct joins that diesel doesn't auto generate because the fkey is composite

diesel::joinable!(position_history -> levels (affected_level));
diesel::joinable!(position_history_full_view -> levels (affected_level));
diesel::joinable!(clan_invites -> users (user_id));
diesel::joinable!(audit_logs -> users (actor_id));
diesel::joinable!(merge_requests -> users (primary_user));
diesel::joinable!(bounties -> levels (level_id));
diesel::joinable!(bounty_completed -> bounties (bounty_id));
diesel::joinable!(last_gddl_update -> levels (id));
diesel::joinable!(level_custom_copies -> levels (level_id));
diesel::joinable!(level_notes -> levels (level_id));
diesel::joinable!(level_updates -> levels (level_id));
diesel::joinable!(levels_created -> levels (level_id));
diesel::joinable!(pack_levels -> levels (level_id));
diesel::joinable!(pack_levels -> packs (pack_id));
diesel::joinable!(packs -> pack_tiers (tier));
diesel::joinable!(records -> levels (level_id));
diesel::joinable!(records -> submissions (submission_id));
diesel::joinable!(submission_daily_level_stats -> levels (level_id));
diesel::joinable!(submission_history -> submissions (submission_id));
diesel::joinable!(submissions -> levels (level_id));
diesel::joinable!(submissions -> users (submitted_by));
diesel::joinable!(user_bans -> users (created_by));
