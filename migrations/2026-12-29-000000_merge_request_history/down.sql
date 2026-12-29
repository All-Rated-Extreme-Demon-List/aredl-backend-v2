DROP INDEX merge_requests_pending_primary_user_key;

DELETE FROM merge_requests
WHERE id NOT IN (
    SELECT DISTINCT ON (primary_user) id
    FROM merge_requests
    ORDER BY primary_user, is_rejected, updated_at DESC, id
);

ALTER TABLE merge_requests
    DROP CONSTRAINT merge_requests_primary_user_secondary_user_key,
    ADD CONSTRAINT merge_requests_primary_user_key UNIQUE (primary_user);
