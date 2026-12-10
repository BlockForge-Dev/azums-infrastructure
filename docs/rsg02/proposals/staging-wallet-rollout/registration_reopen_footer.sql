CREATE FUNCTION guard_turnkey_registration_reopen_commit() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
 IF NOT EXISTS(SELECT 1 FROM turnkey_continuation_approvals a WHERE a.id=NEW.replacement_approval_id
 AND a.candidate_id=NEW.replacement_candidate_id AND a.organization_id=NEW.organization_id
 AND a.founder_approval_sha256=NEW.founder_approval_sha256)
 THEN RAISE EXCEPTION 'registration restart and new approval must commit together'; END IF;
 RETURN NULL;
END $$;
CREATE CONSTRAINT TRIGGER turnkey_registration_reopen_commit AFTER INSERT ON turnkey_registration_reopens
 DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION guard_turnkey_registration_reopen_commit();

CREATE OR REPLACE FUNCTION turnkey_preparation_candidate_usable(candidate uuid)
RETURNS boolean LANGUAGE sql VOLATILE AS $$
 SELECT NOT EXISTS(SELECT 1 FROM turnkey_preparation_abandonments WHERE prior_candidate_id=candidate)
 AND NOT EXISTS(SELECT 1 FROM turnkey_registration_reopens WHERE prior_candidate_id=candidate);
$$;
CREATE FUNCTION guard_reopened_registration_retained() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
 IF OLD.manual_attempt_id IS NOT NULL AND EXISTS(SELECT 1 FROM turnkey_registration_reopens WHERE prior_candidate_id=OLD.manual_attempt_id)
 AND to_jsonb(NEW) IS DISTINCT FROM to_jsonb(OLD)
 THEN RAISE EXCEPTION 'reopened registration history remains unchanged'; END IF;
 RETURN NEW;
END $$;
CREATE TRIGGER native_reopened_registration_retained BEFORE UPDATE ON native_wallet_enrollments
 FOR EACH ROW EXECUTE FUNCTION guard_reopened_registration_retained();
