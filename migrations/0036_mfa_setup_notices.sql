-- Notification only: authenticator seeds and recovery codes never enter email.
ALTER TABLE iam_mail_outbox DROP CONSTRAINT iam_mail_outbox_kind_check;
ALTER TABLE iam_mail_outbox ADD CONSTRAINT iam_mail_outbox_kind_check
 CHECK(kind IN ('verify_email','invitation','billing_payment_failed','mfa_enrolled'));
CREATE TABLE iam_mfa_setup_notices (
 outbox_id uuid PRIMARY KEY REFERENCES iam_mail_outbox(id),
 user_id uuid NOT NULL REFERENCES iam_users(id),
 created_at timestamptz NOT NULL DEFAULT now()
);
CREATE TRIGGER iam_mfa_setup_notices_retained BEFORE UPDATE OR DELETE ON iam_mfa_setup_notices
 FOR EACH ROW EXECUTE FUNCTION commercial_append_only();
