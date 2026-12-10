-- Separate bounded service-user creation from native parent approval.
-- No historical enrollment/dispatch is reset, and no provider grant is made.
-- The sole founder compatibility lane references a fresh, closed, unused
-- schema76 clearance. This invoker function adds no authority or history writes.
CREATE FUNCTION native_browser_clearance_inventory(document text,parent uuid,cases jsonb,provider_epoch bigint,observed_epoch bigint)
RETURNS boolean LANGUAGE plpgsql AS $$
DECLARE activities jsonb;a jsonb;c jsonb;inception boolean;upper_ms bigint;original_id text;
BEGIN
 activities=document::jsonb;
 IF jsonb_typeof(activities) IS DISTINCT FROM 'array' OR jsonb_array_length(activities) NOT BETWEEN 1 AND 99
  OR jsonb_typeof(cases) IS DISTINCT FROM 'array' OR jsonb_array_length(cases)<>2
  OR abs(provider_epoch-observed_epoch)>300 OR provider_epoch IS NULL OR observed_epoch IS NULL
  OR (SELECT count(*)<>count(DISTINCT value->>'id') FROM jsonb_array_elements(activities))
 THEN RETURN false;END IF;
 FOR c IN SELECT value FROM jsonb_array_elements(cases) LOOP
  original_id=c->>0;upper_ms=(c->>2)::bigint;inception=false;
  IF upper_ms<0 OR LEAST(provider_epoch,observed_epoch)*1000<=upper_ms+3900000 THEN RETURN false;END IF;
  FOR a IN SELECT value FROM jsonb_array_elements(activities) LOOP
   IF a->>'organizationId' IS DISTINCT FROM parent::text OR a->>'id' IS NULL
    OR (a->>'id')::uuid='00000000-0000-0000-0000-000000000000'
    OR a->>'type' IS NULL OR a->>'status' IS NULL OR a->>'status' NOT IN('ACTIVITY_STATUS_CREATED','ACTIVITY_STATUS_PENDING','ACTIVITY_STATUS_COMPLETED','ACTIVITY_STATUS_FAILED','ACTIVITY_STATUS_REJECTED','ACTIVITY_STATUS_CONSENSUS_NEEDED')
   THEN RETURN false;END IF;
   IF left(a->>'type',length('ACTIVITY_TYPE_CREATE_ORGANIZATION'))='ACTIVITY_TYPE_CREATE_ORGANIZATION'
    AND (a#>>'{createdAt,seconds}')::bigint>=0 AND (a#>>'{createdAt,seconds}')::bigint*1000<upper_ms THEN inception=true;END IF;
   IF left(a->>'type',length('ACTIVITY_TYPE_CREATE_SUB_ORGANIZATION'))='ACTIVITY_TYPE_CREATE_SUB_ORGANIZATION' AND
    (a->>'type'<>'ACTIVITY_TYPE_CREATE_SUB_ORGANIZATION_V8' OR a#>'{intent,createSubOrganizationIntentV8}' IS NULL
     OR a->>'original_intent_sha256'=c->>1
     OR a#>>'{intent,createSubOrganizationIntentV8,subOrganizationName}'='Azums staging control proof '||original_id)
   THEN RETURN false;END IF;
  END LOOP;
  IF NOT inception THEN RETURN false;END IF;
 END LOOP;
 RETURN true;
EXCEPTION WHEN OTHERS THEN RETURN false;
END $$;

CREATE FUNCTION native_browser_legacy_clearance(sid uuid,eid uuid,org uuid,founder_owner uuid,parent uuid,until_at timestamptz)
RETURNS boolean LANGUAGE plpgsql AS $$
DECLARE s native_browser_oneoff_scopes;e native_wallet_enrollments;p jsonb;stamp bigint;
 cases jsonb;keys jsonb;n integer;
BEGIN
 stamp=floor(extract(epoch FROM clock_timestamp()));
 IF sid IS NULL OR eid IS NULL OR org IS NULL OR founder_owner IS NULL OR parent IS NULL OR until_at IS NULL
  OR org<>'ecf48dc3-0ae8-4f64-b59a-14350d0b6dd8' OR founder_owner<>'163af4f1-ed18-4aad-ba8f-a791e2464c2e'
  OR eid<>'cf527726-7bf2-4e92-ae4c-5528fad429e1' OR parent<>'60d45888-5f74-48f4-bfcf-104c6ff09050'
 THEN RETURN false;END IF;
 SELECT * INTO STRICT s FROM native_browser_oneoff_scopes WHERE id=sid;
 SELECT * INTO STRICT e FROM native_wallet_enrollments WHERE id=eid;
 p=s.clearance_document::jsonb;
 IF s.organization_id<>org OR s.enrollment_id<>eid OR s.owner_id<>founder_owner OR s.provider_parent<>parent
  OR s.provider_root<>'97c7d707-69c2-4a17-9bca-0e9b5cf67f2e'
  OR s.state<>'expired' OR s.dispatch_attempts<>0 OR s.dispatch_started_at IS NOT NULL
  OR s.closed_at IS NULL OR s.closed_at<s.created_at OR s.closed_at>clock_timestamp()
  OR s.issued_epoch>stamp OR s.expires_epoch<=stamp+60 OR stamp-s.issued_epoch>900
  OR until_at>to_timestamp(s.expires_epoch) OR until_at<=clock_timestamp()+interval '60 seconds'
  OR e.organization_id<>org OR e.created_by<>founder_owner OR e.state<>'awaiting_manual_approval'
  OR e.authorization_method<>'browser_key' OR e.browser_provisioning_method<>'manual_oneoff' OR e.dispatch_attempts<>0
 OR e.approval_id IS NOT NULL OR e.provider_suborganization IS NOT NULL OR e.provider_wallet IS NOT NULL OR e.provider_activity IS NOT NULL OR e.provider_customer_root IS NOT NULL
  OR s.public_key_sha256<>encode(sha256(convert_to(e.browser_public_key,'UTF8')),'hex') OR s.registration_sha256<>e.attestation_sha256
  OR s.clearance_sha256<>encode(sha256(convert_to(s.clearance_document,'UTF8')),'hex')
  OR p->'legacy_clearance_version' IS DISTINCT FROM '1'::jsonb OR p->>'provider_parent' IS DISTINCT FROM parent::text
  OR p->'complete_activity_inventory' IS DISTINCT FROM 'true'::jsonb OR p->'complete_child_inventory' IS DISTINCT FROM 'true'::jsonb
  OR p->'all_original_cases_reconciled' IS DISTINCT FROM 'true'::jsonb OR p->'new_browser_key_missing' IS DISTINCT FROM 'true'::jsonb
  OR p->'parent_had_no_allow_policy' IS DISTINCT FROM 'true'::jsonb OR p->'reusable_provider_permission_added' IS DISTINCT FROM 'false'::jsonb
  OR COALESCE(p->>'observed_epoch','') !~ '^[0-9]+$' OR COALESCE(p->>'provider_epoch','') !~ '^[0-9]+$'
  OR (p->>'observed_epoch')::bigint<s.issued_epoch OR (p->>'observed_epoch')::bigint>floor(extract(epoch FROM s.created_at))
  OR abs((p->>'provider_epoch')::bigint-(p->>'observed_epoch')::bigint)>300
  OR p->'before_child_ids' IS DISTINCT FROM s.before_child_ids
  OR (SELECT count(*)<>count(DISTINCT value) FROM jsonb_array_elements(s.before_child_ids))
  OR p->>'activities_sha256' IS DISTINCT FROM encode(sha256(convert_to(p->>'activities_document','UTF8')),'hex')
  OR jsonb_typeof((p->>'activities_document')::jsonb) IS DISTINCT FROM 'array'
  OR jsonb_array_length((p->>'activities_document')::jsonb) NOT BETWEEN 1 AND 99
  OR NOT native_browser_clearance_inventory(p->>'activities_document',parent,p->'original_cases',(p->>'provider_epoch')::bigint,(p->>'observed_epoch')::bigint)
  OR EXISTS(SELECT 1 FROM native_browser_oneoff_replies WHERE scope_id=sid)
  OR EXISTS(SELECT 1 FROM native_browser_oneoff_resolutions WHERE scope_id=sid)
  OR EXISTS(SELECT 1 FROM native_wallet_enrollments other WHERE other.organization_id=org AND other.id<>eid
   AND (other.dispatch_attempts<>0 OR other.provider_suborganization IS NOT NULL OR other.provider_wallet IS NOT NULL
    OR other.provider_activity IS NOT NULL OR other.provider_customer_root IS NOT NULL OR other.state IN('dispatching','unknown_outcome'))
   AND NOT(other.manual_attempt_id IN('314db30e-3943-47f9-9409-8db7f479451b','f1577464-b68b-43c1-abc2-da162d1b7f17')
    AND other.dispatch_attempts=0 AND other.provider_suborganization IS NULL AND other.provider_wallet IS NULL
    AND other.provider_activity IS NULL AND other.provider_customer_root IS NULL))
 THEN RETURN false;END IF;
 -- Known audited original cases only. Their unknown reservations are retained.
 SELECT count(*) INTO n FROM turnkey_oneoff_creations g WHERE g.organization_id=org
  AND NOT(g.dispatch_attempts=0 AND g.state='expired' AND g.closed_at IS NOT NULL);
 IF n<>2 OR EXISTS(SELECT 1 FROM turnkey_oneoff_creations g WHERE g.organization_id=org
  AND NOT(g.dispatch_attempts=0 AND g.state='expired' AND g.closed_at IS NOT NULL)
  AND (g.owner_id<>founder_owner OR g.provider_parent<>parent OR g.state<>'unknown' OR g.dispatch_attempts<>1
   OR g.closed_at IS NULL OR g.provider_activity IS NOT NULL OR g.provider_child IS NOT NULL
   OR NOT((g.id='314db30e-3943-47f9-9409-8db7f479451b' AND g.intent_sha256='98ec4471c74dcadf92280429ea4e877bedd7521c4f95d21375f763e7a4dc3f7d')
     OR(g.id='f1577464-b68b-43c1-abc2-da162d1b7f17' AND g.intent_sha256='72fc761e535710e6f9316a6314679702633328e0f556d708ba5390465ab98ff7'))
   OR NOT(g.before_child_ids @> s.before_child_ids AND g.before_child_ids <@ s.before_child_ids)
   OR (SELECT count(*)<>count(DISTINCT value) FROM jsonb_array_elements(g.before_child_ids))
   OR EXISTS(SELECT 1 FROM turnkey_native_device_windows w WHERE w.attempt_id=g.id AND w.closed_at IS NULL)
   OR EXISTS(SELECT 1 FROM turnkey_native_setup_sessions ss WHERE ss.attempt_id=g.id AND ss.expires_epoch>stamp)))
 THEN RETURN false;END IF;
 SELECT jsonb_agg(jsonb_build_array(g.id,g.intent_sha256,GREATEST(floor(extract(epoch FROM g.expires_at)*1000)::bigint,
  COALESCE((SELECT max(w.expires_epoch*1000) FROM turnkey_native_device_windows w WHERE w.attempt_id=g.id),0),
  COALESCE((SELECT max(pr.expires_epoch*1000) FROM turnkey_native_setup_preparations pr JOIN turnkey_native_setup_sessions ss ON ss.id=pr.session_id WHERE ss.attempt_id=g.id),0))) ORDER BY g.id),
  jsonb_agg(jsonb_build_object('attempt_id',g.id,'credential_sha256',encode(sha256(convert_to(COALESCE(en.credential_id,g.intent_document::jsonb#>>'{rootUsers,0,authenticators,0,attestation,credentialId}'),'UTF8')),'hex'),'missing',true) ORDER BY g.id)
 INTO cases,keys FROM turnkey_oneoff_creations g LEFT JOIN native_wallet_enrollments en ON en.manual_attempt_id=g.id AND en.organization_id=g.organization_id
 WHERE g.organization_id=org AND g.dispatch_attempts=1;
 IF p->'original_cases' IS DISTINCT FROM cases OR p->'original_key_checks' IS DISTINCT FROM keys
  OR jsonb_array_length(cases)<>2 OR jsonb_array_length(keys)<>2
  OR EXISTS(SELECT 1 FROM jsonb_array_elements(cases) c WHERE (c->>2)::bigint+3900000>=LEAST(stamp,(p->>'provider_epoch')::bigint)*1000)
  OR EXISTS(SELECT 1 FROM jsonb_array_elements(keys) k WHERE k->>'credential_sha256' IS NULL)
  OR EXISTS(SELECT 1 FROM native_wallet_enrollments prior WHERE prior.organization_id=org AND prior.id<>eid
    AND (prior.dispatch_attempts<>0 OR prior.provider_suborganization IS NOT NULL OR prior.provider_wallet IS NOT NULL OR prior.provider_activity IS NOT NULL
     OR (prior.state IN('dispatching','unknown_outcome') AND (prior.manual_attempt_id IS NULL OR prior.manual_attempt_id NOT IN('314db30e-3943-47f9-9409-8db7f479451b','f1577464-b68b-43c1-abc2-da162d1b7f17')))))
 THEN RETURN false;END IF;
 RETURN true;
EXCEPTION WHEN OTHERS THEN RETURN false;
END $$;

CREATE TABLE native_browser_provisioner_dispatches (
 enrollment_id uuid PRIMARY KEY REFERENCES native_wallet_enrollments(id),
 organization_id uuid NOT NULL UNIQUE REFERENCES organizations(id),
 owner_id uuid NOT NULL REFERENCES iam_users(id),
 parent_id uuid NOT NULL CHECK(parent_id<>'00000000-0000-0000-0000-000000000000'),
 service_user_id uuid NOT NULL CHECK(service_user_id<>'00000000-0000-0000-0000-000000000000'),
 approval_id uuid NOT NULL CHECK(approval_id<>'00000000-0000-0000-0000-000000000000'),
 approval_sha256 text NOT NULL CHECK(approval_sha256 ~ '^[a-f0-9]{64}$'),
 maximum_creations smallint NOT NULL CHECK(maximum_creations BETWEEN 1 AND 20),
 request_document text NOT NULL CHECK(octet_length(request_document) BETWEEN 2 AND 32768),
 request_sha256 text NOT NULL CHECK(request_sha256=encode(sha256(convert_to(request_document,'UTF8')),'hex')),
 public_key_sha256 text NOT NULL CHECK(public_key_sha256 ~ '^[a-f0-9]{64}$'),
 registration_sha256 text NOT NULL CHECK(registration_sha256 ~ '^[a-f0-9]{64}$'),
 legacy_clearance_scope_id uuid UNIQUE REFERENCES native_browser_oneoff_scopes(id),
 legacy_recheck_document text,
 legacy_recheck_sha256 text,
 expires_at timestamptz NOT NULL,
 created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 CHECK(expires_at>created_at AND expires_at<=created_at+interval '15 minutes'),
 UNIQUE(organization_id,enrollment_id),
 CHECK((legacy_clearance_scope_id IS NULL AND legacy_recheck_document IS NULL AND legacy_recheck_sha256 IS NULL)
  OR(legacy_clearance_scope_id IS NOT NULL AND legacy_recheck_document IS NOT NULL AND legacy_recheck_sha256 IS NOT NULL AND octet_length(legacy_recheck_document) BETWEEN 2 AND 524288
   AND legacy_recheck_sha256=encode(sha256(convert_to(legacy_recheck_document,'UTF8')),'hex')))
);

CREATE TABLE native_browser_provisioner_resolutions (
 enrollment_id uuid PRIMARY KEY,organization_id uuid NOT NULL,
 provider_activity uuid NOT NULL UNIQUE,provider_child uuid NOT NULL UNIQUE,
 provider_wallet uuid NOT NULL UNIQUE,customer_root uuid NOT NULL,
 evidence_document text NOT NULL CHECK(octet_length(evidence_document) BETWEEN 2 AND 262144),
 evidence_sha256 text NOT NULL CHECK(evidence_sha256=encode(sha256(convert_to(evidence_document,'UTF8')),'hex')),
 recorded_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 FOREIGN KEY(organization_id,enrollment_id) REFERENCES native_browser_provisioner_dispatches(organization_id,enrollment_id)
);
REVOKE ALL ON native_browser_provisioner_dispatches,native_browser_provisioner_resolutions FROM PUBLIC;

CREATE FUNCTION native_browser_provisioner_dispatch_guard() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE e native_wallet_enrollments;k native_browser_wallet_registrations;body jsonb;parameters jsonb;stamp timestamptz;legacy boolean;fresh jsonb;prior jsonb;
BEGIN
 -- Serialize all uses of an approval, including uses in different workspaces.
 PERFORM pg_advisory_xact_lock(hashtextextended('azums:browser-provisioner:approval:'||NEW.approval_id::text,0));
 PERFORM 1 FROM organizations WHERE id=NEW.organization_id FOR UPDATE;
 SELECT * INTO STRICT e FROM native_wallet_enrollments WHERE id=NEW.enrollment_id FOR UPDATE;
 SELECT * INTO STRICT k FROM native_browser_wallet_registrations WHERE enrollment_id=e.id AND organization_id=e.organization_id;
 stamp=clock_timestamp();body=NEW.request_document::jsonb;
 legacy=NEW.legacy_clearance_scope_id IS NOT NULL AND native_browser_legacy_clearance(NEW.legacy_clearance_scope_id,NEW.enrollment_id,NEW.organization_id,NEW.owner_id,NEW.parent_id,NEW.expires_at);
 IF NEW.legacy_clearance_scope_id IS NOT NULL THEN
  fresh=NEW.legacy_recheck_document::jsonb;
  SELECT clearance_document::jsonb INTO STRICT prior FROM native_browser_oneoff_scopes WHERE id=NEW.legacy_clearance_scope_id;
  IF NOT legacy OR NEW.maximum_creations<>1 OR fresh->>'scope_id' IS DISTINCT FROM NEW.legacy_clearance_scope_id::text
   OR fresh->>'scope_clearance_sha256' IS DISTINCT FROM(SELECT clearance_sha256 FROM native_browser_oneoff_scopes WHERE id=NEW.legacy_clearance_scope_id)
   OR fresh->>'provider_parent' IS DISTINCT FROM NEW.parent_id::text
   OR COALESCE(fresh->>'observed_epoch','') !~ '^[0-9]+$' OR COALESCE(fresh->>'provider_epoch','') !~ '^[0-9]+$'
   OR COALESCE(fresh->>'provider_date_header','')=''
   OR (fresh->>'observed_epoch')::bigint>floor(extract(epoch FROM stamp)) OR floor(extract(epoch FROM stamp))-(fresh->>'observed_epoch')::bigint>60
   OR turnkey_checked_provider_http_epoch(fresh->>'provider_date_header') IS DISTINCT FROM (fresh->>'provider_epoch')::bigint
   OR abs((fresh->>'provider_epoch')::bigint-(fresh->>'observed_epoch')::bigint)>300
   OR fresh->'before_child_ids' IS DISTINCT FROM prior->'before_child_ids'
   OR fresh->'original_cases' IS DISTINCT FROM prior->'original_cases' OR fresh->'original_key_checks' IS DISTINCT FROM prior->'original_key_checks'
   OR fresh->'complete_activity_inventory' IS DISTINCT FROM 'true'::jsonb OR fresh->'complete_child_inventory' IS DISTINCT FROM 'true'::jsonb
   OR fresh->'all_original_cases_reconciled' IS DISTINCT FROM 'true'::jsonb OR fresh->'new_browser_key_missing' IS DISTINCT FROM 'true'::jsonb
   OR jsonb_typeof((fresh->>'activities_document')::jsonb) IS DISTINCT FROM 'array'
   OR jsonb_array_length((fresh->>'activities_document')::jsonb) NOT BETWEEN 1 AND 99
   OR NOT native_browser_clearance_inventory(fresh->>'activities_document',NEW.parent_id,fresh->'original_cases',(fresh->>'provider_epoch')::bigint,(fresh->>'observed_epoch')::bigint)
  THEN RAISE EXCEPTION 'fresh independently rechecked exact legacy clearance required';END IF;
 END IF;
 parameters=jsonb_build_object(
  'subOrganizationName','Azums browser '||e.id::text,'rootQuorumThreshold',1,
  'rootUsers',jsonb_build_array(jsonb_build_object('userName','Customer wallet owner',
   'apiKeys',jsonb_build_array(jsonb_build_object('apiKeyName','Customer browser key','publicKey',e.credential_id,'curveType','API_KEY_CURVE_P256')),
   'authenticators','[]'::jsonb,'oauthProviders','[]'::jsonb)),
  'disableEmailRecovery',true,'disableEmailAuth',true,'disableSmsAuth',true,'disableOtpEmailAuth',true,
  'wallet',jsonb_build_object('walletName','Customer wallets','accounts',jsonb_build_array(
   jsonb_build_object('curve','CURVE_ED25519','pathFormat','PATH_FORMAT_BIP32','path','m/44''/501''/0''/0''','addressFormat','ADDRESS_FORMAT_SOLANA'),
   jsonb_build_object('curve','CURVE_SECP256K1','pathFormat','PATH_FORMAT_BIP32','path','m/44''/60''/0''/0/0','addressFormat','ADDRESS_FORMAT_ETHEREUM'))));
 IF e.organization_id<>NEW.organization_id OR e.created_by<>NEW.owner_id OR e.environment<>'staging'
  OR e.authorization_method<>'browser_key' OR e.browser_provisioning_method<>'manual_oneoff'
  OR e.state<>'awaiting_manual_approval' OR e.dispatch_attempts<>0 OR e.approval_id IS NOT NULL
  OR e.provider_suborganization IS NOT NULL OR e.provider_wallet IS NOT NULL OR e.provider_activity IS NOT NULL
  OR k.created_by<>NEW.owner_id OR k.public_key<>e.browser_public_key
  OR k.public_key_sha256<>NEW.public_key_sha256 OR k.registration_sha256<>NEW.registration_sha256
  OR e.attestation_sha256<>NEW.registration_sha256 OR e.credential_id !~ '^(02|03)[a-f0-9]{64}$'
  OR NEW.created_at>stamp OR stamp-NEW.created_at>interval '60 seconds'
  OR NEW.expires_at<=stamp+interval '60 seconds' OR NEW.expires_at>stamp+interval '15 minutes'
  OR jsonb_typeof(body) IS DISTINCT FROM 'object' OR (SELECT count(*) FROM jsonb_object_keys(body))<>4
  OR body->>'type' IS DISTINCT FROM 'ACTIVITY_TYPE_CREATE_SUB_ORGANIZATION_V8'
  OR body->>'organizationId' IS DISTINCT FROM NEW.parent_id::text
  OR body->'parameters' IS DISTINCT FROM parameters
  OR body->>'timestampMs' IS NULL OR body->>'timestampMs' !~ '^[0-9]{13}$'
  OR abs((body->>'timestampMs')::bigint-floor(extract(epoch FROM stamp)*1000)::bigint)>60000
  OR NOT EXISTS(SELECT 1 FROM iam_memberships m JOIN iam_users u ON u.id=m.user_id JOIN organizations o ON o.id=m.organization_id
    JOIN organization_financial_admission a ON a.id=o.id WHERE m.organization_id=e.organization_id AND m.user_id=e.created_by
    AND m.active AND m.role='owner' AND u.email_verified AND u.mfa_cipher IS NOT NULL AND o.status='active' AND a.allowed)
  OR EXISTS(SELECT 1 FROM native_wallet_accounts a WHERE a.organization_id=NEW.organization_id)
  OR (NOT legacy AND EXISTS(SELECT 1 FROM native_wallet_enrollments other WHERE other.organization_id=NEW.organization_id AND other.id<>NEW.enrollment_id
    AND (other.dispatch_attempts<>0 OR other.provider_suborganization IS NOT NULL OR other.state IN('dispatching','unknown_outcome'))))
  -- A consumed legacy attempt stays blocked, including reviewed founder history.
  OR (NOT legacy AND EXISTS(SELECT 1 FROM turnkey_oneoff_creations g WHERE g.organization_id=NEW.organization_id
    AND NOT(g.dispatch_attempts=0 AND g.state='expired' AND g.closed_at IS NOT NULL)))
  OR EXISTS(SELECT 1 FROM native_browser_oneoff_scopes s WHERE s.organization_id=NEW.organization_id
    AND NOT(s.dispatch_attempts=0 AND s.state='expired' AND s.closed_at IS NOT NULL))
  OR EXISTS(SELECT 1 FROM native_browser_provisioner_dispatches d WHERE d.approval_id=NEW.approval_id
    AND (d.approval_sha256<>NEW.approval_sha256 OR d.parent_id<>NEW.parent_id OR d.service_user_id<>NEW.service_user_id
      OR d.expires_at<>NEW.expires_at OR d.maximum_creations<>NEW.maximum_creations))
  OR (SELECT count(*) FROM native_browser_provisioner_dispatches d WHERE d.approval_id=NEW.approval_id)>=NEW.maximum_creations
 THEN RAISE EXCEPTION 'fresh bounded customer-exclusive provisioning admission required; preserve original outcome';END IF;
 RETURN NEW;
END $$;
CREATE TRIGGER native_browser_provisioner_dispatch_bound BEFORE INSERT ON native_browser_provisioner_dispatches
 FOR EACH ROW EXECUTE FUNCTION native_browser_provisioner_dispatch_guard();
CREATE TRIGGER native_browser_provisioner_dispatch_immutable BEFORE UPDATE OR DELETE ON native_browser_provisioner_dispatches
 FOR EACH ROW EXECUTE FUNCTION native_financial_append_only();
CREATE TRIGGER native_browser_provisioner_dispatch_no_truncate BEFORE TRUNCATE ON native_browser_provisioner_dispatches
 FOR EACH STATEMENT EXECUTE FUNCTION native_financial_append_only();

CREATE FUNCTION native_browser_provisioner_cross_path_fence() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
 PERFORM 1 FROM organizations WHERE id=NEW.organization_id FOR UPDATE;
 IF EXISTS(SELECT 1 FROM native_browser_provisioner_dispatches d WHERE d.organization_id=NEW.organization_id)
 THEN RAISE EXCEPTION 'original service-user creation already reserved; reconcile without another dispatch';END IF;
 RETURN NEW;
END $$;
-- These execute before the existing scope-context trigger by trigger-name order.
-- They add a cross-path fence without replacing any native history/transition rule.
CREATE TRIGGER native_browser_provisioner_native_fence BEFORE INSERT OR UPDATE ON native_browser_oneoff_scopes
 FOR EACH ROW WHEN(NEW.state IN('prepared','submitting')) EXECUTE FUNCTION native_browser_provisioner_cross_path_fence();
CREATE TRIGGER native_browser_provisioner_legacy_insert_fence BEFORE INSERT ON turnkey_oneoff_creations
 FOR EACH ROW WHEN(NEW.state IN('prepared','reserved') OR NEW.dispatch_attempts=1)
 EXECUTE FUNCTION native_browser_provisioner_cross_path_fence();
CREATE TRIGGER native_browser_provisioner_legacy_update_fence BEFORE UPDATE ON turnkey_oneoff_creations
 FOR EACH ROW WHEN(NEW.state IN('prepared','reserved') OR (OLD.dispatch_attempts=0 AND NEW.dispatch_attempts=1))
 EXECUTE FUNCTION native_browser_provisioner_cross_path_fence();
CREATE TRIGGER native_browser_provisioner_platform_insert_fence BEFORE INSERT ON native_wallet_enrollments
 FOR EACH ROW WHEN(NEW.dispatch_attempts=1) EXECUTE FUNCTION native_browser_provisioner_cross_path_fence();
CREATE TRIGGER native_browser_provisioner_platform_update_fence BEFORE UPDATE ON native_wallet_enrollments
 FOR EACH ROW WHEN(OLD.dispatch_attempts=0 AND NEW.dispatch_attempts=1)
 EXECUTE FUNCTION native_browser_provisioner_cross_path_fence();

CREATE FUNCTION native_browser_provisioner_resolution_guard() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE d native_browser_provisioner_dispatches;e native_wallet_enrollments;p jsonb;
BEGIN
 PERFORM 1 FROM organizations WHERE id=NEW.organization_id FOR UPDATE;
 SELECT * INTO STRICT d FROM native_browser_provisioner_dispatches WHERE enrollment_id=NEW.enrollment_id;
 SELECT * INTO STRICT e FROM native_wallet_enrollments WHERE id=NEW.enrollment_id FOR UPDATE;
 p=NEW.evidence_document::jsonb;
 IF d.organization_id<>NEW.organization_id OR e.organization_id<>d.organization_id OR e.created_by<>d.owner_id
  OR e.state<>'awaiting_manual_approval' OR e.browser_provisioning_method<>'manual_oneoff'
  OR e.authorization_method<>'browser_key' OR e.attestation_sha256<>d.registration_sha256
  OR encode(sha256(convert_to(e.browser_public_key,'UTF8')),'hex')<>d.public_key_sha256
  OR NEW.provider_activity='00000000-0000-0000-0000-000000000000' OR NEW.provider_child=d.parent_id
  OR NEW.provider_child='00000000-0000-0000-0000-000000000000' OR NEW.provider_wallet='00000000-0000-0000-0000-000000000000'
  OR NEW.customer_root IN(d.service_user_id,'00000000-0000-0000-0000-000000000000'::uuid)
  OR p->>'enrollment_id' IS DISTINCT FROM d.enrollment_id::text OR p->>'organization_id' IS DISTINCT FROM d.organization_id::text
  OR p->>'owner_id' IS DISTINCT FROM d.owner_id::text OR p->>'parent_id' IS DISTINCT FROM d.parent_id::text
  OR p->>'service_user_id' IS DISTINCT FROM d.service_user_id::text OR p->>'approval_id' IS DISTINCT FROM d.approval_id::text
  OR p->>'approval_sha256' IS DISTINCT FROM d.approval_sha256 OR p->>'request_sha256' IS DISTINCT FROM d.request_sha256
  OR p->>'public_key_sha256' IS DISTINCT FROM d.public_key_sha256 OR p->>'registration_sha256' IS DISTINCT FROM d.registration_sha256
  OR p->>'legacy_clearance_scope_id' IS DISTINCT FROM d.legacy_clearance_scope_id::text
  OR p->>'legacy_recheck_sha256' IS DISTINCT FROM d.legacy_recheck_sha256
  OR p->>'provider_activity' IS DISTINCT FROM NEW.provider_activity::text OR p->>'provider_child' IS DISTINCT FROM NEW.provider_child::text
  OR p->>'provider_wallet' IS DISTINCT FROM NEW.provider_wallet::text OR p->>'customer_root' IS DISTINCT FROM NEW.customer_root::text
  OR p->'customer_exclusive_root_verified' IS DISTINCT FROM 'true'::jsonb OR p->'platform_signing_authority_absent' IS DISTINCT FROM 'true'::jsonb
  OR p->'completed_provider_creation_verified' IS DISTINCT FROM 'true'::jsonb OR p->'old_case_clearance_retained' IS DISTINCT FROM 'true'::jsonb
  OR p ? 'native_parent_approval_verified'
 THEN RAISE EXCEPTION 'exact independently verified service-user result required';END IF;
 RETURN NEW;
END $$;
CREATE TRIGGER native_browser_provisioner_resolution_bound BEFORE INSERT ON native_browser_provisioner_resolutions
 FOR EACH ROW EXECUTE FUNCTION native_browser_provisioner_resolution_guard();
CREATE TRIGGER native_browser_provisioner_resolution_immutable BEFORE UPDATE OR DELETE ON native_browser_provisioner_resolutions
 FOR EACH ROW EXECUTE FUNCTION native_financial_append_only();
CREATE TRIGGER native_browser_provisioner_resolution_no_truncate BEFORE TRUNCATE ON native_browser_provisioner_resolutions
 FOR EACH STATEMENT EXECUTE FUNCTION native_financial_append_only();

-- Preserve every original immutability and transition condition. The additional
-- branch accepts distinctly typed automated evidence, never a fabricated vote.
CREATE OR REPLACE FUNCTION native_browser_manual_enrollment_guard() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE k text;
BEGIN
 IF TG_OP='DELETE' THEN RAISE EXCEPTION 'browser enrollment history is retained';END IF;
 IF (to_jsonb(NEW)-ARRAY['state','credential_id','attestation_sha256','attestation_cipher','provider_suborganization','provider_wallet','provider_customer_root','provider_activity','last_code','updated_at']) IS DISTINCT FROM
 (to_jsonb(OLD)-ARRAY['state','credential_id','attestation_sha256','attestation_cipher','provider_suborganization','provider_wallet','provider_customer_root','provider_activity','last_code','updated_at'])
 THEN RAISE EXCEPTION 'original manual browser context is immutable';END IF;
 FOREACH k IN ARRAY ARRAY['credential_id','attestation_sha256','attestation_cipher','provider_suborganization','provider_wallet','provider_customer_root','provider_activity'] LOOP
  IF to_jsonb(OLD)->k<>'null'::jsonb AND to_jsonb(NEW)->k IS DISTINCT FROM to_jsonb(OLD)->k THEN RAISE EXCEPTION 'customer browser identity cannot be replaced';END IF;
 END LOOP;
 IF NOT(NEW.state=OLD.state OR OLD.state='awaiting_credential' AND NEW.state IN('awaiting_manual_approval','expired','cancelled_authorization') OR OLD.state='awaiting_manual_approval' AND NEW.state IN('connected','quarantined','cancelled_authorization') OR OLD.state='connected' AND NEW.state='quarantined')
 THEN RAISE EXCEPTION 'manual browser enrollment transition forbidden';END IF;
 IF NEW.state='connected' THEN
  IF NOT EXISTS(SELECT 1 FROM native_browser_oneoff_resolutions r JOIN native_browser_oneoff_scopes s ON s.id=r.scope_id WHERE r.organization_id=NEW.organization_id AND r.enrollment_id=NEW.id AND s.owner_id=NEW.created_by AND s.public_key_sha256=encode(sha256(convert_to(NEW.browser_public_key,'UTF8')),'hex') AND s.registration_sha256=NEW.attestation_sha256 AND r.provider_child=NEW.provider_suborganization AND r.provider_wallet=NEW.provider_wallet AND r.customer_root=NEW.provider_customer_root AND r.provider_activity=NEW.provider_activity)
  THEN
   IF NOT EXISTS(SELECT 1 FROM native_browser_provisioner_resolutions r JOIN native_browser_provisioner_dispatches d ON d.enrollment_id=r.enrollment_id AND d.organization_id=r.organization_id
    WHERE r.organization_id=NEW.organization_id AND r.enrollment_id=NEW.id AND d.owner_id=NEW.created_by
    AND d.public_key_sha256=encode(sha256(convert_to(NEW.browser_public_key,'UTF8')),'hex') AND d.registration_sha256=NEW.attestation_sha256
    AND r.provider_child=NEW.provider_suborganization AND r.provider_wallet=NEW.provider_wallet AND r.customer_root=NEW.provider_customer_root AND r.provider_activity=NEW.provider_activity)
   THEN RAISE EXCEPTION 'verified original browser provider result required';END IF;
  END IF;
 END IF;
 RETURN NEW;
END $$;
