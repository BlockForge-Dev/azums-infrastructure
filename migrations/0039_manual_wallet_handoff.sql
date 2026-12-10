-- Customer passkey handoff for a manually approved one-off creation. No new
-- provider privilege, signing path or financial execution is enabled.
ALTER TABLE native_wallet_enrollments ADD COLUMN manual_attempt_id uuid UNIQUE;
ALTER TABLE native_wallet_enrollments ADD COLUMN manual_parent uuid;
ALTER TABLE native_wallet_enrollments ADD COLUMN manual_scope_sha256 text;
ALTER TABLE native_wallet_enrollments ADD CONSTRAINT native_manual_context CHECK(
 (manual_attempt_id IS NULL AND manual_parent IS NULL AND manual_scope_sha256 IS NULL) OR
 (manual_attempt_id IS NOT NULL AND manual_parent IS NOT NULL AND manual_scope_sha256 IS NOT NULL AND manual_scope_sha256 ~ '^[0-9a-f]{64}$'));
ALTER TABLE native_wallet_enrollments ADD CONSTRAINT native_manual_credential_ready CHECK(
 state<>'awaiting_manual_approval' OR (manual_attempt_id IS NOT NULL AND credential_id IS NOT NULL AND attestation_sha256 IS NOT NULL AND attestation_cipher IS NOT NULL));
ALTER TABLE native_wallet_enrollments DROP CONSTRAINT native_wallet_enrollments_state_check;
ALTER TABLE native_wallet_enrollments ADD CONSTRAINT native_wallet_enrollments_state_check CHECK(
 state IN ('awaiting_credential','awaiting_manual_approval','dispatching','unknown_outcome','connected','quarantined','expired','cancelled_authorization'));

CREATE OR REPLACE FUNCTION native_enrollment_guard() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE k text;
BEGIN
 IF TG_OP='DELETE' THEN RAISE EXCEPTION 'native enrollment history is retained'; END IF;
 IF (to_jsonb(NEW)-ARRAY['state','credential_id','attestation_sha256','attestation_cipher','approval_id','dispatch_attempts','provider_suborganization','provider_wallet','provider_customer_root','provider_activity','last_code','updated_at']) IS DISTINCT FROM
    (to_jsonb(OLD)-ARRAY['state','credential_id','attestation_sha256','attestation_cipher','approval_id','dispatch_attempts','provider_suborganization','provider_wallet','provider_customer_root','provider_activity','last_code','updated_at'])
 THEN RAISE EXCEPTION 'original native enrollment context is immutable'; END IF;
 FOREACH k IN ARRAY ARRAY['credential_id','attestation_sha256','attestation_cipher','approval_id','provider_suborganization','provider_wallet','provider_customer_root','provider_activity'] LOOP
  IF to_jsonb(OLD)->k <> 'null'::jsonb AND (to_jsonb(NEW)->k) IS DISTINCT FROM (to_jsonb(OLD)->k)
  THEN RAISE EXCEPTION 'native provider or customer identity cannot be replaced'; END IF;
 END LOOP;
 IF NEW.manual_attempt_id IS NOT NULL AND (NEW.dispatch_attempts<>0 OR NEW.approval_id IS NOT NULL OR NEW.state IN ('dispatching','unknown_outcome'))
 THEN RAISE EXCEPTION 'manual handoff cannot use application provisioning'; END IF;
 IF NEW.manual_attempt_id IS NULL AND NEW.state='awaiting_manual_approval'
 THEN RAISE EXCEPTION 'manual handoff requires an immutable original attempt'; END IF;
 IF NEW.dispatch_attempts<OLD.dispatch_attempts OR NEW.dispatch_attempts>OLD.dispatch_attempts+1
 THEN RAISE EXCEPTION 'native creation dispatch cannot be reset'; END IF;
 IF NOT (NEW.state=OLD.state OR
   OLD.state='awaiting_credential' AND NEW.state IN ('dispatching','awaiting_manual_approval','expired','cancelled_authorization') OR
   OLD.state='awaiting_manual_approval' AND NEW.state IN ('connected','quarantined','expired','cancelled_authorization') OR
   OLD.state='dispatching' AND NEW.state IN ('unknown_outcome','connected','quarantined') OR
   OLD.state='unknown_outcome' AND NEW.state IN ('connected','quarantined') OR
   OLD.state='connected' AND NEW.state='quarantined')
 THEN RAISE EXCEPTION 'native enrollment transition forbidden'; END IF;
 IF NEW.manual_attempt_id IS NOT NULL AND NEW.state='connected' AND NOT EXISTS(
   SELECT 1 FROM turnkey_oneoff_resolutions r WHERE r.attempt_id=NEW.manual_attempt_id
    AND r.organization_id=NEW.organization_id AND r.enrollment_id=NEW.id
    AND r.provider_child=NEW.provider_suborganization AND r.provider_wallet=NEW.provider_wallet
    AND r.provider_activity=NEW.provider_activity)
 THEN RAISE EXCEPTION 'verified original manual resolution required'; END IF;
 IF OLD.dispatch_attempts=1 AND NEW.dispatch_attempts<>1 THEN RAISE EXCEPTION 'native creation is never retried'; END IF;
 RETURN NEW;
END; $$;

CREATE TABLE turnkey_oneoff_watchdog_ticks (
 id uuid PRIMARY KEY,
 observed_at timestamptz NOT NULL DEFAULT clock_timestamp()
);
CREATE TRIGGER turnkey_oneoff_watchdog_retention BEFORE UPDATE OR DELETE ON turnkey_oneoff_watchdog_ticks
 FOR EACH ROW EXECUTE FUNCTION native_provider_append_only();

ALTER TABLE turnkey_oneoff_creations ADD CONSTRAINT turnkey_oneoff_tenant_identity UNIQUE(organization_id,id);
ALTER TABLE turnkey_oneoff_creations ADD COLUMN provider_root uuid;
CREATE FUNCTION turnkey_oneoff_root_immutable() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
 IF NEW.provider_root IS DISTINCT FROM OLD.provider_root THEN RAISE EXCEPTION 'original provider device owner cannot change'; END IF;
 RETURN NEW;
END; $$;
CREATE TRIGGER turnkey_oneoff_root_original BEFORE UPDATE ON turnkey_oneoff_creations
 FOR EACH ROW EXECUTE FUNCTION turnkey_oneoff_root_immutable();
CREATE TABLE turnkey_oneoff_resolutions (
 attempt_id uuid PRIMARY KEY,
 organization_id uuid NOT NULL,
 enrollment_id uuid NOT NULL UNIQUE,
 provider_activity uuid NOT NULL UNIQUE,
 provider_child uuid NOT NULL UNIQUE,
 provider_wallet uuid NOT NULL UNIQUE,
 response_sha256 text NOT NULL CHECK(response_sha256 ~ '^[0-9a-f]{64}$'),
 control_sha256 text NOT NULL CHECK(control_sha256 ~ '^[0-9a-f]{64}$'),
 after_child_ids jsonb NOT NULL CHECK(jsonb_typeof(after_child_ids)='array'),
 after_sha256 text NOT NULL CHECK(after_sha256 ~ '^[0-9a-f]{64}$'),
 device_evidence_sha256 text NOT NULL CHECK(device_evidence_sha256 ~ '^[0-9a-f]{64}$'),
 observed_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 FOREIGN KEY(organization_id,attempt_id) REFERENCES turnkey_oneoff_creations(organization_id,id),
 FOREIGN KEY(organization_id,enrollment_id) REFERENCES native_wallet_enrollments(organization_id,id)
);
CREATE TRIGGER turnkey_oneoff_resolution_retention BEFORE UPDATE OR DELETE ON turnkey_oneoff_resolutions
 FOR EACH ROW EXECUTE FUNCTION native_provider_append_only();
CREATE FUNCTION turnkey_oneoff_resolution_binding() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
 PERFORM 1 FROM turnkey_oneoff_creations WHERE id=NEW.attempt_id FOR UPDATE;
 IF NOT EXISTS(SELECT 1 FROM turnkey_oneoff_creations g JOIN native_wallet_enrollments e
   ON e.manual_attempt_id=g.id AND e.organization_id=g.organization_id AND e.created_by=g.owner_id AND e.manual_parent=g.provider_parent
   WHERE g.id=NEW.attempt_id AND g.organization_id=NEW.organization_id AND g.dispatch_attempts=1
    AND g.state IN ('reserved','unknown') AND e.id=NEW.enrollment_id AND e.state='awaiting_manual_approval')
 THEN RAISE EXCEPTION 'resolution must bind the original consumed customer handoff'; END IF;
 RETURN NEW;
END; $$;
CREATE TRIGGER turnkey_oneoff_resolution_original BEFORE INSERT ON turnkey_oneoff_resolutions
 FOR EACH ROW EXECUTE FUNCTION turnkey_oneoff_resolution_binding();
