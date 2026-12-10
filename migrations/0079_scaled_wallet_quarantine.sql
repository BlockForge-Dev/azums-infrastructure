-- The runtime can quarantine a wallet without reading private resolution fields.
-- Connecting still requires exact provider evidence under the provisioner role.
CREATE OR REPLACE FUNCTION native_wallet_scale_enrollment_guard() RETURNS trigger LANGUAGE plpgsql SECURITY INVOKER AS $$
DECLARE field_name text;
BEGIN
 IF TG_OP='DELETE' THEN RAISE EXCEPTION 'scaled wallet enrollment history is retained'; END IF;
 IF (to_jsonb(NEW)-ARRAY['state','credential_id','attestation_sha256','attestation_cipher','provider_suborganization','provider_wallet','provider_customer_root','provider_activity','last_code','updated_at']) IS DISTINCT FROM
    (to_jsonb(OLD)-ARRAY['state','credential_id','attestation_sha256','attestation_cipher','provider_suborganization','provider_wallet','provider_customer_root','provider_activity','last_code','updated_at'])
 THEN RAISE EXCEPTION 'original scaled wallet context is immutable' USING ERRCODE='AW005'; END IF;
 FOREACH field_name IN ARRAY ARRAY['credential_id','attestation_sha256','attestation_cipher','provider_suborganization','provider_wallet','provider_customer_root','provider_activity'] LOOP
  IF to_jsonb(OLD)->field_name<>'null'::jsonb AND to_jsonb(NEW)->field_name IS DISTINCT FROM to_jsonb(OLD)->field_name
  THEN RAISE EXCEPTION 'original scaled wallet identity cannot be replaced' USING ERRCODE='AW005'; END IF;
 END LOOP;
 IF NOT(NEW.state=OLD.state OR OLD.state='awaiting_credential' AND NEW.state='awaiting_manual_approval'
   OR OLD.state='awaiting_manual_approval' AND NEW.state='connected' OR OLD.state='connected' AND NEW.state='quarantined')
 THEN RAISE EXCEPTION 'scaled wallet state transition forbidden' USING ERRCODE='AW005'; END IF;

 IF OLD.state IN ('connected','quarantined') THEN
  IF ROW(NEW.provider_suborganization,NEW.provider_wallet,NEW.provider_customer_root,NEW.provider_activity) IS DISTINCT FROM
     ROW(OLD.provider_suborganization,OLD.provider_wallet,OLD.provider_customer_root,OLD.provider_activity)
  THEN RAISE EXCEPTION 'original scaled wallet identity cannot be replaced' USING ERRCODE='AW005'; END IF;
 ELSIF NEW.state='connected' THEN
  IF NOT EXISTS(SELECT 1 FROM native_wallet_scale_resolutions r WHERE r.organization_id=NEW.organization_id AND r.job_id=NEW.id
    AND r.provider_child=NEW.provider_suborganization AND r.provider_wallet=NEW.provider_wallet
    AND r.customer_root=NEW.provider_customer_root AND r.provider_activity=NEW.provider_activity)
  THEN RAISE EXCEPTION 'verified scaled wallet resolution required' USING ERRCODE='AW005'; END IF;
 ELSIF NEW.provider_suborganization IS NOT NULL OR NEW.provider_wallet IS NOT NULL OR NEW.provider_customer_root IS NOT NULL OR NEW.provider_activity IS NOT NULL THEN
  RAISE EXCEPTION 'unverified provider identity cannot attach to scaled wallet' USING ERRCODE='AW005';
 END IF;
 RETURN NEW;
END $$;
