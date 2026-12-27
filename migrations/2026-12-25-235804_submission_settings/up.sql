CREATE TABLE submission_settings (
    list_id SMALLINT PRIMARY KEY REFERENCES lists(id),
    id UUID NOT NULL UNIQUE DEFAULT gen_random_uuid(),
    full_queue_percentage SMALLINT NOT NULL DEFAULT 100 CHECK (full_queue_percentage BETWEEN 0 AND 100),
    priority_percentage SMALLINT NOT NULL DEFAULT 100 CHECK (priority_percentage BETWEEN 0 AND 100),
    enabled BOOLEAN NOT NULL DEFAULT TRUE,
    updated_by UUID REFERENCES users(id) ON UPDATE CASCADE ON DELETE SET NULL
);

INSERT INTO submission_settings (list_id, enabled, updated_by)
SELECT lists.id, COALESCE(latest.enabled, TRUE), latest.moderator
FROM lists
LEFT JOIN LATERAL (
    SELECT enabled, moderator
    FROM submissions_enabled
    WHERE list_id = lists.id
    ORDER BY created_at DESC, id DESC
    LIMIT 1
) AS latest ON TRUE;

ALTER TYPE audit_entity_type ADD VALUE 'SubmissionSettings';

DO $$
DECLARE
    definition TEXT := pg_get_functiondef('public.merge_users(uuid, uuid)'::regprocedure);
BEGIN
    EXECUTE replace(definition,
        'UPDATE public.submissions_enabled SET moderator = p_primary_user WHERE moderator = p_secondary_user;',
        'UPDATE public.submission_settings SET updated_by = p_primary_user WHERE updated_by = p_secondary_user;');
END $$;

DROP TABLE submissions_enabled;
