DROP MATERIALIZED VIEW clans_leaderboard;

CREATE MATERIALIZED VIEW clans_leaderboard AS
WITH completed_levels AS (
    SELECT DISTINCT r.list_id, cm.clan_id, r.level_id
    FROM records r JOIN users u ON u.id = r.submitted_by
    JOIN clan_members cm ON cm.user_id = r.submitted_by
    JOIN levels l ON (l.list_id, l.id) = (r.list_id, r.level_id)
    WHERE u.account_status <= 1 AND l.status IN ('MainList', 'Pending')
), level_points AS (
    SELECT c.list_id, c.clan_id, COALESCE(SUM(l.points), 0)::integer AS level_points
    FROM completed_levels c JOIN levels l ON (l.list_id, l.id) = (c.list_id, c.level_id)
    GROUP BY c.list_id, c.clan_id
), hardest_position AS (
    SELECT c.list_id, c.clan_id, MIN(l.position) AS position
    FROM completed_levels c JOIN levels l ON (l.list_id, l.id) = (c.list_id, c.level_id)
    GROUP BY c.list_id, c.clan_id
), hardest AS (
    SELECT hp.list_id, hp.clan_id, hp.position, l.id AS level_id
    FROM hardest_position hp JOIN levels l
      ON l.list_id = hp.list_id AND l.position = hp.position AND l.status = 'MainList'
), level_count AS (
    SELECT list_id, clan_id, COUNT(*) AS c FROM completed_levels GROUP BY list_id, clan_id
), user_count AS (
    SELECT clan_id, COUNT(*) AS c FROM clan_members GROUP BY clan_id
)
SELECT lp.list_id,
       RANK() OVER (PARTITION BY lp.list_id ORDER BY lp.level_points DESC)::integer AS rank,
       RANK() OVER (PARTITION BY lp.list_id ORDER BY COALESCE(lc.c, 0) DESC)::integer AS extremes_rank,
       RANK() OVER (PARTITION BY lp.list_id ORDER BY h.position)::integer AS hardest_rank,
       lp.clan_id, lp.level_points, COALESCE(uc.c, 0)::integer AS members_count,
       h.level_id AS hardest, COALESCE(lc.c, 0)::integer AS extremes
FROM level_points lp
LEFT JOIN hardest h ON (h.list_id, h.clan_id) = (lp.list_id, lp.clan_id)
LEFT JOIN level_count lc ON (lc.list_id, lc.clan_id) = (lp.list_id, lp.clan_id)
LEFT JOIN user_count uc ON uc.clan_id = lp.clan_id;

CREATE UNIQUE INDEX clans_leaderboard_rank_idx ON clans_leaderboard (list_id, rank, clan_id);
