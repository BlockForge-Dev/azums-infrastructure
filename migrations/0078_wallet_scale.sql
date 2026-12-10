-- The staging bulk queue is separate from the retained single-wallet journals.
-- Tenant and platform budgets are explicit grants, with no default spend cap.
CREATE TABLE native_wallet_scale_limits (
 id uuid PRIMARY KEY,
 organization_id uuid NOT NULL REFERENCES organizations(id),
 starts_at timestamptz NOT NULL,
 expires_at timestamptz NOT NULL,
 max_wallets integer NOT NULL CHECK(max_wallets>0),
 max_provider_creations integer NOT NULL CHECK(max_provider_creations>0),
 CHECK(isfinite(starts_at) AND isfinite(expires_at) AND starts_at<expires_at),
 UNIQUE(organization_id,id)
);
CREATE INDEX native_wallet_scale_limit_window ON native_wallet_scale_limits(organization_id,starts_at,expires_at);

CREATE TABLE native_wallet_scale_provider_budgets (
 id uuid PRIMARY KEY,
 starts_at timestamptz NOT NULL,
 expires_at timestamptz NOT NULL,
 max_provider_creations integer NOT NULL CHECK(max_provider_creations>0),
 CHECK(isfinite(starts_at) AND isfinite(expires_at) AND starts_at<expires_at)
);
CREATE INDEX native_wallet_scale_budget_window ON native_wallet_scale_provider_budgets(starts_at,expires_at);

CREATE TABLE native_wallet_scale_batches (
 id uuid PRIMARY KEY,
 organization_id uuid NOT NULL REFERENCES organizations(id),
 actor_id uuid NOT NULL REFERENCES iam_users(id),
 idempotency_hash text NOT NULL CHECK(idempotency_hash ~ '^[a-f0-9]{64}$'),
 request_sha256 text NOT NULL CHECK(request_sha256 ~ '^[a-f0-9]{64}$'),
 created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 UNIQUE(organization_id,id),
 UNIQUE(organization_id,idempotency_hash)
);

CREATE TABLE native_wallet_scale_jobs (
 id uuid PRIMARY KEY,
 organization_id uuid NOT NULL,
 batch_id uuid NOT NULL,
 ownership_kind text NOT NULL CHECK(ownership_kind IN ('business_owned','customer_owned')),
 customer_reference text NOT NULL CHECK(customer_reference ~ '^[A-Za-z0-9_-]{2,80}$'),
 public_key text NOT NULL CHECK(public_key ~ '^04[0-9a-f]{128}$'),
 challenge text NOT NULL UNIQUE CHECK(challenge ~ '^[a-f0-9]{64}$'),
 expires_at timestamptz NOT NULL,
 credential_expires_at timestamptz NOT NULL,
 limit_id uuid NOT NULL,
 provider_budget_id uuid NOT NULL REFERENCES native_wallet_scale_provider_budgets(id),
 created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 UNIQUE(organization_id,id),
 UNIQUE(organization_id,customer_reference),
 FOREIGN KEY(organization_id,batch_id) REFERENCES native_wallet_scale_batches(organization_id,id),
 FOREIGN KEY(organization_id,limit_id) REFERENCES native_wallet_scale_limits(organization_id,id),
 CHECK(isfinite(created_at) AND isfinite(expires_at) AND isfinite(credential_expires_at)
   AND created_at<credential_expires_at AND credential_expires_at<=expires_at
   AND credential_expires_at-created_at<=interval '15 minutes')
);
CREATE INDEX native_wallet_scale_job_batch ON native_wallet_scale_jobs(organization_id,batch_id,created_at,id);
CREATE INDEX native_wallet_scale_job_limit ON native_wallet_scale_jobs(limit_id);
CREATE INDEX native_wallet_scale_job_budget ON native_wallet_scale_jobs(provider_budget_id);
CREATE INDEX native_wallet_scale_job_queue ON native_wallet_scale_jobs(created_at,id);

CREATE TABLE native_wallet_scale_dispatches (
 job_id uuid PRIMARY KEY,
 organization_id uuid NOT NULL,
 parent_id uuid NOT NULL,
 service_user_id uuid NOT NULL,
 limit_id uuid NOT NULL,
 provider_budget_id uuid NOT NULL REFERENCES native_wallet_scale_provider_budgets(id),
 approval_id uuid NOT NULL,
 approval_sha256 text NOT NULL CHECK(approval_sha256 ~ '^[a-f0-9]{64}$'),
 expires_at timestamptz NOT NULL,
 maximum_creations smallint NOT NULL CHECK(maximum_creations BETWEEN 1 AND 20),
 request_document text NOT NULL CHECK(octet_length(request_document) BETWEEN 2 AND 32768),
 request_sha256 text NOT NULL CHECK(request_sha256=encode(sha256(convert_to(request_document,'UTF8')),'hex')),
 public_key_sha256 text NOT NULL CHECK(public_key_sha256 ~ '^[a-f0-9]{64}$'),
 registration_sha256 text NOT NULL CHECK(registration_sha256 ~ '^[a-f0-9]{64}$'),
 created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 UNIQUE(organization_id,job_id),
 FOREIGN KEY(organization_id,job_id) REFERENCES native_wallet_scale_jobs(organization_id,id),
 FOREIGN KEY(organization_id,limit_id) REFERENCES native_wallet_scale_limits(organization_id,id),
 CHECK(isfinite(created_at) AND isfinite(expires_at) AND created_at<expires_at)
);
CREATE INDEX native_wallet_scale_dispatch_approval ON native_wallet_scale_dispatches(approval_id);
CREATE INDEX native_wallet_scale_dispatch_queue ON native_wallet_scale_dispatches(created_at,job_id);

CREATE TABLE native_wallet_scale_resolutions (
 job_id uuid PRIMARY KEY,
 organization_id uuid NOT NULL,
 provider_activity uuid NOT NULL UNIQUE,
 provider_child uuid NOT NULL UNIQUE,
 provider_wallet uuid NOT NULL UNIQUE,
 customer_root uuid NOT NULL,
 evidence_document text NOT NULL CHECK(octet_length(evidence_document) BETWEEN 2 AND 262144),
 evidence_sha256 text NOT NULL CHECK(evidence_sha256=encode(sha256(convert_to(evidence_document,'UTF8')),'hex')),
 created_at timestamptz NOT NULL DEFAULT clock_timestamp() CHECK(isfinite(created_at)),
 FOREIGN KEY(organization_id,job_id) REFERENCES native_wallet_scale_dispatches(organization_id,job_id)
);

DO $$
DECLARE table_name text;
BEGIN
 FOREACH table_name IN ARRAY ARRAY['native_wallet_scale_limits','native_wallet_scale_provider_budgets',
  'native_wallet_scale_batches','native_wallet_scale_jobs','native_wallet_scale_dispatches','native_wallet_scale_resolutions']
 LOOP
  EXECUTE format('REVOKE ALL ON %I FROM PUBLIC',table_name);
  EXECUTE format('CREATE TRIGGER native_wallet_scale_retention BEFORE UPDATE OR DELETE ON %I FOR EACH ROW EXECUTE FUNCTION native_financial_append_only()',table_name);
  EXECUTE format('CREATE TRIGGER native_wallet_scale_no_truncate BEFORE TRUNCATE ON %I FOR EACH STATEMENT EXECUTE FUNCTION native_financial_append_only()',table_name);
 END LOOP;
END $$;

CREATE FUNCTION native_wallet_scale_limit_guard() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
 PERFORM 1 FROM organizations WHERE id=NEW.organization_id FOR UPDATE;
 IF EXISTS(SELECT 1 FROM native_wallet_scale_limits l WHERE l.organization_id=NEW.organization_id
    AND l.starts_at<NEW.expires_at AND NEW.starts_at<l.expires_at)
 THEN RAISE EXCEPTION 'overlapping wallet scale limits' USING ERRCODE='AW003'; END IF;
 RETURN NEW;
END $$;
CREATE TRIGGER native_wallet_scale_limit_bound BEFORE INSERT ON native_wallet_scale_limits
 FOR EACH ROW EXECUTE FUNCTION native_wallet_scale_limit_guard();

CREATE FUNCTION native_wallet_scale_budget_guard() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
 PERFORM pg_advisory_xact_lock(hashtextextended('azums:wallet-scale:budget-windows',0));
 IF EXISTS(SELECT 1 FROM native_wallet_scale_provider_budgets b
    WHERE b.starts_at<NEW.expires_at AND NEW.starts_at<b.expires_at)
 THEN RAISE EXCEPTION 'overlapping platform wallet scale budgets' USING ERRCODE='AW003'; END IF;
 RETURN NEW;
END $$;
CREATE TRIGGER native_wallet_scale_budget_bound BEFORE INSERT ON native_wallet_scale_provider_budgets
 FOR EACH ROW EXECUTE FUNCTION native_wallet_scale_budget_guard();

CREATE FUNCTION native_wallet_scale_actor_allowed(tenant uuid, actor uuid) RETURNS boolean LANGUAGE sql STABLE AS $$
 SELECT EXISTS(SELECT 1 FROM iam_memberships m JOIN iam_users u ON u.id=m.user_id
   JOIN organization_financial_admission a ON a.id=m.organization_id
   WHERE m.organization_id=tenant AND m.user_id=actor AND m.active
     AND m.role IN ('owner','admin','developer','operator')
     AND u.email_verified AND u.mfa_cipher IS NOT NULL AND a.allowed)
$$;

CREATE FUNCTION native_wallet_scale_batch_guard() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
 PERFORM 1 FROM organizations WHERE id=NEW.organization_id FOR UPDATE;
 IF NOT native_wallet_scale_actor_allowed(NEW.organization_id,NEW.actor_id)
    OR NOT isfinite(NEW.created_at) OR NEW.created_at>clock_timestamp()
 THEN RAISE EXCEPTION 'wallet scale actor or workspace unavailable' USING ERRCODE='AW003'; END IF;
 RETURN NEW;
END $$;
CREATE TRIGGER native_wallet_scale_batch_bound BEFORE INSERT ON native_wallet_scale_batches
 FOR EACH ROW EXECUTE FUNCTION native_wallet_scale_batch_guard();

CREATE FUNCTION native_wallet_scale_job_guard() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE tenant_limit native_wallet_scale_limits; budget native_wallet_scale_provider_budgets;
 batch_actor uuid; checked_at timestamptz;
BEGIN
 -- Lock order for every scale admission: tenant, provider budget, then approval.
 PERFORM 1 FROM organizations WHERE id=NEW.organization_id FOR UPDATE;
 PERFORM pg_advisory_xact_lock(hashtextextended('azums:wallet-scale:provider-budget:'||NEW.provider_budget_id::text,0));
 checked_at=clock_timestamp();
 SELECT * INTO tenant_limit FROM native_wallet_scale_limits WHERE organization_id=NEW.organization_id AND id=NEW.limit_id;
 SELECT * INTO budget FROM native_wallet_scale_provider_budgets WHERE id=NEW.provider_budget_id;
 SELECT actor_id INTO batch_actor FROM native_wallet_scale_batches WHERE organization_id=NEW.organization_id AND id=NEW.batch_id;
 IF tenant_limit.id IS NULL OR budget.id IS NULL OR batch_actor IS NULL
  OR NOT native_wallet_scale_actor_allowed(NEW.organization_id,batch_actor)
  OR checked_at<tenant_limit.starts_at OR checked_at<budget.starts_at
  OR NEW.created_at>checked_at OR NEW.credential_expires_at<=checked_at
  OR NEW.expires_at>least(tenant_limit.expires_at,budget.expires_at)
 THEN RAISE EXCEPTION 'a current wallet scale limit and provider budget are required' USING ERRCODE='AW003'; END IF;
 IF EXISTS(SELECT 1 FROM native_wallet_enrollments e WHERE e.id=NEW.id OR
    (e.organization_id=NEW.organization_id AND e.customer_reference=NEW.customer_reference
     AND (e.state NOT IN ('expired','cancelled_authorization') OR e.provider_suborganization IS NOT NULL OR e.dispatch_attempts<>0)))
 THEN RAISE EXCEPTION 'wallet reference or enrollment is already bound' USING ERRCODE='AW004'; END IF;
 IF EXISTS(SELECT 1 FROM native_browser_wallet_registrations k WHERE k.public_key=NEW.public_key)
 THEN RAISE EXCEPTION 'a registered holder key cannot be reused' USING ERRCODE='AW004'; END IF;
 IF (SELECT count(*) FROM (
     SELECT enrollment_id FROM native_wallet_accounts WHERE organization_id=NEW.organization_id
     UNION
     SELECT j.id FROM native_wallet_scale_jobs j WHERE j.organization_id=NEW.organization_id
      AND (EXISTS(SELECT 1 FROM native_wallet_scale_dispatches d WHERE d.job_id=j.id)
       OR (j.expires_at>checked_at AND (j.credential_expires_at>checked_at
        OR EXISTS(SELECT 1 FROM native_browser_wallet_registrations k WHERE k.organization_id=j.organization_id AND k.enrollment_id=j.id))))
    ) AS occupied)>=tenant_limit.max_wallets
 THEN RAISE EXCEPTION 'wallet scale capacity exhausted' USING ERRCODE='AW001'; END IF;
 IF (SELECT count(*) FROM native_wallet_scale_jobs j WHERE j.limit_id=NEW.limit_id
      AND (EXISTS(SELECT 1 FROM native_wallet_scale_dispatches d WHERE d.job_id=j.id)
       OR (j.expires_at>checked_at AND (j.credential_expires_at>checked_at
        OR EXISTS(SELECT 1 FROM native_browser_wallet_registrations k WHERE k.organization_id=j.organization_id AND k.enrollment_id=j.id)))))>=tenant_limit.max_provider_creations
  OR (SELECT count(*) FROM native_wallet_scale_jobs j WHERE j.provider_budget_id=NEW.provider_budget_id
      AND (EXISTS(SELECT 1 FROM native_wallet_scale_dispatches d WHERE d.job_id=j.id)
       OR (j.expires_at>checked_at AND (j.credential_expires_at>checked_at
        OR EXISTS(SELECT 1 FROM native_browser_wallet_registrations k WHERE k.organization_id=j.organization_id AND k.enrollment_id=j.id)))))>=budget.max_provider_creations
 THEN RAISE EXCEPTION 'wallet scale provider budget exhausted' USING ERRCODE='AW002'; END IF;
 RETURN NEW;
END $$;
CREATE TRIGGER native_wallet_scale_job_bound BEFORE INSERT ON native_wallet_scale_jobs
 FOR EACH ROW EXECUTE FUNCTION native_wallet_scale_job_guard();

ALTER TABLE native_wallet_enrollments DROP CONSTRAINT native_wallet_enrollments_browser_provisioning_method_check;
ALTER TABLE native_wallet_enrollments ADD CONSTRAINT native_wallet_enrollments_browser_provisioning_method_check
 CHECK(browser_provisioning_method IN ('platform_approval','manual_oneoff','scaled_browser'));
ALTER TABLE native_wallet_enrollments DROP CONSTRAINT native_manual_credential_ready;
ALTER TABLE native_wallet_enrollments ADD CONSTRAINT native_manual_credential_ready CHECK(
 state<>'awaiting_manual_approval' OR ((manual_attempt_id IS NOT NULL OR browser_provisioning_method IN ('manual_oneoff','scaled_browser'))
  AND credential_id IS NOT NULL AND attestation_sha256 IS NOT NULL AND attestation_cipher IS NOT NULL));
ALTER TABLE native_wallet_enrollments ADD CONSTRAINT native_wallet_scale_enrollment_context CHECK(
 browser_provisioning_method<>'scaled_browser' OR (authorization_method='browser_key' AND manual_attempt_id IS NULL
  AND manual_parent IS NULL AND manual_scope_sha256 IS NULL AND approval_id IS NULL AND dispatch_attempts=0));

CREATE FUNCTION native_wallet_scale_enrollment_insert_guard() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE j native_wallet_scale_jobs; batch_actor uuid;
BEGIN
 PERFORM 1 FROM organizations WHERE id=NEW.organization_id FOR UPDATE;
 IF NEW.browser_provisioning_method<>'scaled_browser' THEN
  IF EXISTS(SELECT 1 FROM native_wallet_scale_jobs reserved
      WHERE reserved.id=NEW.id OR (reserved.organization_id=NEW.organization_id AND reserved.customer_reference=NEW.customer_reference))
  THEN RAISE EXCEPTION 'wallet reference is reserved for scaled provisioning' USING ERRCODE='AW004'; END IF;
  RETURN NEW;
 END IF;
 SELECT * INTO j FROM native_wallet_scale_jobs WHERE organization_id=NEW.organization_id AND id=NEW.id;
 SELECT actor_id INTO batch_actor FROM native_wallet_scale_batches WHERE organization_id=j.organization_id AND id=j.batch_id;
 IF j.id IS NULL OR batch_actor IS DISTINCT FROM NEW.created_by
  OR NOT native_wallet_scale_actor_allowed(NEW.organization_id,NEW.created_by)
  OR j.credential_expires_at<=clock_timestamp() OR NEW.expires_at IS DISTINCT FROM j.credential_expires_at
  OR j.customer_reference IS DISTINCT FROM NEW.customer_reference OR j.public_key IS DISTINCT FROM NEW.browser_public_key
  OR j.challenge IS DISTINCT FROM NEW.challenge OR NEW.state<>'awaiting_credential' OR NEW.credential_id IS NOT NULL
  OR NEW.provider_suborganization IS NOT NULL OR NEW.provider_wallet IS NOT NULL OR NEW.provider_customer_root IS NOT NULL OR NEW.provider_activity IS NOT NULL
 THEN RAISE EXCEPTION 'original scaled wallet credential reservation required' USING ERRCODE='AW005'; END IF;
 RETURN NEW;
END $$;
CREATE TRIGGER native_wallet_scale_enrollment_insert BEFORE INSERT ON native_wallet_enrollments
 FOR EACH ROW EXECUTE FUNCTION native_wallet_scale_enrollment_insert_guard();

CREATE FUNCTION native_wallet_scale_registration_guard() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE e native_wallet_enrollments; j native_wallet_scale_jobs;
BEGIN
 SELECT * INTO STRICT e FROM native_wallet_enrollments WHERE organization_id=NEW.organization_id AND id=NEW.enrollment_id;
 IF e.browser_provisioning_method<>'scaled_browser' THEN RETURN NEW; END IF;
 SELECT * INTO STRICT j FROM native_wallet_scale_jobs WHERE organization_id=NEW.organization_id AND id=NEW.enrollment_id;
 IF e.state<>'awaiting_manual_approval' OR j.credential_expires_at<=clock_timestamp()
  OR NEW.registration_document::jsonb IS DISTINCT FROM jsonb_build_object(
   'purpose','AZUMS_WALLET_PROVISIONING_V1','organization_id',j.organization_id,'job_id',j.id,
   'customer_reference',j.customer_reference,'ownership_kind',j.ownership_kind,'public_key',j.public_key,'challenge',j.challenge)
 THEN RAISE EXCEPTION 'original purpose-bound scaled wallet proof required' USING ERRCODE='AW005'; END IF;
 RETURN NEW;
END $$;
CREATE TRIGGER native_wallet_scale_registration_bound BEFORE INSERT ON native_browser_wallet_registrations
 FOR EACH ROW EXECUTE FUNCTION native_wallet_scale_registration_guard();

CREATE FUNCTION native_wallet_scale_proof_complete() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
 IF NOT EXISTS(SELECT 1 FROM native_wallet_enrollments e JOIN native_browser_wallet_registrations k
   ON k.organization_id=e.organization_id AND k.enrollment_id=e.id
   WHERE e.organization_id=NEW.organization_id AND e.id=NEW.id AND e.state='awaiting_manual_approval'
    AND k.public_key=e.browser_public_key AND k.registration_sha256=e.attestation_sha256)
 THEN RAISE EXCEPTION 'scaled enrollment and verified holder proof must commit together' USING ERRCODE='AW005'; END IF;
 RETURN NEW;
END $$;
CREATE CONSTRAINT TRIGGER native_wallet_scale_proof_complete AFTER INSERT ON native_wallet_enrollments
 DEFERRABLE INITIALLY DEFERRED FOR EACH ROW WHEN(NEW.browser_provisioning_method='scaled_browser')
 EXECUTE FUNCTION native_wallet_scale_proof_complete();

CREATE FUNCTION native_wallet_scale_dispatch_guard() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE j native_wallet_scale_jobs;e native_wallet_enrollments;k native_browser_wallet_registrations;
 batch_actor uuid;checked_at timestamptz;body jsonb;parameters jsonb;
BEGIN
 PERFORM 1 FROM organizations WHERE id=NEW.organization_id FOR UPDATE;
 PERFORM pg_advisory_xact_lock(hashtextextended('azums:wallet-scale:provider-budget:'||NEW.provider_budget_id::text,0));
 PERFORM pg_advisory_xact_lock(hashtextextended('azums:browser-provisioner:approval:'||NEW.approval_id::text,0));
 checked_at=clock_timestamp();
 SELECT * INTO STRICT j FROM native_wallet_scale_jobs WHERE organization_id=NEW.organization_id AND id=NEW.job_id;
 SELECT actor_id INTO STRICT batch_actor FROM native_wallet_scale_batches WHERE organization_id=j.organization_id AND id=j.batch_id;
 SELECT * INTO STRICT e FROM native_wallet_enrollments WHERE organization_id=j.organization_id AND id=j.id FOR UPDATE;
 SELECT * INTO STRICT k FROM native_browser_wallet_registrations WHERE organization_id=j.organization_id AND enrollment_id=j.id;
 body=NEW.request_document::jsonb;
 parameters=jsonb_build_object(
  'subOrganizationName','Azums browser '||j.id::text,'rootQuorumThreshold',1,
  'rootUsers',jsonb_build_array(jsonb_build_object('userName','Customer wallet owner',
   'apiKeys',jsonb_build_array(jsonb_build_object('apiKeyName','Customer browser key','publicKey',e.credential_id,'curveType','API_KEY_CURVE_P256')),
   'authenticators','[]'::jsonb,'oauthProviders','[]'::jsonb)),
  'disableEmailRecovery',true,'disableEmailAuth',true,'disableSmsAuth',true,'disableOtpEmailAuth',true,
  'wallet',jsonb_build_object('walletName','Customer wallets','accounts',jsonb_build_array(
   jsonb_build_object('curve','CURVE_ED25519','pathFormat','PATH_FORMAT_BIP32','path','m/44''/501''/0''/0''','addressFormat','ADDRESS_FORMAT_SOLANA'),
   jsonb_build_object('curve','CURVE_SECP256K1','pathFormat','PATH_FORMAT_BIP32','path','m/44''/60''/0''/0/0','addressFormat','ADDRESS_FORMAT_ETHEREUM'))));
 IF j.limit_id<>NEW.limit_id OR j.provider_budget_id<>NEW.provider_budget_id OR j.expires_at<=checked_at
  OR NOT native_wallet_scale_actor_allowed(j.organization_id,batch_actor)
  OR NOT EXISTS(SELECT 1 FROM native_wallet_scale_limits l WHERE l.id=j.limit_id AND l.organization_id=j.organization_id
      AND l.starts_at<=checked_at AND l.expires_at>checked_at)
  OR NOT EXISTS(SELECT 1 FROM native_wallet_scale_provider_budgets b WHERE b.id=j.provider_budget_id
      AND b.starts_at<=checked_at AND b.expires_at>checked_at)
  OR NOT EXISTS(SELECT 1 FROM azums_environment WHERE singleton AND environment='staging')
  OR e.created_by<>batch_actor OR e.environment<>'staging' OR e.state<>'awaiting_manual_approval'
  OR e.authorization_method<>'browser_key' OR e.browser_provisioning_method<>'scaled_browser'
  OR e.dispatch_attempts<>0 OR e.approval_id IS NOT NULL OR e.provider_suborganization IS NOT NULL
  OR e.browser_public_key IS DISTINCT FROM j.public_key OR k.public_key IS DISTINCT FROM j.public_key OR k.created_by<>batch_actor
  OR k.public_key_sha256<>NEW.public_key_sha256 OR k.registration_sha256<>NEW.registration_sha256
  OR e.attestation_sha256 IS DISTINCT FROM NEW.registration_sha256
  OR COALESCE(e.credential_id,'') !~ '^(02|03)[a-f0-9]{64}$'
  OR NEW.parent_id='00000000-0000-0000-0000-000000000000' OR NEW.service_user_id='00000000-0000-0000-0000-000000000000'
  OR NEW.approval_id='00000000-0000-0000-0000-000000000000' OR NEW.created_at>checked_at
  OR checked_at-NEW.created_at>interval '60 seconds' OR NEW.expires_at<=checked_at+interval '60 seconds'
  OR NEW.expires_at>checked_at+interval '15 minutes' OR NEW.expires_at>j.expires_at
  OR jsonb_typeof(body) IS DISTINCT FROM 'object' OR (SELECT count(*) FROM jsonb_object_keys(body))<>4
  OR body->>'type' IS DISTINCT FROM 'ACTIVITY_TYPE_CREATE_SUB_ORGANIZATION_V8'
  OR body->>'organizationId' IS DISTINCT FROM NEW.parent_id::text OR body->'parameters' IS DISTINCT FROM parameters
  OR jsonb_typeof(body->'timestampMs') IS DISTINCT FROM 'string'
  OR COALESCE(body->>'timestampMs','') !~ '^[0-9]{13}$'
  OR abs((body->>'timestampMs')::bigint-floor(extract(epoch FROM checked_at)*1000)::bigint)>60000
  OR EXISTS(SELECT 1 FROM native_wallet_scale_dispatches d WHERE d.job_id=j.id)
  OR EXISTS(SELECT 1 FROM native_browser_provisioner_dispatches d WHERE d.approval_id=NEW.approval_id OR d.enrollment_id=j.id)
  OR EXISTS(SELECT 1 FROM native_browser_oneoff_scopes s WHERE s.enrollment_id=j.id)
  OR EXISTS(SELECT 1 FROM native_wallet_scale_dispatches d WHERE d.approval_id=NEW.approval_id
      AND (d.approval_sha256<>NEW.approval_sha256 OR d.parent_id<>NEW.parent_id OR d.service_user_id<>NEW.service_user_id
        OR d.expires_at<>NEW.expires_at OR d.maximum_creations<>NEW.maximum_creations))
  OR (SELECT count(*) FROM native_wallet_scale_dispatches d WHERE d.approval_id=NEW.approval_id)>=NEW.maximum_creations
 THEN RAISE EXCEPTION 'exact unused scaled creation and bounded provider approval required' USING ERRCODE='AW005'; END IF;
 RETURN NEW;
END $$;
CREATE TRIGGER native_wallet_scale_dispatch_bound BEFORE INSERT ON native_wallet_scale_dispatches
 FOR EACH ROW EXECUTE FUNCTION native_wallet_scale_dispatch_guard();

CREATE FUNCTION native_wallet_scale_legacy_approval_guard() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
 -- This fires before the retained provisioner guard to maintain lock order
 -- even when two processes try to use the same provider approval.
 PERFORM 1 FROM organizations WHERE id=NEW.organization_id FOR UPDATE;
 PERFORM pg_advisory_xact_lock(hashtextextended('azums:browser-provisioner:approval:'||NEW.approval_id::text,0));
 IF EXISTS(SELECT 1 FROM native_wallet_scale_dispatches d WHERE d.approval_id=NEW.approval_id)
 THEN RAISE EXCEPTION 'provider approval already belongs to scaled dispatch' USING ERRCODE='AW004'; END IF;
 RETURN NEW;
END $$;
CREATE TRIGGER native_browser_provisioner_approval_scope BEFORE INSERT ON native_browser_provisioner_dispatches
 FOR EACH ROW EXECUTE FUNCTION native_wallet_scale_legacy_approval_guard();

CREATE FUNCTION native_wallet_scale_resolution_guard() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE d native_wallet_scale_dispatches;e native_wallet_enrollments;p jsonb;identity jsonb;accounts jsonb;
BEGIN
 PERFORM 1 FROM organizations WHERE id=NEW.organization_id FOR UPDATE;
 SELECT * INTO STRICT d FROM native_wallet_scale_dispatches WHERE organization_id=NEW.organization_id AND job_id=NEW.job_id;
 SELECT * INTO STRICT e FROM native_wallet_enrollments WHERE organization_id=NEW.organization_id AND id=NEW.job_id FOR UPDATE;
 p=NEW.evidence_document::jsonb;identity=p->'provider_identity';accounts=identity->'accounts';
 IF e.state<>'awaiting_manual_approval' OR e.browser_provisioning_method<>'scaled_browser'
  OR e.authorization_method<>'browser_key' OR e.attestation_sha256 IS DISTINCT FROM d.registration_sha256
  OR encode(sha256(convert_to(e.browser_public_key,'UTF8')),'hex') IS DISTINCT FROM d.public_key_sha256
  OR NEW.created_at<d.created_at OR NEW.created_at>clock_timestamp()
  OR NEW.provider_child=d.parent_id OR NEW.customer_root=d.service_user_id
  OR '00000000-0000-0000-0000-000000000000'::uuid IN(NEW.provider_activity,NEW.provider_child,NEW.provider_wallet,NEW.customer_root)
  OR p->>'job_id' IS DISTINCT FROM d.job_id::text OR p->>'organization_id' IS DISTINCT FROM d.organization_id::text
  OR p->>'owner_id' IS DISTINCT FROM e.created_by::text OR p->>'parent_id' IS DISTINCT FROM d.parent_id::text
  OR p->>'service_user_id' IS DISTINCT FROM d.service_user_id::text OR p->>'approval_id' IS DISTINCT FROM d.approval_id::text
  OR p->>'limit_id' IS DISTINCT FROM d.limit_id::text OR p->>'provider_budget_id' IS DISTINCT FROM d.provider_budget_id::text
  OR p->>'approval_sha256' IS DISTINCT FROM d.approval_sha256 OR p->>'request_sha256' IS DISTINCT FROM d.request_sha256
  OR p->>'public_key_sha256' IS DISTINCT FROM d.public_key_sha256 OR p->>'registration_sha256' IS DISTINCT FROM d.registration_sha256
  OR p->>'provider_activity' IS DISTINCT FROM NEW.provider_activity::text OR p->>'provider_child' IS DISTINCT FROM NEW.provider_child::text
  OR p->>'provider_wallet' IS DISTINCT FROM NEW.provider_wallet::text OR p->>'customer_root' IS DISTINCT FROM NEW.customer_root::text
  OR COALESCE(p->>'provider_activity_sha256','') !~ '^[a-f0-9]{64}$' OR p ? 'native_parent_approval_verified'
  OR p->'customer_exclusive_root_verified' IS DISTINCT FROM 'true'::jsonb OR p->'platform_signing_authority_absent' IS DISTINCT FROM 'true'::jsonb
  OR p->'completed_provider_creation_verified' IS DISTINCT FROM 'true'::jsonb
  OR identity->>'provider_suborganization' IS DISTINCT FROM NEW.provider_child::text
  OR identity->>'provider_wallet' IS DISTINCT FROM NEW.provider_wallet::text
  OR identity->>'customer_root' IS DISTINCT FROM NEW.customer_root::text
  OR identity->>'credential_id' IS DISTINCT FROM e.credential_id OR identity->>'public_key_compressed' IS DISTINCT FROM e.credential_id
  OR identity->>'credential_mode' IS DISTINCT FROM 'browser_p256'
  OR identity->'customer_exclusive_root_verified' IS DISTINCT FROM 'true'::jsonb
  OR identity->'recovery_overrides_absent' IS DISTINCT FROM 'true'::jsonb
  OR jsonb_typeof(accounts) IS DISTINCT FROM 'array' OR jsonb_array_length(accounts)<>2
  OR (SELECT count(DISTINCT a->>'provider_account_id') FROM jsonb_array_elements(accounts) a)<>2
  OR EXISTS(SELECT 1 FROM jsonb_array_elements(accounts) a WHERE COALESCE(a->>'provider_account_id','') !~
       '^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$'
       OR a->>'provider_account_id'='00000000-0000-0000-0000-000000000000')
  OR NOT EXISTS(SELECT 1 FROM jsonb_array_elements(accounts) a WHERE a->>'network'='solana_devnet'
       AND a->>'address' ~ '^[1-9A-HJ-NP-Za-km-z]{32,44}$')
  OR NOT EXISTS(SELECT 1 FROM jsonb_array_elements(accounts) a WHERE a->>'network'='base_sepolia'
       AND a->>'address' ~ '^0x[0-9a-fA-F]{40}$')
 THEN RAISE EXCEPTION 'exact original provider evidence and both customer accounts required' USING ERRCODE='AW005'; END IF;
 RETURN NEW;
END $$;
CREATE TRIGGER native_wallet_scale_resolution_bound BEFORE INSERT ON native_wallet_scale_resolutions
 FOR EACH ROW EXECUTE FUNCTION native_wallet_scale_resolution_guard();

CREATE FUNCTION native_wallet_scale_enrollment_guard() RETURNS trigger LANGUAGE plpgsql AS $$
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
 IF NEW.state='connected' OR OLD.state='connected' THEN
  IF NOT EXISTS(SELECT 1 FROM native_wallet_scale_resolutions r WHERE r.organization_id=NEW.organization_id AND r.job_id=NEW.id
    AND r.provider_child=NEW.provider_suborganization AND r.provider_wallet=NEW.provider_wallet
    AND r.customer_root=NEW.provider_customer_root AND r.provider_activity=NEW.provider_activity)
  THEN RAISE EXCEPTION 'verified scaled wallet resolution required' USING ERRCODE='AW005'; END IF;
 ELSIF NEW.provider_suborganization IS NOT NULL OR NEW.provider_wallet IS NOT NULL OR NEW.provider_customer_root IS NOT NULL OR NEW.provider_activity IS NOT NULL THEN
  RAISE EXCEPTION 'unverified provider identity cannot attach to scaled wallet' USING ERRCODE='AW005';
 END IF;
 RETURN NEW;
END $$;
CREATE TRIGGER native_wallet_scale_enrollment_context BEFORE UPDATE OR DELETE ON native_wallet_enrollments
 FOR EACH ROW WHEN(OLD.browser_provisioning_method='scaled_browser') EXECUTE FUNCTION native_wallet_scale_enrollment_guard();

CREATE FUNCTION native_wallet_scale_account_guard() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE provisioning_method text;
BEGIN
 SELECT browser_provisioning_method INTO STRICT provisioning_method FROM native_wallet_enrollments
  WHERE organization_id=NEW.organization_id AND id=NEW.enrollment_id;
 IF provisioning_method<>'scaled_browser' THEN RETURN NEW; END IF;
 PERFORM 1 FROM organizations WHERE id=NEW.organization_id FOR UPDATE;
 IF NOT EXISTS(SELECT 1 FROM native_wallet_scale_resolutions r
    CROSS JOIN LATERAL jsonb_array_elements(r.evidence_document::jsonb->'provider_identity'->'accounts') a
    WHERE r.organization_id=NEW.organization_id AND r.job_id=NEW.enrollment_id AND NEW.environment='staging'
     AND a->>'network'=NEW.network AND a->>'provider_account_id'=NEW.provider_account_id::text
     AND CASE WHEN NEW.network='base_sepolia' THEN lower(a->>'address') ELSE a->>'address' END=NEW.address)
 THEN RAISE EXCEPTION 'scaled wallet account must match original provider evidence' USING ERRCODE='AW005'; END IF;
 RETURN NEW;
END $$;
CREATE TRIGGER native_wallet_scale_account_bound BEFORE INSERT ON native_wallet_accounts
 FOR EACH ROW EXECUTE FUNCTION native_wallet_scale_account_guard();

CREATE FUNCTION native_wallet_scale_resolution_complete() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
 IF NOT EXISTS(SELECT 1 FROM native_wallet_enrollments e WHERE e.organization_id=NEW.organization_id AND e.id=NEW.job_id
   AND e.state='connected' AND e.provider_suborganization=NEW.provider_child AND e.provider_wallet=NEW.provider_wallet
   AND e.provider_customer_root=NEW.customer_root AND e.provider_activity=NEW.provider_activity)
 OR (SELECT count(*) FROM native_wallet_accounts a WHERE a.organization_id=NEW.organization_id AND a.enrollment_id=NEW.job_id)<>2
 THEN RAISE EXCEPTION 'scaled wallet resolution and both original accounts must commit together' USING ERRCODE='AW005'; END IF;
 RETURN NEW;
END $$;
CREATE CONSTRAINT TRIGGER native_wallet_scale_resolution_complete AFTER INSERT ON native_wallet_scale_resolutions
 DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION native_wallet_scale_resolution_complete();
