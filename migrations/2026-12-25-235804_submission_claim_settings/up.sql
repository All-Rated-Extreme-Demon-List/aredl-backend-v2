CREATE TABLE submission_claim_settings (
    list_id SMALLINT PRIMARY KEY REFERENCES lists(id),
    id UUID NOT NULL UNIQUE DEFAULT gen_random_uuid(),
    full_queue_percentage SMALLINT NOT NULL DEFAULT 100 CHECK (full_queue_percentage BETWEEN 0 AND 100),
    priority_percentage SMALLINT NOT NULL DEFAULT 100 CHECK (priority_percentage BETWEEN 0 AND 100)
);

INSERT INTO submission_claim_settings (list_id) SELECT id FROM lists;

ALTER TYPE audit_entity_type ADD VALUE 'SubmissionClaimSettings';
