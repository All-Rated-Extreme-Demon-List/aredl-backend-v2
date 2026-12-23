DROP MATERIALIZED VIEW clans_leaderboard;

CREATE MATERIALIZED VIEW clans_leaderboard AS
WITH completed_levels AS (
    SELECT DISTINCT r.list_id, cm.clan_id, r.level_id, l.points, l.position
    FROM records r
    JOIN users u ON u.id = r.submitted_by
    JOIN clan_members cm ON cm.user_id = r.submitted_by
    JOIN levels l ON (l.list_id, l.id) = (r.list_id, r.level_id)
    WHERE u.account_status <= 1 AND l.status IN ('MainList', 'Pending')
), clan_levels AS (
    SELECT list_id, clan_id,
           COALESCE(SUM(points), 0)::integer AS level_points,
           MIN(position) AS position,
           COUNT(*) AS extremes
    FROM completed_levels
    GROUP BY list_id, clan_id
), user_count AS (
    SELECT clan_id, COUNT(*) AS members_count
    FROM clan_members
    GROUP BY clan_id
)
SELECT cl.list_id,
       RANK() OVER (PARTITION BY cl.list_id ORDER BY cl.level_points DESC)::integer AS rank,
       RANK() OVER (PARTITION BY cl.list_id ORDER BY cl.extremes DESC)::integer AS extremes_rank,
       RANK() OVER (PARTITION BY cl.list_id ORDER BY h.position)::integer AS hardest_rank,
       cl.clan_id, cl.level_points, COALESCE(uc.members_count, 0)::integer AS members_count,
       h.id AS hardest, cl.extremes::integer AS extremes
FROM clan_levels cl
LEFT JOIN levels h ON (h.list_id, h.position) = (cl.list_id, cl.position) AND h.status = 'MainList'
LEFT JOIN user_count uc ON uc.clan_id = cl.clan_id;

CREATE UNIQUE INDEX clans_leaderboard_rank_idx ON clans_leaderboard (list_id, rank, clan_id);
