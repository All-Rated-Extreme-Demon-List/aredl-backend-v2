ALTER TABLE merge_requests
    DROP CONSTRAINT merge_requests_primary_user_key,
    ADD CONSTRAINT merge_requests_primary_user_secondary_user_key UNIQUE (primary_user, secondary_user);

CREATE UNIQUE INDEX merge_requests_pending_primary_user_key
    ON merge_requests (primary_user)
    WHERE NOT is_rejected;
