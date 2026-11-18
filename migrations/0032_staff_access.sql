-- Version 31 is reserved by the separate, unpublished recurring-billing work.
-- Staff access reuses IAM identities but never customer sessions or memberships.
ALTER TABLE iam_sessions ADD COLUMN audience text NOT NULL DEFAULT 'customer'
    CHECK (audience IN ('customer','staff'));
CREATE TABLE iam_staff_access (
    user_id uuid PRIMARY KEY REFERENCES iam_users(id),
    role text NOT NULL CHECK (role='read_only_admin'),
    active boolean NOT NULL DEFAULT true,
    granted_at timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX iam_staff_sessions_user ON iam_sessions(user_id) WHERE audience='staff';
