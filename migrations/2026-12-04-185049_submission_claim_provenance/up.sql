ALTER TABLE public.submissions ADD COLUMN claimed_via_queue boolean NOT NULL DEFAULT FALSE;
ALTER TABLE public.submission_history ADD COLUMN reviewed_via_claim boolean;

ALTER TABLE public.submission_daily_total_stats
    ADD COLUMN reviewed_via_queue bigint NOT NULL DEFAULT 0 CHECK (reviewed_via_queue >= 0),
    ADD COLUMN reviewed_outside_queue bigint NOT NULL DEFAULT 0 CHECK (reviewed_outside_queue >= 0);

ALTER TABLE public.submission_daily_level_stats
    ADD COLUMN reviewed_via_queue bigint NOT NULL DEFAULT 0 CHECK (reviewed_via_queue >= 0),
    ADD COLUMN reviewed_outside_queue bigint NOT NULL DEFAULT 0 CHECK (reviewed_outside_queue >= 0);

ALTER TABLE public.submission_daily_reviewer_stats
    ADD COLUMN reviewed_via_queue bigint NOT NULL DEFAULT 0 CHECK (reviewed_via_queue >= 0),
    ADD COLUMN reviewed_outside_queue bigint NOT NULL DEFAULT 0 CHECK (reviewed_outside_queue >= 0);

CREATE OR REPLACE FUNCTION public.submission_is_only_claim_toggle(old_submission submissions, new_submission submissions)
 RETURNS boolean
 LANGUAGE plpgsql
AS $function$
BEGIN
    RETURN new_submission.status <> old_submission.status
        AND (
            (old_submission.status = 'Pending' AND new_submission.status = 'Claimed')
            OR (old_submission.status = 'Claimed' AND new_submission.status = 'Pending')
        )
        AND (to_jsonb(new_submission) - 'updated_at' - 'status' - 'reviewer_id' - 'claimed_via_queue')
            IS NOT DISTINCT FROM
            (to_jsonb(old_submission) - 'updated_at' - 'status' - 'reviewer_id' - 'claimed_via_queue');
END;
$function$;

CREATE OR REPLACE FUNCTION public.submission_log_history()
 RETURNS trigger
 LANGUAGE plpgsql
AS $function$
BEGIN
    IF TG_OP = 'UPDATE' THEN
        IF NEW IS NOT DISTINCT FROM OLD THEN
            RETURN NEW;
        END IF;

        IF public.submission_is_only_claim_toggle(OLD, NEW) THEN
            RETURN NEW;
        END IF;
    END IF;

    INSERT INTO public.submission_history (list_id, id, submission_id, status, user_notes, reviewer_id, reviewer_notes, private_reviewer_notes, locked, mobile, custom_copy_id, video_url, raw_url, mod_menu, priority, completion_time, timestamp, reviewed_via_claim)
    VALUES (NEW.list_id, uuid_generate_v4(), NEW.id, NEW.status, NEW.user_notes, NEW.reviewer_id, NEW.reviewer_notes, NEW.private_reviewer_notes, NEW.locked, NEW.mobile, NEW.custom_copy_id, NEW.video_url, NEW.raw_url, NEW.mod_menu, NEW.priority, NEW.completion_time, CLOCK_TIMESTAMP(),
            CASE
                WHEN NEW.status IN ('Denied', 'UnderConsideration')
                    OR (NEW.status = 'Accepted' AND (NEW.list_id = 1 OR NEW.reviewer_id IS NOT NULL))
                THEN COALESCE(OLD.claimed_via_queue AND OLD.reviewer_id = NEW.reviewer_id, FALSE)
            END);

    RETURN NEW;
END;
$function$;

CREATE OR REPLACE FUNCTION public.apply_submission_daily_stats_diff(target_list_id smallint, p_day date, p_reviewer_id uuid, p_level_id uuid, p_submitted bigint, p_accepted bigint, p_denied bigint, p_under_consideration bigint, p_reviewed_via_queue boolean)
 RETURNS void
 LANGUAGE plpgsql
AS $function$
DECLARE
    reviewed_diff bigint := p_accepted + p_denied + p_under_consideration;
    via_queue_diff bigint := CASE WHEN p_reviewed_via_queue IS TRUE THEN reviewed_diff ELSE 0 END;
    outside_queue_diff bigint := reviewed_diff - via_queue_diff;
BEGIN
    IF p_submitted = 0
        AND p_accepted = 0
        AND p_denied = 0
        AND p_under_consideration = 0
    THEN
        RETURN;
    END IF;

    INSERT INTO public.submission_daily_total_stats (list_id,
        day,
        submitted,
        accepted,
        denied,
        under_consideration,
        reviewed,
        reviewed_via_queue,
        reviewed_outside_queue
    )
    VALUES (target_list_id,
        p_day,
        p_submitted,
        p_accepted,
        p_denied,
        p_under_consideration,
        reviewed_diff,
        via_queue_diff,
        outside_queue_diff
    )
    ON CONFLICT (list_id, day) DO UPDATE
    SET
        submitted = public.submission_daily_total_stats.submitted + EXCLUDED.submitted,
        accepted = public.submission_daily_total_stats.accepted + EXCLUDED.accepted,
        denied = public.submission_daily_total_stats.denied + EXCLUDED.denied,
        under_consideration = public.submission_daily_total_stats.under_consideration + EXCLUDED.under_consideration,
        reviewed = public.submission_daily_total_stats.reviewed + EXCLUDED.reviewed,
        reviewed_via_queue = public.submission_daily_total_stats.reviewed_via_queue + EXCLUDED.reviewed_via_queue,
        reviewed_outside_queue = public.submission_daily_total_stats.reviewed_outside_queue + EXCLUDED.reviewed_outside_queue;

    INSERT INTO public.submission_daily_level_stats (list_id,
        day,
        level_id,
        submitted,
        accepted,
        denied,
        under_consideration,
        reviewed,
        reviewed_via_queue,
        reviewed_outside_queue
    )
    VALUES (target_list_id,
        p_day,
        p_level_id,
        p_submitted,
        p_accepted,
        p_denied,
        p_under_consideration,
        reviewed_diff,
        via_queue_diff,
        outside_queue_diff
    )
    ON CONFLICT (list_id, day, level_id) DO UPDATE
    SET
        submitted = public.submission_daily_level_stats.submitted + EXCLUDED.submitted,
        accepted = public.submission_daily_level_stats.accepted + EXCLUDED.accepted,
        denied = public.submission_daily_level_stats.denied + EXCLUDED.denied,
        under_consideration = public.submission_daily_level_stats.under_consideration + EXCLUDED.under_consideration,
        reviewed = public.submission_daily_level_stats.reviewed + EXCLUDED.reviewed,
        reviewed_via_queue = public.submission_daily_level_stats.reviewed_via_queue + EXCLUDED.reviewed_via_queue,
        reviewed_outside_queue = public.submission_daily_level_stats.reviewed_outside_queue + EXCLUDED.reviewed_outside_queue;

    IF p_reviewer_id IS NOT NULL
        AND (
            p_accepted <> 0
            OR p_denied <> 0
            OR p_under_consideration <> 0
        )
    THEN
        INSERT INTO public.submission_daily_reviewer_stats (list_id,
            day,
            reviewer_id,
            accepted,
            denied,
            under_consideration,
            reviewed,
            reviewed_via_queue,
            reviewed_outside_queue
        )
        VALUES (target_list_id,
            p_day,
            p_reviewer_id,
            p_accepted,
            p_denied,
            p_under_consideration,
            reviewed_diff,
            via_queue_diff,
            outside_queue_diff
        )
        ON CONFLICT (list_id, day, reviewer_id) DO UPDATE
        SET
            accepted = public.submission_daily_reviewer_stats.accepted + EXCLUDED.accepted,
            denied = public.submission_daily_reviewer_stats.denied + EXCLUDED.denied,
            under_consideration = public.submission_daily_reviewer_stats.under_consideration + EXCLUDED.under_consideration,
            reviewed = public.submission_daily_reviewer_stats.reviewed + EXCLUDED.reviewed,
            reviewed_via_queue = public.submission_daily_reviewer_stats.reviewed_via_queue + EXCLUDED.reviewed_via_queue,
            reviewed_outside_queue = public.submission_daily_reviewer_stats.reviewed_outside_queue + EXCLUDED.reviewed_outside_queue;
    END IF;

END;
$function$;

CREATE OR REPLACE FUNCTION public.update_submission_daily_stats_from_submission()
 RETURNS trigger
 LANGUAGE plpgsql
AS $function$
DECLARE
    stats_day date;
    submitted_diff bigint;
    accepted_diff bigint;
    denied_diff bigint;
    under_consideration_diff bigint;
BEGIN
    IF TG_OP = 'UPDATE' THEN
        IF NEW IS NOT DISTINCT FROM OLD THEN
            RETURN NEW;
        END IF;

        IF public.submission_is_only_claim_toggle(OLD, NEW) THEN
            RETURN NEW;
        END IF;
    END IF;

    stats_day = DATE(CLOCK_TIMESTAMP());
    submitted_diff = CASE
        WHEN NEW.status = 'Pending'::submission_status
             AND (TG_OP = 'INSERT' OR OLD.status IS DISTINCT FROM 'Pending'::submission_status)
        THEN 1
        ELSE 0
    END;
    accepted_diff = (NEW.status = 'Accepted'::submission_status AND (NEW.list_id = 1 OR NEW.reviewer_id IS NOT NULL))::int;
    denied_diff = (NEW.status = 'Denied'::submission_status)::int;
    under_consideration_diff = (NEW.status = 'UnderConsideration'::submission_status)::int;

    PERFORM public.apply_submission_daily_stats_diff(NEW.list_id,
        stats_day,
        NEW.reviewer_id,
        NEW.level_id,
        submitted_diff,
        accepted_diff,
        denied_diff,
        under_consideration_diff,
        COALESCE(OLD.claimed_via_queue AND OLD.reviewer_id = NEW.reviewer_id, FALSE)
    );

    RETURN NEW;
END;
$function$;

DROP FUNCTION public.apply_submission_daily_stats_diff(smallint, date, uuid, uuid, bigint, bigint, bigint, bigint);

CREATE OR REPLACE FUNCTION public.rebuild_submission_daily_stats(target_list_id smallint)
 RETURNS void
 LANGUAGE plpgsql
AS $function$
BEGIN
    DELETE FROM public.submission_daily_total_stats WHERE list_id = target_list_id;
    DELETE FROM public.submission_daily_reviewer_stats WHERE list_id = target_list_id;
    DELETE FROM public.submission_daily_level_stats WHERE list_id = target_list_id;

    INSERT INTO public.submission_daily_total_stats (list_id,
        day,
        submitted,
        accepted,
        denied,
        under_consideration,
        reviewed,
        reviewed_via_queue,
        reviewed_outside_queue
    )
    WITH hist AS (
        SELECT
            DATE(h.timestamp) AS day,
            h.submission_id,
            h.reviewer_id,
            h.status,
            h.reviewed_via_claim,
            h.timestamp,
            h.id,
            CASE
                WHEN h.status = 'Pending'::submission_status
                    AND LAG(h.status) OVER (
                        PARTITION BY h.submission_id
                        ORDER BY h.timestamp, h.id
                    ) = 'Pending'::submission_status
                THEN 0
                ELSE 1
            END AS pending_kept
        FROM (SELECT * FROM public.submission_history WHERE list_id = target_list_id) AS h
        INNER JOIN (SELECT * FROM public.submissions WHERE list_id = target_list_id) AS s ON s.id = h.submission_id
    ),
    totals AS (
        SELECT
            day,
            SUM(CASE WHEN status = 'Pending'::submission_status THEN pending_kept ELSE 0 END)::bigint AS submitted,
            SUM((status = 'Accepted'::submission_status AND (target_list_id = 1 OR reviewer_id IS NOT NULL))::int)::bigint AS accepted,
            SUM((status = 'Denied'::submission_status)::int)::bigint AS denied,
            SUM((status = 'UnderConsideration'::submission_status)::int)::bigint AS under_consideration,
            SUM(
                (status = 'Accepted'::submission_status AND (target_list_id = 1 OR reviewer_id IS NOT NULL))::int
                + (status = 'Denied'::submission_status)::int
                + (status = 'UnderConsideration'::submission_status)::int
            )::bigint AS reviewed,
            COUNT(*) FILTER (
                WHERE reviewed_via_claim IS TRUE
                    AND (status <> 'Accepted' OR target_list_id = 1 OR reviewer_id IS NOT NULL)
            ) AS reviewed_via_queue,
            COUNT(*) FILTER (
                WHERE reviewed_via_claim IS FALSE
                    AND (status <> 'Accepted' OR target_list_id = 1 OR reviewer_id IS NOT NULL)
            ) AS reviewed_outside_queue
        FROM hist
        GROUP BY day
    )
    SELECT target_list_id, day, submitted, accepted, denied, under_consideration, reviewed, reviewed_via_queue, reviewed_outside_queue
    FROM totals
    WHERE submitted <> 0
       OR accepted <> 0
       OR denied <> 0
       OR under_consideration <> 0
       OR reviewed <> 0;

    INSERT INTO public.submission_daily_reviewer_stats (list_id,
        day,
        reviewer_id,
        accepted,
        denied,
        under_consideration,
        reviewed,
        reviewed_via_queue,
        reviewed_outside_queue
    )
    SELECT
        target_list_id, DATE(h.timestamp) AS day,
        h.reviewer_id,
        SUM((h.status = 'Accepted'::submission_status)::int)::bigint AS accepted,
        SUM((h.status = 'Denied'::submission_status)::int)::bigint AS denied,
        SUM((h.status = 'UnderConsideration'::submission_status)::int)::bigint AS under_consideration,
        SUM(
            (h.status = 'Accepted'::submission_status)::int
            + (h.status = 'Denied'::submission_status)::int
            + (h.status = 'UnderConsideration'::submission_status)::int
        )::bigint AS reviewed,
        COUNT(*) FILTER (WHERE h.reviewed_via_claim IS TRUE) AS reviewed_via_queue,
        COUNT(*) FILTER (WHERE h.reviewed_via_claim IS FALSE) AS reviewed_outside_queue
    FROM (SELECT * FROM public.submission_history WHERE list_id = target_list_id) AS h
    INNER JOIN (SELECT * FROM public.submissions WHERE list_id = target_list_id) AS s ON s.id = h.submission_id
    WHERE h.reviewer_id IS NOT NULL
    GROUP BY DATE(h.timestamp), h.reviewer_id
    HAVING SUM((h.status = 'Accepted'::submission_status)::int) <> 0
        OR SUM((h.status = 'Denied'::submission_status)::int) <> 0
        OR SUM((h.status = 'UnderConsideration'::submission_status)::int) <> 0;

    INSERT INTO public.submission_daily_level_stats (list_id,
        day,
        level_id,
        submitted,
        accepted,
        denied,
        under_consideration,
        reviewed,
        reviewed_via_queue,
        reviewed_outside_queue
    )
    WITH hist AS (
        SELECT
            DATE(h.timestamp) AS day,
            h.submission_id,
            h.reviewer_id, s.level_id,
            h.status,
            h.reviewed_via_claim,
            h.timestamp,
            h.id,
            CASE
                WHEN h.status = 'Pending'::submission_status
                    AND LAG(h.status) OVER (
                        PARTITION BY h.submission_id
                        ORDER BY h.timestamp, h.id
                    ) = 'Pending'::submission_status
                THEN 0
                ELSE 1
            END AS pending_kept
        FROM (SELECT * FROM public.submission_history WHERE list_id = target_list_id) AS h
        INNER JOIN (SELECT * FROM public.submissions WHERE list_id = target_list_id) AS s ON s.id = h.submission_id
    ),
    totals AS (
        SELECT
            day,
            level_id,
            SUM(CASE WHEN status = 'Pending'::submission_status THEN pending_kept ELSE 0 END)::bigint AS submitted,
            SUM((status = 'Accepted'::submission_status AND (target_list_id = 1 OR reviewer_id IS NOT NULL))::int)::bigint AS accepted,
            SUM((status = 'Denied'::submission_status)::int)::bigint AS denied,
            SUM((status = 'UnderConsideration'::submission_status)::int)::bigint AS under_consideration,
            SUM(
                (status = 'Accepted'::submission_status AND (target_list_id = 1 OR reviewer_id IS NOT NULL))::int
                + (status = 'Denied'::submission_status)::int
                + (status = 'UnderConsideration'::submission_status)::int
            )::bigint AS reviewed,
            COUNT(*) FILTER (
                WHERE reviewed_via_claim IS TRUE
                    AND (status <> 'Accepted' OR target_list_id = 1 OR reviewer_id IS NOT NULL)
            ) AS reviewed_via_queue,
            COUNT(*) FILTER (
                WHERE reviewed_via_claim IS FALSE
                    AND (status <> 'Accepted' OR target_list_id = 1 OR reviewer_id IS NOT NULL)
            ) AS reviewed_outside_queue
        FROM hist
        GROUP BY day, level_id
    )
    SELECT target_list_id, day, level_id, submitted, accepted, denied, under_consideration, reviewed, reviewed_via_queue, reviewed_outside_queue
    FROM totals
    WHERE submitted <> 0
       OR accepted <> 0
       OR denied <> 0
       OR under_consideration <> 0
       OR reviewed <> 0;
END;
$function$;

CREATE OR REPLACE FUNCTION public.merge_users(p_primary_user uuid, p_secondary_user uuid)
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
        (list_id, day, reviewer_id, accepted, denied, under_consideration, reviewed, reviewed_via_queue, reviewed_outside_queue)
    SELECT list_id, day, p_primary_user, accepted, denied, under_consideration, reviewed, reviewed_via_queue, reviewed_outside_queue
    FROM public.submission_daily_reviewer_stats
    WHERE reviewer_id = p_secondary_user
    ON CONFLICT (list_id, day, reviewer_id) DO UPDATE
    SET accepted = stats.accepted + EXCLUDED.accepted,
        denied = stats.denied + EXCLUDED.denied,
        under_consideration = stats.under_consideration + EXCLUDED.under_consideration,
        reviewed = stats.reviewed + EXCLUDED.reviewed,
        reviewed_via_queue = stats.reviewed_via_queue + EXCLUDED.reviewed_via_queue,
        reviewed_outside_queue = stats.reviewed_outside_queue + EXCLUDED.reviewed_outside_queue;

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

