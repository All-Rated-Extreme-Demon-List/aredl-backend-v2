DROP MATERIALIZED VIEW submission_totals;

CREATE MATERIALIZED VIEW submission_totals AS
SELECT li.id AS list_id, NULL::uuid AS level_id, COUNT(s.id) AS submissions,
       100.00::double precision AS percent_of_queue
FROM lists li LEFT JOIN submissions s ON s.list_id = li.id AND s.status IN ('Pending', 'UnderReview')
GROUP BY li.id
UNION ALL
SELECT list_id, level_id, COUNT(*),
       ROUND(COUNT(*) * 100.0 / SUM(COUNT(*)) OVER (PARTITION BY list_id), 2)::double precision
FROM submissions WHERE status IN ('Pending', 'UnderReview') GROUP BY list_id, level_id;
CREATE UNIQUE INDEX submission_totals_idx ON submission_totals (list_id, submissions DESC, level_id);
