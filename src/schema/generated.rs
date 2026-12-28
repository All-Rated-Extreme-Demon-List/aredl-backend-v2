// @generated automatically by Diesel CLI.

pub mod public {
    pub mod sql_types {
        #[derive(diesel::query_builder::QueryId, diesel::sql_types::SqlType)]
        #[diesel(postgres_type(name = "audit_action"))]
        #[diesel(enum_type)]
        pub struct AuditAction;

        #[derive(diesel::query_builder::QueryId, diesel::sql_types::SqlType)]
        #[diesel(postgres_type(name = "audit_entity_type"))]
        #[diesel(enum_type)]
        pub struct AuditEntityType;

        #[derive(diesel::query_builder::QueryId, diesel::sql_types::SqlType)]
        #[diesel(postgres_type(name = "bounty_difficulty"))]
        #[diesel(enum_type)]
        pub struct BountyDifficulty;

        #[derive(diesel::query_builder::QueryId, diesel::sql_types::SqlType)]
        #[diesel(postgres_type(name = "bounty_type"))]
        #[diesel(enum_type)]
        pub struct BountyType;

        #[derive(diesel::query_builder::QueryId, diesel::sql_types::SqlType)]
        #[diesel(postgres_type(name = "clan_notifications"))]
        #[diesel(enum_type)]
        pub struct ClanNotifications;

        #[derive(diesel::query_builder::QueryId, diesel::sql_types::SqlType)]
        #[diesel(postgres_type(name = "custom_id_status"))]
        #[diesel(enum_type)]
        pub struct CustomIdStatus;

        #[derive(diesel::query_builder::QueryId, diesel::sql_types::SqlType)]
        #[diesel(postgres_type(name = "custom_id_type"))]
        #[diesel(enum_type)]
        pub struct CustomIdType;

        #[derive(diesel::query_builder::QueryId, diesel::sql_types::SqlType)]
        #[diesel(postgres_type(name = "level_notes_type"))]
        #[diesel(enum_type)]
        pub struct LevelNotesType;

        #[derive(diesel::query_builder::QueryId, diesel::sql_types::SqlType)]
        #[diesel(postgres_type(name = "level_status"))]
        #[diesel(enum_type)]
        pub struct LevelStatus;

        #[derive(diesel::query_builder::QueryId, diesel::sql_types::SqlType)]
        #[diesel(postgres_type(name = "level_update_type"))]
        #[diesel(enum_type)]
        pub struct LevelUpdateType;

        #[derive(diesel::query_builder::QueryId, diesel::sql_types::SqlType)]
        #[diesel(postgres_type(name = "notification_type"))]
        #[diesel(enum_type)]
        pub struct NotificationType;

        #[derive(diesel::query_builder::QueryId, diesel::sql_types::SqlType)]
        #[diesel(postgres_type(name = "oauth_provider"))]
        #[diesel(enum_type)]
        pub struct OauthProvider;

        #[derive(diesel::query_builder::QueryId, diesel::sql_types::SqlType)]
        #[diesel(postgres_type(name = "shift_status"))]
        #[diesel(enum_type)]
        pub struct ShiftStatus;

        #[derive(diesel::query_builder::QueryId, diesel::sql_types::SqlType)]
        #[diesel(postgres_type(name = "submission_status"))]
        #[diesel(enum_type)]
        pub struct SubmissionStatus;

        #[derive(diesel::query_builder::QueryId, diesel::sql_types::SqlType)]
        #[diesel(postgres_type(name = "tag_category"))]
        #[diesel(enum_type)]
        pub struct TagCategory;

        #[derive(diesel::query_builder::QueryId, diesel::sql_types::SqlType)]
        #[diesel(postgres_type(name = "weekday"))]
        #[diesel(enum_type)]
        pub struct Weekday;
    }

    pub mod rust_types {
        #[derive(Clone, Copy, Debug, Eq, PartialEq, diesel::types::Enum)]
        #[diesel(sql_type = super::sql_types::AuditAction)]
        pub enum AuditAction {
            #[diesel(rename = "Create")]
            Create,
            #[diesel(rename = "Update")]
            Update,
            #[diesel(rename = "Delete")]
            Delete,
        }

        #[derive(Clone, Copy, Debug, Eq, PartialEq, diesel::types::Enum)]
        #[diesel(sql_type = super::sql_types::AuditEntityType)]
        pub enum AuditEntityType {
            #[diesel(rename = "User")]
            User,
            #[diesel(rename = "Level")]
            Level,
            #[diesel(rename = "Record")]
            Record,
            #[diesel(rename = "Pack")]
            Pack,
            #[diesel(rename = "Role")]
            Role,
            #[diesel(rename = "Permission")]
            Permission,
            #[diesel(rename = "Bounty")]
            Bounty,
            #[diesel(rename = "LevelCustomCopy")]
            LevelCustomCopy,
            #[diesel(rename = "SubmissionStatus")]
            SubmissionStatus,
            #[diesel(rename = "Clan")]
            Clan,
            #[diesel(rename = "Shift")]
            Shift,
            #[diesel(rename = "LevelCreator")]
            LevelCreator,
            #[diesel(rename = "LevelNote")]
            LevelNote,
            #[diesel(rename = "LevelUpdate")]
            LevelUpdate,
            #[diesel(rename = "PackTier")]
            PackTier,
            #[diesel(rename = "RoleUser")]
            RoleUser,
            #[diesel(rename = "ClanMember")]
            ClanMember,
            #[diesel(rename = "Tag")]
            Tag,
            #[diesel(rename = "LevelTag")]
            LevelTag,
            #[diesel(rename = "UserBan")]
            UserBan,
            #[diesel(rename = "SubmissionSettings")]
            SubmissionSettings,
        }

        #[derive(Clone, Copy, Debug, Eq, PartialEq, diesel::types::Enum)]
        #[diesel(sql_type = super::sql_types::BountyDifficulty)]
        pub enum BountyDifficulty {
            #[diesel(rename = "Easy")]
            Easy,
            #[diesel(rename = "Medium")]
            Medium,
            #[diesel(rename = "Hard")]
            Hard,
        }

        #[derive(Clone, Copy, Debug, Eq, PartialEq, diesel::types::Enum)]
        #[diesel(sql_type = super::sql_types::BountyType)]
        pub enum BountyType {
            #[diesel(rename = "Bounty")]
            Bounty,
            #[diesel(rename = "Weekly")]
            Weekly,
            #[diesel(rename = "Monthly")]
            Monthly,
            #[diesel(rename = "Event")]
            Event,
        }

        #[derive(Clone, Copy, Debug, Eq, PartialEq, diesel::types::Enum)]
        #[diesel(sql_type = super::sql_types::ClanNotifications)]
        pub enum ClanNotifications {
            #[diesel(rename = "None")]
            None,
            #[diesel(rename = "NewOnly")]
            NewOnly,
            #[diesel(rename = "All")]
            All,
        }

        #[derive(Clone, Copy, Debug, Eq, PartialEq, diesel::types::Enum)]
        #[diesel(sql_type = super::sql_types::CustomIdStatus)]
        pub enum CustomIdStatus {
            #[diesel(rename = "Allowed")]
            Allowed,
            #[diesel(rename = "Banned")]
            Banned,
        }

        #[derive(Clone, Copy, Debug, Eq, PartialEq, diesel::types::Enum)]
        #[diesel(sql_type = super::sql_types::CustomIdType)]
        pub enum CustomIdType {
            #[diesel(rename = "BugFix")]
            BugFix,
            #[diesel(rename = "GlobedCopy")]
            GlobedCopy,
            #[diesel(rename = "Ldm")]
            Ldm,
            #[diesel(rename = "Other")]
            Other,
            #[diesel(rename = "StartPos")]
            StartPos,
        }

        #[derive(Clone, Copy, Debug, Eq, PartialEq, diesel::types::Enum)]
        #[diesel(sql_type = super::sql_types::LevelNotesType)]
        pub enum LevelNotesType {
            #[diesel(rename = "ReviewerNotes")]
            ReviewerNotes,
            #[diesel(rename = "PublicNotes")]
            PublicNotes,
            #[diesel(rename = "Other")]
            Other,
        }

        #[derive(Clone, Copy, Debug, Eq, PartialEq, diesel::types::Enum)]
        #[diesel(sql_type = super::sql_types::LevelStatus)]
        pub enum LevelStatus {
            #[diesel(rename = "Pending")]
            Pending,
            #[diesel(rename = "MainList")]
            MainList,
            #[diesel(rename = "Legacy")]
            Legacy,
            #[diesel(rename = "Removed")]
            Removed,
        }

        #[derive(Clone, Copy, Debug, Eq, PartialEq, diesel::types::Enum)]
        #[diesel(sql_type = super::sql_types::LevelUpdateType)]
        pub enum LevelUpdateType {
            #[diesel(rename = "Buff")]
            Buff,
            #[diesel(rename = "Nerf")]
            Nerf,
            #[diesel(rename = "Balance")]
            Balance,
            #[diesel(rename = "BugFix")]
            BugFix,
            #[diesel(rename = "Other")]
            Other,
        }

        #[derive(Clone, Copy, Debug, Eq, PartialEq, diesel::types::Enum)]
        #[diesel(sql_type = super::sql_types::NotificationType)]
        pub enum NotificationType {
            #[diesel(rename = "Info")]
            Info,
            #[diesel(rename = "Success")]
            Success,
            #[diesel(rename = "Failure")]
            Failure,
        }

        #[derive(Clone, Copy, Debug, Eq, PartialEq, diesel::types::Enum)]
        #[diesel(sql_type = super::sql_types::OauthProvider)]
        pub enum OauthProvider {
            #[diesel(rename = "Discord")]
            Discord,
            #[diesel(rename = "Patreon")]
            Patreon,
            #[diesel(rename = "Google")]
            Google,
            #[diesel(rename = "Twitch")]
            Twitch,
        }

        #[derive(Clone, Copy, Debug, Eq, PartialEq, diesel::types::Enum)]
        #[diesel(sql_type = super::sql_types::ShiftStatus)]
        pub enum ShiftStatus {
            #[diesel(rename = "Running")]
            Running,
            #[diesel(rename = "Completed")]
            Completed,
            #[diesel(rename = "Expired")]
            Expired,
            #[diesel(rename = "Excused")]
            Excused,
        }

        #[derive(Clone, Copy, Debug, Eq, PartialEq, diesel::types::Enum)]
        #[diesel(sql_type = super::sql_types::SubmissionStatus)]
        pub enum SubmissionStatus {
            #[diesel(rename = "Pending")]
            Pending,
            #[diesel(rename = "Claimed")]
            Claimed,
            #[diesel(rename = "UnderConsideration")]
            UnderConsideration,
            #[diesel(rename = "Denied")]
            Denied,
            #[diesel(rename = "Accepted")]
            Accepted,
            #[diesel(rename = "UnderReview")]
            UnderReview,
            #[diesel(rename = "CopyReview")]
            CopyReview,
        }

        #[derive(Clone, Copy, Debug, Eq, PartialEq, diesel::types::Enum)]
        #[diesel(sql_type = super::sql_types::TagCategory)]
        pub enum TagCategory {
            #[diesel(rename = "Version")]
            Version,
            #[diesel(rename = "Length")]
            Length,
            #[diesel(rename = "Gamemode")]
            Gamemode,
            #[diesel(rename = "Gameplay")]
            Gameplay,
            #[diesel(rename = "Other")]
            Other,
        }

        #[derive(Clone, Copy, Debug, Eq, PartialEq, diesel::types::Enum)]
        #[diesel(sql_type = super::sql_types::Weekday)]
        pub enum Weekday {
            #[diesel(rename = "Monday")]
            Monday,
            #[diesel(rename = "Tuesday")]
            Tuesday,
            #[diesel(rename = "Wednesday")]
            Wednesday,
            #[diesel(rename = "Thursday")]
            Thursday,
            #[diesel(rename = "Friday")]
            Friday,
            #[diesel(rename = "Saturday")]
            Saturday,
            #[diesel(rename = "Sunday")]
            Sunday,
        }
    }

    diesel::table! {
        use diesel::sql_types::*;
        use super::sql_types::AuditAction;
        use super::sql_types::AuditEntityType;

        audit_logs (id) {
            id -> Uuid,
            timestamp -> Timestamptz,
            list_id -> Nullable<Int2>,
            actor_id -> Nullable<Uuid>,
            action_type -> AuditAction,
            entity_id -> Uuid,
            entity_type -> AuditEntityType,
            entity_display -> Text,
            parent_display -> Nullable<Text>,
            before -> Nullable<Jsonb>,
            after -> Nullable<Jsonb>,
            parent_entity_id -> Nullable<Uuid>,
        }
    }

    diesel::view! {
        badge_level_statistics {
            list_id -> Int2,
            submitted_by -> Uuid,
            id -> Uuid,
            name -> Varchar,
            position -> Nullable<Int4>,
            current_position -> Nullable<Int4>,
            level_id -> Int4,
            two_player -> Bool,
            publisher_id -> Uuid,
            edel_enjoyment -> Nullable<Float8>,
            nlw_tier -> Nullable<Varchar>,
            tags -> Array<Nullable<Text>>,
            is_verification -> Bool,
            achieved_at -> Timestamptz,
            is_first_victor -> Bool,
            is_fastest_time -> Bool,
            record_id -> Uuid,
        }
    }

    diesel::table! {
        use diesel::sql_types::*;
        use super::sql_types::BountyType;
        use super::sql_types::BountyDifficulty;

        bounties (id) {
            list_id -> Int2,
            id -> Uuid,
            level_id -> Uuid,
            bounty_type -> BountyType,
            bounty_difficulty -> BountyDifficulty,
            start_date -> Timestamptz,
            end_date -> Nullable<Timestamptz>,
            target_submissions -> Nullable<Int4>,
            is_target_public -> Bool,
        }
    }

    diesel::table! {
        bounty_completed (list_id, user_id, bounty_id) {
            list_id -> Int2,
            user_id -> Uuid,
            bounty_id -> Uuid,
            completed_at -> Timestamptz,
        }
    }

    diesel::table! {
        clan_invites (id) {
            id -> Uuid,
            clan_id -> Uuid,
            user_id -> Uuid,
            invited_by -> Uuid,
            created_at -> Timestamptz,
            updated_at -> Timestamptz,
        }
    }

    diesel::view! {
        clan_member_points {
            list_id -> Int2,
            clan_id -> Uuid,
            submitted_by -> Uuid,
            completed_levels -> Int8,
            contributed_points -> Float8,
        }
    }

    diesel::table! {
        clan_members (id) {
            id -> Uuid,
            clan_id -> Uuid,
            user_id -> Uuid,
            role -> Int4,
            created_at -> Timestamptz,
            updated_at -> Timestamptz,
        }
    }

    diesel::table! {
        clans (id) {
            id -> Uuid,
            global_name -> Varchar,
            tag -> Varchar,
            description -> Nullable<Text>,
            created_at -> Timestamptz,
            updated_at -> Timestamptz,
        }
    }

    diesel::view! {
        clans_created_levels {
            list_id -> Int2,
            clan_id -> Uuid,
            level_id -> Uuid,
            creator_id -> Uuid,
            order_pos -> Nullable<Int4>,
        }
    }

    diesel::view! {
        clans_leaderboard {
            list_id -> Int2,
            rank -> Int4,
            extremes_rank -> Int4,
            hardest_rank -> Int4,
            clan_id -> Uuid,
            level_points -> Int4,
            members_count -> Int4,
            hardest -> Nullable<Uuid>,
            extremes -> Int4,
        }
    }

    diesel::view! {
        completed_packs {
            list_id -> Int2,
            user_id -> Uuid,
            pack_id -> Uuid,
            completed_at -> Timestamptz,
        }
    }

    diesel::view! {
        country_created_levels {
            list_id -> Int2,
            country -> Nullable<Int4>,
            level_id -> Uuid,
            creator_id -> Uuid,
            order_pos -> Nullable<Int4>,
        }
    }

    diesel::view! {
        country_leaderboard {
            list_id -> Int2,
            rank -> Int4,
            extremes_rank -> Int4,
            hardest_rank -> Int4,
            country -> Int4,
            level_points -> Int4,
            members_count -> Int4,
            hardest -> Nullable<Uuid>,
            extremes -> Int4,
        }
    }

    diesel::table! {
        last_gddl_update (id) {
            list_id -> Int2,
            id -> Uuid,
            updated_at -> Timestamptz,
        }
    }

    diesel::table! {
        use diesel::sql_types::*;
        use super::sql_types::CustomIdType;
        use super::sql_types::CustomIdStatus;

        level_custom_copies (id) {
            list_id -> Int2,
            id -> Uuid,
            level_id -> Uuid,
            copy_id -> Int4,
            added_by -> Uuid,
            description -> Nullable<Varchar>,
            created_at -> Timestamptz,
            id_types -> Array<CustomIdType>,
            status -> CustomIdStatus,
            published -> Bool,
        }
    }

    diesel::table! {
        use diesel::sql_types::*;
        use super::sql_types::LevelNotesType;

        level_notes (id) {
            list_id -> Int2,
            id -> Uuid,
            level_id -> Uuid,
            note -> Text,
            note_type -> LevelNotesType,
            timestamp -> Nullable<Timestamptz>,
            added_by -> Uuid,
            created_at -> Timestamptz,
        }
    }

    diesel::table! {
        level_tags (list_id, level_id, tag_id) {
            list_id -> Int2,
            level_id -> Uuid,
            tag_id -> Uuid,
        }
    }

    diesel::table! {
        use diesel::sql_types::*;
        use super::sql_types::LevelUpdateType;

        level_updates (id) {
            list_id -> Int2,
            id -> Uuid,
            level_id -> Uuid,
            changelog -> Nullable<Text>,
            update_type -> LevelUpdateType,
            timestamp -> Timestamptz,
            created_at -> Timestamptz,
        }
    }

    diesel::table! {
        use diesel::sql_types::*;
        use super::sql_types::LevelStatus;

        levels (id) {
            list_id -> Int2,
            id -> Uuid,
            position -> Nullable<Int4>,
            name -> Varchar,
            publisher_id -> Uuid,
            points -> Int4,
            level_id -> Int4,
            two_player -> Bool,
            description -> Nullable<Varchar>,
            song -> Nullable<Int4>,
            edel_enjoyment -> Nullable<Float8>,
            is_edel_pending -> Bool,
            gddl_tier -> Nullable<Float8>,
            nlw_tier -> Nullable<Varchar>,
            status -> LevelStatus,
            requires_raw_footage -> Bool,
            nlw_tier_estimate -> Nullable<Varchar>,
        }
    }

    diesel::table! {
        levels_created (list_id, level_id, user_id) {
            list_id -> Int2,
            level_id -> Uuid,
            user_id -> Uuid,
        }
    }

    diesel::table! {
        lists (id) {
            id -> Int2,
            name -> Text,
        }
    }

    diesel::table! {
        matview_refresh_log (view_name) {
            view_name -> Text,
            last_refresh -> Timestamptz,
        }
    }

    diesel::table! {
        merge_logs (id) {
            id -> Uuid,
            primary_user -> Uuid,
            secondary_user -> Uuid,
            secondary_username -> Varchar,
            secondary_discord_id -> Nullable<Varchar>,
            secondary_global_name -> Varchar,
            merged_at -> Timestamptz,
        }
    }

    diesel::table! {
        merge_requests (id) {
            id -> Uuid,
            primary_user -> Uuid,
            secondary_user -> Uuid,
            is_rejected -> Bool,
            created_at -> Timestamptz,
            updated_at -> Timestamptz,
            is_claimed -> Bool,
        }
    }

    diesel::view! {
        min_placement_clans_records {
            list_id -> Int2,
            id -> Uuid,
            clan_id -> Uuid,
            completion_count -> Int8,
        }
    }

    diesel::view! {
        min_placement_country_records {
            list_id -> Int2,
            id -> Uuid,
            country -> Nullable<Int4>,
            completion_count -> Int8,
        }
    }

    diesel::table! {
        use diesel::sql_types::*;
        use super::sql_types::NotificationType;

        notifications (id) {
            id -> Uuid,
            user_id -> Uuid,
            content -> Text,
            notification_type -> NotificationType,
            created_at -> Timestamptz,
        }
    }

    diesel::table! {
        use diesel::sql_types::*;
        use super::sql_types::OauthProvider;

        oauth_connected_accounts (id) {
            id -> Uuid,
            user_id -> Uuid,
            provider -> OauthProvider,
            provider_user_id -> Text,
            provider_user_name -> Nullable<Text>,
            created_at -> Timestamptz,
        }
    }

    diesel::table! {
        use diesel::sql_types::*;
        use super::sql_types::OauthProvider;

        oauth_requests (csrf_state) {
            csrf_state -> Varchar,
            pkce_verifier -> Nullable<Varchar>,
            callback -> Nullable<Varchar>,
            created_at -> Nullable<Timestamptz>,
            provider -> OauthProvider,
            user_id -> Nullable<Uuid>,
        }
    }

    diesel::table! {
        use diesel::sql_types::*;
        use super::sql_types::OauthProvider;

        oauth_tokens (provider) {
            provider -> OauthProvider,
            access_token -> Nullable<Text>,
            refresh_token -> Nullable<Text>,
            expires_at -> Nullable<Timestamptz>,
            updated_at -> Timestamptz,
        }
    }

    diesel::table! {
        pack_levels (list_id, pack_id, level_id) {
            list_id -> Int2,
            pack_id -> Uuid,
            level_id -> Uuid,
        }
    }

    diesel::table! {
        pack_tiers (id) {
            list_id -> Int2,
            id -> Uuid,
            name -> Varchar,
            color -> Varchar,
            placement -> Int4,
        }
    }

    diesel::table! {
        packs (id) {
            list_id -> Int2,
            id -> Uuid,
            name -> Varchar,
            tier -> Uuid,
            description -> Nullable<Text>,
        }
    }

    diesel::table! {
        packs_points (id) {
            list_id -> Int2,
            id -> Uuid,
            name -> Varchar,
            tier -> Uuid,
            points -> Int4,
            description -> Nullable<Text>,
        }
    }

    diesel::table! {
        permissions (permission) {
            permission -> Varchar,
        }
    }

    diesel::table! {
        use diesel::sql_types::*;
        use super::sql_types::LevelStatus;

        position_history (list_id, i) {
            list_id -> Int2,
            i -> Int4,
            new_position -> Nullable<Int4>,
            old_position -> Nullable<Int4>,
            affected_level -> Uuid,
            level_above -> Nullable<Uuid>,
            level_below -> Nullable<Uuid>,
            created_at -> Timestamptz,
            old_status -> Nullable<LevelStatus>,
            new_status -> LevelStatus,
        }
    }

    diesel::table! {
        use diesel::sql_types::*;
        use super::sql_types::LevelStatus;

        position_history_full_view (list_id, ord, affected_level) {
            list_id -> Int2,
            ord -> Int4,
            affected_level -> Uuid,
            position -> Nullable<Int4>,
            moved -> Bool,
            status -> LevelStatus,
            action_at -> Timestamptz,
            cause -> Uuid,
            pos_diff -> Nullable<Int4>,
        }
    }

    diesel::view! {
        record_totals {
            list_id -> Int2,
            level_id -> Nullable<Uuid>,
            records -> Int8,
            verifications -> Int8,
        }
    }

    diesel::table! {
        records (id) {
            list_id -> Int2,
            id -> Uuid,
            level_id -> Uuid,
            submitted_by -> Uuid,
            mobile -> Bool,
            video_url -> Varchar,
            created_at -> Timestamptz,
            updated_at -> Timestamptz,
            is_verification -> Bool,
            completion_time -> Nullable<Int8>,
            hide_video -> Bool,
            submission_id -> Uuid,
            achieved_at -> Timestamptz,
            completion_time_verified -> Bool,
        }
    }

    diesel::table! {
        use diesel::sql_types::*;
        use super::sql_types::Weekday;

        recurrent_shifts (id) {
            id -> Uuid,
            user_id -> Uuid,
            weekday -> Weekday,
            start_hour -> Int4,
            duration -> Int4,
            target_count -> Int4,
            created_at -> Timestamptz,
            updated_at -> Timestamptz,
            #[max_length = 50]
            timezone -> Varchar,
            list_id -> Int2,
        }
    }

    diesel::table! {
        role_permissions (role_id, permission) {
            role_id -> Uuid,
            permission -> Varchar,
        }
    }

    diesel::view! {
        role_permissions_full {
            role_id -> Uuid,
            permission -> Varchar,
        }
    }

    diesel::table! {
        roles (id) {
            id -> Uuid,
            privilege_level -> Int4,
            role_desc -> Varchar,
            hide -> Bool,
            inherits_from_role_id -> Nullable<Uuid>,
        }
    }

    diesel::table! {
        use diesel::sql_types::*;
        use super::sql_types::ShiftStatus;

        shifts (id) {
            id -> Uuid,
            user_id -> Uuid,
            target_count -> Int4,
            completed_count -> Int4,
            start_at -> Timestamptz,
            end_at -> Timestamptz,
            status -> ShiftStatus,
            created_at -> Timestamptz,
            updated_at -> Timestamptz,
            list_id -> Int2,
        }
    }

    diesel::table! {
        submission_daily_level_stats (list_id, day, level_id) {
            list_id -> Int2,
            day -> Date,
            level_id -> Uuid,
            submitted -> Int8,
            accepted -> Int8,
            denied -> Int8,
            under_consideration -> Int8,
            reviewed -> Int8,
            reviewed_via_queue -> Int8,
            reviewed_outside_queue -> Int8,
        }
    }

    diesel::table! {
        submission_daily_reviewer_stats (list_id, day, reviewer_id) {
            list_id -> Int2,
            day -> Date,
            reviewer_id -> Uuid,
            accepted -> Int8,
            denied -> Int8,
            under_consideration -> Int8,
            reviewed -> Int8,
            reviewed_via_queue -> Int8,
            reviewed_outside_queue -> Int8,
        }
    }

    diesel::table! {
        submission_daily_total_stats (list_id, day) {
            list_id -> Int2,
            day -> Date,
            submitted -> Int8,
            accepted -> Int8,
            denied -> Int8,
            under_consideration -> Int8,
            reviewed -> Int8,
            reviewed_via_queue -> Int8,
            reviewed_outside_queue -> Int8,
        }
    }

    diesel::table! {
        use diesel::sql_types::*;
        use super::sql_types::SubmissionStatus;

        submission_history (id) {
            list_id -> Int2,
            id -> Uuid,
            submission_id -> Uuid,
            reviewer_notes -> Nullable<Text>,
            status -> SubmissionStatus,
            timestamp -> Timestamptz,
            user_notes -> Nullable<Text>,
            reviewer_id -> Nullable<Uuid>,
            mobile -> Nullable<Bool>,
            custom_copy_id -> Nullable<Int4>,
            video_url -> Nullable<Varchar>,
            raw_url -> Nullable<Varchar>,
            mod_menu -> Nullable<Varchar>,
            priority -> Nullable<Bool>,
            private_reviewer_notes -> Nullable<Text>,
            locked -> Nullable<Bool>,
            completion_time -> Nullable<Int8>,
            reviewed_via_claim -> Nullable<Bool>,
        }
    }

    diesel::table! {
        submission_settings (list_id) {
            list_id -> Int2,
            id -> Uuid,
            full_queue_percentage -> Int2,
            priority_percentage -> Int2,
            enabled -> Bool,
            updated_by -> Nullable<Uuid>,
        }
    }

    diesel::view! {
        submission_totals {
            list_id -> Int2,
            level_id -> Nullable<Uuid>,
            submissions -> Int8,
            percent_of_queue -> Float8,
        }
    }

    diesel::table! {
        use diesel::sql_types::*;
        use super::sql_types::SubmissionStatus;

        submissions (id) {
            list_id -> Int2,
            id -> Uuid,
            level_id -> Uuid,
            submitted_by -> Uuid,
            mobile -> Bool,
            custom_copy_id -> Nullable<Int4>,
            video_url -> Varchar,
            raw_url -> Nullable<Varchar>,
            reviewer_id -> Nullable<Uuid>,
            priority -> Bool,
            reviewer_notes -> Nullable<Varchar>,
            user_notes -> Nullable<Varchar>,
            created_at -> Timestamptz,
            status -> SubmissionStatus,
            mod_menu -> Nullable<Varchar>,
            updated_at -> Timestamptz,
            completion_time -> Nullable<Int8>,
            private_reviewer_notes -> Nullable<Text>,
            locked -> Bool,
            priority_at -> Timestamptz,
            claimed_via_queue -> Bool,
        }
    }

    diesel::table! {
        use diesel::sql_types::*;
        use super::sql_types::TagCategory;

        tags (id) {
            id -> Uuid,
            list_id -> Int2,
            name -> Text,
            description -> Text,
            category -> TagCategory,
        }
    }

    diesel::table! {
        user_badge_progress (user_id) {
            user_id -> Uuid,
            statistics -> Jsonb,
            updated_at -> Timestamptz,
        }
    }

    diesel::table! {
        user_badges (user_id, badge_code) {
            user_id -> Uuid,
            badge_code -> Varchar,
            unlocked_at -> Timestamptz,
            level_ids -> Array<Uuid>,
            record_id -> Nullable<Uuid>,
        }
    }

    diesel::table! {
        user_bans (id) {
            id -> Uuid,
            user_id -> Uuid,
            account_status -> Int4,
            reason -> Text,
            staff_notes -> Nullable<Text>,
            created_by -> Nullable<Uuid>,
            created_at -> Timestamptz,
            expires_at -> Nullable<Timestamptz>,
            ended_at -> Nullable<Timestamptz>,
        }
    }

    diesel::view! {
        user_leaderboard {
            list_id -> Int2,
            rank -> Int4,
            raw_rank -> Int4,
            extremes_rank -> Int4,
            hardest_rank -> Int4,
            country_rank -> Int4,
            country_raw_rank -> Int4,
            country_extremes_rank -> Int4,
            country_hardest_rank -> Int4,
            user_id -> Uuid,
            country -> Nullable<Int4>,
            total_points -> Int4,
            pack_points -> Int4,
            hardest -> Nullable<Uuid>,
            extremes -> Int4,
            clan_id -> Nullable<Uuid>,
        }
    }

    diesel::view! {
        user_pack_points {
            list_id -> Int2,
            user_id -> Uuid,
            points -> Nullable<Int4>,
        }
    }

    diesel::table! {
        user_roles (role_id, user_id) {
            role_id -> Uuid,
            user_id -> Uuid,
        }
    }

    diesel::table! {
        use diesel::sql_types::*;
        use super::sql_types::ClanNotifications;

        user_settings (user_id) {
            user_id -> Uuid,
            clan_notifications -> ClanNotifications,
        }
    }

    diesel::table! {
        users (id) {
            id -> Uuid,
            username -> Varchar,
            json_id -> Nullable<Int8>,
            global_name -> Varchar,
            discord_id -> Nullable<Varchar>,
            placeholder -> Bool,
            description -> Nullable<Text>,
            country -> Nullable<Int4>,
            account_status -> Int4,
            discord_avatar -> Nullable<Varchar>,
            access_valid_after -> Timestamptz,
            created_at -> Timestamptz,
            background_level -> Nullable<Int4>,
            last_discord_avatar_update -> Nullable<Timestamp>,
            featured_badge_code -> Nullable<Varchar>,
            discord_avatar_decoration -> Nullable<Varchar>,
            preferred_account_status -> Int4,
            merge_request_banned -> Bool,
        }
    }

    diesel::joinable!(audit_logs -> lists (list_id));
    diesel::joinable!(bounties -> lists (list_id));
    diesel::joinable!(bounty_completed -> lists (list_id));
    diesel::joinable!(bounty_completed -> users (user_id));
    diesel::joinable!(clan_invites -> clans (clan_id));
    diesel::joinable!(clan_members -> clans (clan_id));
    diesel::joinable!(clan_members -> users (user_id));
    diesel::joinable!(last_gddl_update -> lists (list_id));
    diesel::joinable!(level_custom_copies -> lists (list_id));
    diesel::joinable!(level_custom_copies -> users (added_by));
    diesel::joinable!(level_notes -> lists (list_id));
    diesel::joinable!(level_notes -> users (added_by));
    diesel::joinable!(level_tags -> lists (list_id));
    diesel::joinable!(level_updates -> lists (list_id));
    diesel::joinable!(levels -> lists (list_id));
    diesel::joinable!(levels -> users (publisher_id));
    diesel::joinable!(levels_created -> lists (list_id));
    diesel::joinable!(levels_created -> users (user_id));
    diesel::joinable!(merge_logs -> users (primary_user));
    diesel::joinable!(notifications -> users (user_id));
    diesel::joinable!(oauth_connected_accounts -> users (user_id));
    diesel::joinable!(oauth_requests -> users (user_id));
    diesel::joinable!(pack_levels -> lists (list_id));
    diesel::joinable!(pack_tiers -> lists (list_id));
    diesel::joinable!(packs -> lists (list_id));
    diesel::joinable!(position_history -> lists (list_id));
    diesel::joinable!(position_history_full_view -> lists (list_id));
    diesel::joinable!(records -> lists (list_id));
    diesel::joinable!(records -> users (submitted_by));
    diesel::joinable!(recurrent_shifts -> lists (list_id));
    diesel::joinable!(recurrent_shifts -> users (user_id));
    diesel::joinable!(role_permissions -> permissions (permission));
    diesel::joinable!(role_permissions -> roles (role_id));
    diesel::joinable!(shifts -> lists (list_id));
    diesel::joinable!(shifts -> users (user_id));
    diesel::joinable!(submission_daily_level_stats -> lists (list_id));
    diesel::joinable!(submission_daily_reviewer_stats -> lists (list_id));
    diesel::joinable!(submission_daily_reviewer_stats -> users (reviewer_id));
    diesel::joinable!(submission_daily_total_stats -> lists (list_id));
    diesel::joinable!(submission_history -> lists (list_id));
    diesel::joinable!(submission_history -> users (reviewer_id));
    diesel::joinable!(submission_settings -> lists (list_id));
    diesel::joinable!(submission_settings -> users (updated_by));
    diesel::joinable!(submissions -> lists (list_id));
    diesel::joinable!(tags -> lists (list_id));
    diesel::joinable!(user_badge_progress -> users (user_id));
    diesel::joinable!(user_badges -> records (record_id));
    diesel::joinable!(user_badges -> users (user_id));
    diesel::joinable!(user_roles -> roles (role_id));
    diesel::joinable!(user_roles -> users (user_id));
    diesel::joinable!(user_settings -> users (user_id));

    diesel::allow_tables_to_appear_in_same_query!(
        audit_logs,
        badge_level_statistics,
        bounties,
        bounty_completed,
        clan_invites,
        clan_member_points,
        clan_members,
        clans,
        clans_created_levels,
        clans_leaderboard,
        completed_packs,
        country_created_levels,
        country_leaderboard,
        last_gddl_update,
        level_custom_copies,
        level_notes,
        level_tags,
        level_updates,
        levels,
        levels_created,
        lists,
        matview_refresh_log,
        merge_logs,
        merge_requests,
        min_placement_clans_records,
        min_placement_country_records,
        notifications,
        oauth_connected_accounts,
        oauth_requests,
        oauth_tokens,
        pack_levels,
        pack_tiers,
        packs,
        packs_points,
        permissions,
        position_history,
        position_history_full_view,
        record_totals,
        records,
        recurrent_shifts,
        role_permissions,
        role_permissions_full,
        roles,
        shifts,
        submission_daily_level_stats,
        submission_daily_reviewer_stats,
        submission_daily_total_stats,
        submission_history,
        submission_settings,
        submission_totals,
        submissions,
        tags,
        user_badge_progress,
        user_badges,
        user_bans,
        user_leaderboard,
        user_pack_points,
        user_roles,
        user_settings,
        users,
    );
}
