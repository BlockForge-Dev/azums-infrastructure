-- RPC-shaped fixture replay only. No live source, customer attribution or credit.
CREATE TABLE base_fixture_streams (
 id uuid PRIMARY KEY,
 organization_id uuid NOT NULL REFERENCES organizations(id),
 environment text NOT NULL CHECK(environment IN ('local','sandbox')),
 name text NOT NULL,
 watch_accounts jsonb NOT NULL,
 anchor_block bigint NOT NULL CHECK(anchor_block>=0),
 anchor_hash text NOT NULL,
 current_block bigint NOT NULL CHECK(current_block>=0),
 current_hash text NOT NULL,
 finalized_block bigint,
 safe_block bigint,
 revision bigint NOT NULL DEFAULT 0 CHECK(revision>=0),
 paused boolean NOT NULL DEFAULT false,
 control_revision bigint NOT NULL DEFAULT 0,
 last_error text,
 created_by uuid NOT NULL REFERENCES iam_users(id),
 request_id uuid NOT NULL,
 created_at timestamptz NOT NULL DEFAULT now(),
 updated_at timestamptz NOT NULL DEFAULT now(),
 UNIQUE(organization_id,id),
 CHECK(current_block>=anchor_block),
 CHECK(finalized_block IS NULL OR finalized_block BETWEEN anchor_block AND current_block),
 CHECK(safe_block IS NULL OR safe_block BETWEEN anchor_block AND current_block),
 CHECK(finalized_block IS NULL OR (safe_block IS NOT NULL AND safe_block>=finalized_block))
);
CREATE TABLE base_fixture_pages (
 id uuid PRIMARY KEY,
 organization_id uuid NOT NULL,
 stream_id uuid NOT NULL,
 idempotency_hash text NOT NULL,
 input_digest text NOT NULL,
 payload jsonb NOT NULL,
 state text NOT NULL DEFAULT 'queued' CHECK(state IN ('queued','applied','rejected')),
 error_code text,
 result jsonb,
 created_by uuid NOT NULL REFERENCES iam_users(id),
 actor_key_id uuid REFERENCES iam_api_keys(id),
 request_id uuid NOT NULL,
 created_at timestamptz NOT NULL DEFAULT now(),
 processed_at timestamptz,
 UNIQUE(organization_id,id),
 UNIQUE(organization_id,stream_id,idempotency_hash),
 FOREIGN KEY(organization_id,stream_id) REFERENCES base_fixture_streams(organization_id,id),
 CHECK((state='queued')=(processed_at IS NULL)),
 CHECK((state='rejected')=(error_code IS NOT NULL))
);
CREATE UNIQUE INDEX base_one_pending_page ON base_fixture_pages(organization_id,stream_id) WHERE state='queued';
CREATE TABLE base_fixture_blocks (
 organization_id uuid NOT NULL,
 stream_id uuid NOT NULL,
 blockhash text NOT NULL,
 block_number bigint NOT NULL,
 parent_number bigint NOT NULL,
 parent_hash text NOT NULL,
 content_digest text NOT NULL,
 decoded_block jsonb NOT NULL,
 active boolean NOT NULL DEFAULT true,
 finality text NOT NULL CHECK(finality IN ('unsafe_fixture','safe_fixture','finalized_fixture')),
 first_page_id uuid NOT NULL REFERENCES base_fixture_pages(id),
 PRIMARY KEY(organization_id,stream_id,blockhash),
 FOREIGN KEY(organization_id,stream_id) REFERENCES base_fixture_streams(organization_id,id)
);
CREATE UNIQUE INDEX base_one_canonical_slot ON base_fixture_blocks(organization_id,stream_id,block_number) WHERE active;
CREATE TABLE base_fixture_inclusions (
 organization_id uuid NOT NULL,
 stream_id uuid NOT NULL,
 blockhash text NOT NULL,
 event_key text NOT NULL,
 event jsonb NOT NULL,
 PRIMARY KEY(organization_id,stream_id,blockhash,event_key),
 FOREIGN KEY(organization_id,stream_id,blockhash) REFERENCES base_fixture_blocks(organization_id,stream_id,blockhash)
);
CREATE TABLE base_fixture_transactions (
 organization_id uuid NOT NULL,stream_id uuid NOT NULL,blockhash text NOT NULL,
 transaction_hash text NOT NULL,sender text NOT NULL,nonce text NOT NULL,observation jsonb NOT NULL,
 PRIMARY KEY(organization_id,stream_id,blockhash,transaction_hash),
 FOREIGN KEY(organization_id,stream_id,blockhash) REFERENCES base_fixture_blocks(organization_id,stream_id,blockhash)
);
CREATE INDEX base_sender_nonce ON base_fixture_transactions(organization_id,stream_id,sender,nonce);
CREATE INDEX base_event_identity ON base_fixture_inclusions(organization_id,stream_id,event_key);
CREATE FUNCTION base_fixture_guard() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
 IF TG_OP='DELETE' THEN RAISE EXCEPTION 'Base fixture evidence is retained'; END IF;
 IF TG_TABLE_NAME='base_fixture_streams' THEN
  IF (to_jsonb(NEW)-'current_block'-'current_hash'-'finalized_block'-'safe_block'-'revision'-'paused'-'control_revision'-'last_error'-'updated_at') IS DISTINCT FROM
     (to_jsonb(OLD)-'current_block'-'current_hash'-'finalized_block'-'safe_block'-'revision'-'paused'-'control_revision'-'last_error'-'updated_at') THEN RAISE EXCEPTION 'stream configuration is immutable'; END IF;
  IF NEW.revision<OLD.revision OR NEW.control_revision<OLD.control_revision OR (OLD.finalized_block IS NOT NULL AND (NEW.finalized_block IS NULL OR NEW.finalized_block<OLD.finalized_block)) THEN RAISE EXCEPTION 'stream revision/finality cannot regress'; END IF;
 ELSIF TG_TABLE_NAME='base_fixture_pages' THEN
  IF OLD.state<>'queued' OR NEW.state='queued' OR (to_jsonb(NEW)-'state'-'error_code'-'result'-'processed_at') IS DISTINCT FROM (to_jsonb(OLD)-'state'-'error_code'-'result'-'processed_at') THEN RAISE EXCEPTION 'page input/final outcome is immutable'; END IF;
 ELSIF TG_TABLE_NAME='base_fixture_blocks' THEN
  IF (to_jsonb(NEW)-'active'-'finality') IS DISTINCT FROM (to_jsonb(OLD)-'active'-'finality') OR (OLD.finality='finalized_fixture' AND (NOT NEW.active OR NEW.finality<>'finalized_fixture')) THEN RAISE EXCEPTION 'block content/finalized ancestry is immutable'; END IF;
 ELSE RAISE EXCEPTION 'transfer inclusion is immutable';
 END IF;
 RETURN NEW;
END;
$$;
CREATE TRIGGER base_stream_guard BEFORE UPDATE OR DELETE ON base_fixture_streams FOR EACH ROW EXECUTE FUNCTION base_fixture_guard();
CREATE TRIGGER base_page_guard BEFORE UPDATE OR DELETE ON base_fixture_pages FOR EACH ROW EXECUTE FUNCTION base_fixture_guard();
CREATE TRIGGER base_block_guard BEFORE UPDATE OR DELETE ON base_fixture_blocks FOR EACH ROW EXECUTE FUNCTION base_fixture_guard();
CREATE TRIGGER base_inclusion_guard BEFORE UPDATE OR DELETE ON base_fixture_inclusions FOR EACH ROW EXECUTE FUNCTION base_fixture_guard();

CREATE TRIGGER base_transaction_guard BEFORE UPDATE OR DELETE ON base_fixture_transactions FOR EACH ROW EXECUTE FUNCTION base_fixture_guard();
