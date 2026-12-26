DROP TABLE submission_claim_settings;

DELETE FROM audit_logs WHERE entity_type::text = 'SubmissionClaimSettings';
ALTER TABLE audit_logs ALTER COLUMN entity_type TYPE text USING entity_type::text;
DROP TYPE audit_entity_type;
CREATE TYPE audit_entity_type AS ENUM (
    'User', 'Level', 'Record', 'Pack', 'Role', 'Permission', 'Bounty',
    'LevelCustomCopy', 'SubmissionStatus', 'Clan', 'Shift', 'LevelCreator',
    'LevelNote', 'LevelUpdate', 'PackTier', 'RoleUser', 'ClanMember', 'Tag', 'LevelTag', 'UserBan'
);
ALTER TABLE audit_logs ALTER COLUMN entity_type TYPE audit_entity_type USING entity_type::audit_entity_type;
