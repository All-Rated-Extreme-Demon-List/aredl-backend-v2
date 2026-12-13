ALTER TABLE users ADD COLUMN preferred_account_status integer NOT NULL DEFAULT 0
    CHECK (preferred_account_status BETWEEN 0 AND 2);

UPDATE users SET preferred_account_status = account_status WHERE account_status BETWEEN 0 AND 2;

CREATE TABLE user_bans (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id uuid NOT NULL REFERENCES users(id),
    account_status integer NOT NULL CHECK (account_status IN (3, 4)),
    reason text NOT NULL,
    staff_notes text,
    created_by uuid REFERENCES users(id) ON DELETE SET NULL,
    created_at timestamptz NOT NULL DEFAULT now(),
    expires_at timestamptz,
    ended_at timestamptz,
    CHECK (expires_at IS NULL OR expires_at > created_at),
    CHECK (ended_at IS NULL OR ended_at >= created_at)
);

CREATE UNIQUE INDEX user_bans_unique_active_per_user ON user_bans(user_id) WHERE ended_at IS NULL;
CREATE INDEX user_bans_user ON user_bans(user_id, created_at DESC);
CREATE INDEX user_bans_expired_at ON user_bans(expires_at) WHERE ended_at IS NULL AND expires_at IS NOT NULL;

INSERT INTO user_bans (user_id, account_status, reason)
SELECT id, account_status, 'No reason specified'
FROM users WHERE account_status IN (3, 4);

ALTER TYPE audit_entity_type ADD VALUE IF NOT EXISTS 'UserBan';

CREATE OR REPLACE FUNCTION merge_users(p_primary_user uuid, p_secondary_user uuid)
 RETURNS void
 LANGUAGE plpgsql
AS $function$
DECLARE previous_replication_role text := current_setting('session_replication_role');
BEGIN
  IF p_primary_user = p_secondary_user THEN
    RAISE EXCEPTION 'Cannot merge a user with themselves'
      USING ERRCODE = 'check_violation';
  END IF;

  IF NOT EXISTS (SELECT 1 FROM users WHERE id = p_primary_user) THEN
    RAISE EXCEPTION 'Primary user % does not exist', p_primary_user
      USING ERRCODE = 'foreign_key_violation';
  END IF;

  IF NOT EXISTS (SELECT 1 FROM users WHERE id = p_secondary_user) THEN
    RAISE EXCEPTION 'Secondary user % does not exist', p_secondary_user
      USING ERRCODE = 'foreign_key_violation';
  END IF;

  PERFORM set_config('session_replication_role', 'replica', true);

  ----- deduplicate conflicting bans 

    WITH kept_ban AS (
        SELECT id, account_status
        FROM user_bans
        WHERE user_id IN (p_primary_user, p_secondary_user) AND ended_at IS NULL
        ORDER BY account_status DESC, (user_id = p_primary_user) DESC
        LIMIT 1
    ),
    ended_bans AS (
        UPDATE user_bans SET ended_at = clock_timestamp()
        WHERE user_id IN (p_primary_user, p_secondary_user)
          AND ended_at IS NULL AND id <> (SELECT id FROM kept_ban)
        RETURNING 1
    )
        UPDATE users u SET account_status = b.account_status
        FROM kept_ban b
        WHERE u.id = p_primary_user AND u.account_status <> 5;

  ----- deduplicate conflicting submissions (a submission for the same level exists for both users) -----
    WITH pairs AS (
        -- if secondary has an accepted one but not primary, keep secondary. in other cases keep primary.
        SELECT
            primary_s.level_id,
            CASE
                WHEN secondary_s.status = 'Accepted' AND primary_s.status <> 'Accepted' THEN secondary_s.id
                ELSE primary_s.id
            END AS keep_submission_id,
            CASE
                WHEN secondary_s.status = 'Accepted' AND primary_s.status <> 'Accepted' THEN primary_s.id
                ELSE secondary_s.id
            END AS discard_submission_id
        FROM public.submissions primary_s
        JOIN public.submissions secondary_s
            ON secondary_s.list_id = primary_s.list_id AND secondary_s.level_id = primary_s.level_id
        AND primary_s.submitted_by = p_primary_user
        AND secondary_s.submitted_by = p_secondary_user
        WHERE primary_s.id <> secondary_s.id
    ),
    move_history AS (
        UPDATE public.submission_history h
        SET submission_id = p.keep_submission_id
        FROM pairs p
        WHERE h.submission_id = p.discard_submission_id
        RETURNING 1
    ),
    delete_records AS (
        DELETE FROM public.records secondary_r
        USING pairs p
        WHERE secondary_r.submission_id = p.discard_submission_id
        RETURNING 1
    )
        DELETE FROM public.submissions s
        USING pairs p
        WHERE s.id = p.discard_submission_id;

  ----- recalculate stats

    INSERT INTO public.submission_daily_reviewer_stats AS stats
        (list_id, day, reviewer_id, accepted, denied, under_consideration, reviewed)
    SELECT list_id, day, p_primary_user, accepted, denied, under_consideration, reviewed
    FROM public.submission_daily_reviewer_stats
    WHERE reviewer_id = p_secondary_user
    ON CONFLICT (list_id, day, reviewer_id) DO UPDATE
    SET accepted = stats.accepted + EXCLUDED.accepted,
        denied = stats.denied + EXCLUDED.denied,
        under_consideration = stats.under_consideration + EXCLUDED.under_consideration,
        reviewed = stats.reviewed + EXCLUDED.reviewed;

    DELETE FROM public.submission_daily_reviewer_stats
    WHERE reviewer_id = p_secondary_user;

  ----- other deduplication

    DELETE FROM public.levels_created ac1
    USING public.levels_created ac2
    WHERE ac1.user_id = p_secondary_user
        AND ac1.list_id = ac2.list_id AND ac1.level_id = ac2.level_id
        AND ac2.user_id = p_primary_user;

    DELETE FROM clan_members cm1
    USING clan_members cm2
    WHERE cm1.user_id = p_secondary_user
        AND cm2.user_id = p_primary_user;

    DELETE FROM user_roles ur1
    USING user_roles ur2
    WHERE ur1.user_id = p_secondary_user
        AND ur1.role_id = ur2.role_id
        AND ur2.user_id = p_primary_user;

    DELETE FROM user_badges ub1
    USING user_badges ub2
    WHERE ub1.user_id = p_secondary_user
        AND ub1.badge_code = ub2.badge_code
        AND ub2.user_id = p_primary_user;

	DELETE FROM public.bounty_completed bc1
	USING public.bounty_completed bc2
	WHERE bc1.user_id = p_secondary_user
		AND bc1.list_id = bc2.list_id AND bc1.bounty_id = bc2.bounty_id
		AND bc2.user_id = p_primary_user;

    DELETE FROM oauth_connected_accounts ac1
    USING oauth_connected_accounts ac2
    WHERE ac1.user_id = p_secondary_user
      AND ac2.user_id = p_primary_user
      AND ac1.provider = ac2.provider;

  ----- change ownership

    UPDATE public.submissions SET submitted_by = p_primary_user WHERE submitted_by = p_secondary_user;
    UPDATE public.records SET submitted_by = p_primary_user WHERE submitted_by = p_secondary_user;
    UPDATE public.levels_created SET user_id = p_primary_user WHERE user_id = p_secondary_user;
    UPDATE public.levels SET publisher_id = p_primary_user WHERE publisher_id = p_secondary_user;
	UPDATE public.bounty_completed SET user_id = p_primary_user WHERE user_id = p_secondary_user;

    UPDATE public.submissions SET reviewer_id = p_primary_user WHERE reviewer_id = p_secondary_user;
    UPDATE public.submission_history SET reviewer_id = p_primary_user WHERE reviewer_id = p_secondary_user;
    UPDATE public.submissions_enabled SET moderator = p_primary_user WHERE moderator = p_secondary_user;
    UPDATE public.level_custom_copies SET added_by = p_primary_user WHERE added_by = p_secondary_user;
    UPDATE public.level_notes SET added_by = p_primary_user WHERE added_by = p_secondary_user;

    UPDATE user_bans SET user_id = p_primary_user WHERE user_id = p_secondary_user;
    UPDATE user_bans SET created_by = p_primary_user WHERE created_by = p_secondary_user;
    UPDATE clan_members SET user_id = p_primary_user WHERE user_id = p_secondary_user;
    UPDATE user_roles SET user_id = p_primary_user WHERE user_id = p_secondary_user;
    UPDATE user_badges SET user_id = p_primary_user WHERE user_id = p_secondary_user;
    UPDATE shifts SET user_id = p_primary_user WHERE user_id = p_secondary_user;
    UPDATE recurrent_shifts SET user_id = p_primary_user WHERE user_id = p_secondary_user;

    UPDATE oauth_connected_accounts
    SET user_id = p_primary_user
    WHERE user_id = p_secondary_user;

    UPDATE users
    SET featured_badge_code = secondary_user.featured_badge_code
    FROM users AS secondary_user
    WHERE users.id = p_primary_user
      AND secondary_user.id = p_secondary_user
      AND users.featured_badge_code IS NULL
      AND secondary_user.featured_badge_code IS NOT NULL;

    PERFORM set_config('session_replication_role', previous_replication_role, true);

  ----- log and delete

    INSERT INTO merge_logs (primary_user, secondary_user, secondary_username, secondary_discord_id, secondary_global_name)
    SELECT p_primary_user, p_secondary_user, username, discord_id, global_name
    FROM users WHERE id = p_secondary_user;

    UPDATE merge_logs SET primary_user = p_primary_user WHERE primary_user = p_secondary_user;

    DELETE FROM users WHERE id = p_secondary_user;
END;
$function$;
