CREATE TABLE submissions_enabled (
    list_id SMALLINT NOT NULL REFERENCES lists(id),
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    enabled BOOLEAN NOT NULL,
    moderator UUID NOT NULL REFERENCES users(id) ON UPDATE CASCADE ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT clock_timestamp(),
    UNIQUE (list_id, id)
);

CREATE TRIGGER a_keep_list_id BEFORE UPDATE OF list_id ON submissions_enabled
    FOR EACH ROW EXECUTE FUNCTION keep_list_id();

INSERT INTO submissions_enabled (list_id, enabled, moderator)
SELECT list_id, enabled, updated_by
FROM submission_settings
WHERE updated_by IS NOT NULL;

DO $$
DECLARE
    definition TEXT := pg_get_functiondef('public.merge_users(uuid, uuid)'::regprocedure);
BEGIN
    EXECUTE replace(definition,
        'UPDATE public.submission_settings SET updated_by = p_primary_user WHERE updated_by = p_secondary_user;',
        'UPDATE public.submissions_enabled SET moderator = p_primary_user WHERE moderator = p_secondary_user;');
END $$;

DROP TABLE submission_settings;

DELETE FROM audit_logs WHERE entity_type::text = 'SubmissionSettings';
ALTER TABLE audit_logs ALTER COLUMN entity_type TYPE text USING entity_type::text;
DROP TYPE audit_entity_type;
CREATE TYPE audit_entity_type AS ENUM (
    'User', 'Level', 'Record', 'Pack', 'Role', 'Permission', 'Bounty',
    'LevelCustomCopy', 'SubmissionStatus', 'Clan', 'Shift', 'LevelCreator',
    'LevelNote', 'LevelUpdate', 'PackTier', 'RoleUser', 'ClanMember', 'Tag', 'LevelTag', 'UserBan'
);
ALTER TABLE audit_logs ALTER COLUMN entity_type TYPE audit_entity_type USING entity_type::audit_entity_type;
