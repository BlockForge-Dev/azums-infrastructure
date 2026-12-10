-- A failed finalized original consumes its nonce and network fee, not a successful
-- payment allowance. Missing/contradictory evidence never enters this state.
ALTER TABLE native_transfers DROP CONSTRAINT native_transfers_state_check;
ALTER TABLE native_transfers ADD CONSTRAINT native_transfers_state_check CHECK(state IN ('awaiting_signature','signing','signing_unknown','signed','dispatching','unknown_outcome','finalized','finalized_failed','cancelled_unsigned','expired_unsigned'));
ALTER TABLE native_transfers ADD CONSTRAINT native_transfer_terminal_evidence CHECK(state NOT IN ('finalized','finalized_failed') OR (signature_cipher IS NOT NULL AND finalized_evidence IS NOT NULL));
ALTER TABLE native_transfers ADD CONSTRAINT native_transfer_failed_evidence CHECK(state<>'finalized_failed' OR (
 (finalized_evidence::jsonb)->>'execution_outcome'='failed' AND
 (finalized_evidence::jsonb)->>'amount_raw'='0' AND
 (finalized_evidence::jsonb)->>'transaction_id'=transaction_id
) IS TRUE);
DROP INDEX native_solana_unsettled;
CREATE UNIQUE INDEX native_solana_unsettled ON native_transfers(wallet_id) WHERE network='solana_devnet' AND state NOT IN ('finalized','finalized_failed','cancelled_unsigned','expired_unsigned');
CREATE OR REPLACE FUNCTION native_transfer_retention() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE k text;
BEGIN
 IF TG_OP='DELETE' THEN RAISE EXCEPTION 'native transfer evidence is retained'; END IF;
 IF (to_jsonb(NEW)-ARRAY['state','signing_attempts','dispatch_attempts','signature_cipher','transaction_id','finalized_evidence','updated_at']) IS DISTINCT FROM
    (to_jsonb(OLD)-ARRAY['state','signing_attempts','dispatch_attempts','signature_cipher','transaction_id','finalized_evidence','updated_at']) THEN RAISE EXCEPTION 'original native intent cannot change'; END IF;
 IF NEW.signing_attempts<OLD.signing_attempts OR NEW.dispatch_attempts<OLD.dispatch_attempts THEN RAISE EXCEPTION 'native dispatch fences cannot reset'; END IF;
 FOREACH k IN ARRAY ARRAY['signature_cipher','transaction_id','finalized_evidence'] LOOP
  IF to_jsonb(OLD)->k<>'null'::jsonb AND (to_jsonb(NEW)->k) IS DISTINCT FROM (to_jsonb(OLD)->k) THEN RAISE EXCEPTION 'original native result cannot change'; END IF;
 END LOOP;
 IF NOT (NEW.state=OLD.state OR
  OLD.state='awaiting_signature' AND NEW.state IN ('signing','signed','cancelled_unsigned','expired_unsigned') OR
  OLD.state='signing' AND NEW.state IN ('signing_unknown','signed') OR
  OLD.state='signing_unknown' AND NEW.state='signed' OR
  OLD.state='signed' AND NEW.state IN ('dispatching','finalized','finalized_failed') OR
  OLD.state='dispatching' AND NEW.state IN ('unknown_outcome','finalized','finalized_failed') OR
  OLD.state='unknown_outcome' AND NEW.state IN ('finalized','finalized_failed')) THEN RAISE EXCEPTION 'invalid native financial transition'; END IF;
 RETURN NEW;
END; $$;
-- Retain the original nonce index: an included reverted transaction consumed it.
CREATE OR REPLACE FUNCTION native_transfer_retention() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE k text;
BEGIN
 IF TG_OP='DELETE' THEN RAISE EXCEPTION 'native transfer evidence is retained'; END IF;
 IF (to_jsonb(NEW)-ARRAY['state','signing_attempts','dispatch_attempts','signature_cipher','transaction_id','finalized_evidence','updated_at']) IS DISTINCT FROM
    (to_jsonb(OLD)-ARRAY['state','signing_attempts','dispatch_attempts','signature_cipher','transaction_id','finalized_evidence','updated_at']) THEN RAISE EXCEPTION 'original native intent cannot change'; END IF;
 IF NEW.signing_attempts<OLD.signing_attempts OR NEW.dispatch_attempts<OLD.dispatch_attempts THEN RAISE EXCEPTION 'native dispatch fences cannot reset'; END IF;
 FOREACH k IN ARRAY ARRAY['signature_cipher','transaction_id','finalized_evidence'] LOOP
  IF to_jsonb(OLD)->k<>'null'::jsonb AND (to_jsonb(NEW)->k) IS DISTINCT FROM (to_jsonb(OLD)->k) THEN RAISE EXCEPTION 'original native result cannot change'; END IF;
 END LOOP;
 IF NOT (NEW.state=OLD.state OR
  OLD.state='awaiting_signature' AND NEW.state IN ('signing','signed','cancelled_unsigned','expired_unsigned') OR
  OLD.state='signing' AND NEW.state IN ('signing_unknown','signed') OR
  OLD.state='signing_unknown' AND NEW.state='signed' OR
  OLD.state='signed' AND NEW.state IN ('dispatching','finalized','finalized_failed') OR
  OLD.state='dispatching' AND NEW.state IN ('unknown_outcome','finalized','finalized_failed') OR
  OLD.state='unknown_outcome' AND NEW.state IN ('finalized','finalized_failed')) THEN RAISE EXCEPTION 'invalid native financial transition'; END IF;
 RETURN NEW;
END; $$;
