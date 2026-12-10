// Private operator utility, never included in the customer frontend. It uses the
// founder's device directly; no cookie, API key or credential store is read.
// A committed Rust/SQL reservation MUST precede producing its reviewed input.
export async function approveOneoff(review) {
  if (window.location.origin !== 'https://app.turnkey.com' || window.top !== window) {
    throw new Error('Use the existing top-level Turnkey dashboard only');
  }
  const attempt = review?.plan?.id;
  const legacyCases = ['ff2cd097-f846-4453-b395-a2c944c85771','f1577464-b68b-43c1-abc2-da162d1b7f17'];
  const continuation = review?.reservation?.continuation;
  const continuing = !legacyCases.includes(attempt);
  const uuid = v => typeof v === 'string' && /^[a-f0-9]{8}-[a-f0-9]{4}-[a-f0-9]{4}-[a-f0-9]{4}-[a-f0-9]{12}$/.test(v) && v !== '00000000-0000-0000-0000-000000000000';
  if ((continuing && (!uuid(attempt) || !continuation)) || (!continuing && continuation != null)) {
    throw new Error('Explicitly reviewed original or evidence-gated continuation attempt required');
  }
  const parent = '60d45888-5f74-48f4-bfcf-104c6ff09050';
  const org = 'ecf48dc3-0ae8-4f64-b59a-14350d0b6dd8';
  const owner = '163af4f1-ed18-4aad-ba8f-a791e2464c2e';
  const {plan, reservation, rootCredentials} = review;
  const params = plan?.parameters;
  const fail = () => { throw new Error('Original reviewed reservation required'); };
  const utc = s => typeof s === 'string' && /^\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d(?:\.\d{1,6})?$/.test(s) ? Date.parse(s + 'Z') : NaN;
  const start = utc(reservation?.armed_at_utc), end = utc(reservation?.expires_at_utc);
  if (plan?.id !== attempt || plan.organization_id !== org || plan.owner_id !== owner || plan.provider_parent !== parent ||
      reservation?.id !== attempt || reservation.organization_id !== org || reservation.provider_parent !== parent ||
      reservation.activity_type !== 'ACTIVITY_TYPE_CREATE_SUB_ORGANIZATION_V8' ||
      reservation.state !== 'reserved' || reservation.dispatch_attempts !== 1 || reservation.closed_at !== null ||
      reservation.new_provider_permission_granted !== false || !Number.isFinite(start) || !Number.isFinite(end) ||
      end <= start || end - start > 900_000 || Date.now() < start || Date.now() >= end ||
      !/^[a-f0-9]{64}$/.test(reservation.intent_sha256 ?? '') ||
      !Array.isArray(rootCredentials) || !rootCredentials.length || rootCredentials.length > 20 ||
      rootCredentials.some(v => typeof v !== 'string' || !/^[A-Za-z0-9_-]{20,2048}$/.test(v)) ||
      new Set(rootCredentials).size !== rootCredentials.length) fail();
  const expectedAccounts = [
    {addressFormat:'ADDRESS_FORMAT_SOLANA',curve:'CURVE_ED25519',path:"m/44'/501'/0'/0'",pathFormat:'PATH_FORMAT_BIP32'},
    {addressFormat:'ADDRESS_FORMAT_ETHEREUM',curve:'CURVE_SECP256K1',path:"m/44'/60'/0'/0/0",pathFormat:'PATH_FORMAT_BIP32'},
  ];
  const canonical = v => JSON.stringify(v, function (key, value) {
    return value && typeof value === 'object' && !Array.isArray(value)
      ? Object.fromEntries(Object.keys(value).sort().map(k => [k, value[k]])) : value;
  });
  const users = params?.rootUsers;
  const expectedKeys = ['disableEmailAuth','disableEmailRecovery','disableOtpEmailAuth','disableSmsAuth','rootQuorumThreshold','rootUsers','subOrganizationName','wallet'];
  if (canonical(Object.keys(params ?? {}).sort()) !== canonical(expectedKeys.sort()) ||
      params.subOrganizationName !== `Azums staging control proof ${attempt}` || params.rootQuorumThreshold !== 1 ||
      ['disableEmailAuth','disableEmailRecovery','disableOtpEmailAuth','disableSmsAuth'].some(k => params[k] !== true) ||
      !Array.isArray(users) || users.length !== 1 || users[0].userName !== 'Customer wallet owner' ||
      canonical(Object.keys(users[0]).sort()) !== canonical(['apiKeys','authenticators','oauthProviders','userName']) ||
      canonical(users[0].apiKeys) !== '[]' || canonical(users[0].oauthProviders) !== '[]' ||
      !Array.isArray(users[0].authenticators) || users[0].authenticators.length !== 1 ||
      canonical(params.wallet) !== canonical({walletName:'Customer wallets',accounts:expectedAccounts})) fail();
  const encoder = new TextEncoder();
  const sha = async bytes => Array.from(new Uint8Array(await crypto.subtle.digest('SHA-256', bytes))).map(x => x.toString(16).padStart(2,'0')).join('');
  const parameters = canonical(params);
  if (await sha(encoder.encode(parameters)) !== reservation.intent_sha256) fail();
  if (continuing) {
    const c = continuation, hex = v => typeof v === 'string' && /^[a-f0-9]{64}$/.test(v);
    if (!uuid(c.authorization_id) || !uuid(c.predecessor_id) || c.authorization_id === attempt || c.predecessor_id === attempt ||
        c.authorization_id === c.predecessor_id || c.candidate_id !== attempt || c.organization_id !== org ||
        c.owner_id !== owner || c.provider_parent !== parent || c.intent_sha256 !== reservation.intent_sha256 ||
        !hex(c.evidence_sha256) || !hex(c.registration_sha256) || !hex(c.scope_approval_sha256) || !hex(c.intent_approval_sha256) ||
        c.scope_approval_sha256 === c.intent_approval_sha256 || c.predecessor_closed !== true ||
        c.complete_activity_inventory !== true || c.complete_child_inventory !== true || c.credential_lookup_empty !== true ||
        !Number.isSafeInteger(c.scope_expires_epoch) || !Number.isSafeInteger(c.intent_expires_epoch) ||
        end > Math.min(c.scope_expires_epoch,c.intent_expires_epoch) * 1000 ||
        !((c.proof_kind === 'expired_without_reservation' && c.original_state === 'expired' &&
            c.original_dispatch_attempts === 0 && c.original_activity_id === null && c.original_activity_status === 'not_submitted') ||
          (c.proof_kind === 'provider_rejected_before_execution' && ['unknown','failed','expired'].includes(c.original_state) &&
            c.original_dispatch_attempts === 1 && uuid(c.original_activity_id) && c.original_activity_status === 'ACTIVITY_STATUS_REJECTED') ||
          (c.proof_kind === 'bounded_original_request_not_accepted' && c.predecessor_id === 'f1577464-b68b-43c1-abc2-da162d1b7f17' &&
            c.original_state === 'unknown' && c.original_dispatch_attempts === 1 && c.original_activity_id === null &&
            c.original_activity_status === 'no_accepted_original_activity' &&
            c.all_activity_states_checked === true && c.includes_parent_inception_activity === true &&
            c.dispatcher_audit_sha256 === '319d71b8496dc5197bf8a082657e9108f8c71dd3a79c213d71a333cecd7946cf' &&
            c.request_timestamp_upper_bound_ms === 1795157922213 && uuid(c.original_case_disposition_id) &&
            ![c.authorization_id,c.predecessor_id,attempt].includes(c.original_case_disposition_id) && hex(c.disposition_approval_sha256) &&
            ![c.scope_approval_sha256,c.intent_approval_sha256].includes(c.disposition_approval_sha256) &&
            Number.isSafeInteger(c.provider_clock_epoch) &&
            Date.parse(c.provider_date_header) === c.provider_clock_epoch * 1000 &&
            Math.abs(c.provider_clock_epoch * 1000 - start) <= 300_000 &&
            c.provider_clock_epoch * 1000 > c.request_timestamp_upper_bound_ms + 3_900_000 &&
            start > c.request_timestamp_upper_bound_ms + 3_900_000))) fail();
    const a = users[0].authenticators[0].attestation;
    if (!a || typeof a.credentialId !== 'string' || typeof a.clientDataJson !== 'string' || typeof a.attestationObject !== 'string' || !Array.isArray(a.transports)) fail();
    // Match Rust's typed registration order; canonical object order differs.
    const registration = JSON.stringify({credentialId:a.credentialId,clientDataJson:a.clientDataJson,attestationObject:a.attestationObject,transports:a.transports});
    if (await sha(encoder.encode(registration)) !== c.registration_sha256) fail();
  }
  const marker = 'azums-oneoff-device:' + attempt;
  const workspaceMarker = 'azums-oneoff-workspace:' + org;
  const continuationMarker = 'azums-oneoff-workspace-continuation:' + org;
  const oldWorkspace = sessionStorage.getItem(workspaceMarker);
  const legacyMarkers = legacyCases.filter(id => sessionStorage.getItem('azums-oneoff-device:' + id));
  if (sessionStorage.getItem(marker) || sessionStorage.getItem(continuationMarker)) {
    throw new Error('Original attempt already opened; reconcile without retry');
  }
  if (continuing) {
    const c = continuation;
    if (legacyMarkers.some(id => id !== c.predecessor_id) ||
        (c.proof_kind === 'expired_without_reservation' && (oldWorkspace || sessionStorage.getItem('azums-oneoff-device:' + c.predecessor_id)))) {
      throw new Error('Original attempt already opened; continuation conflicts with browser history');
    }
    if (oldWorkspace) {
      let old; try { old = JSON.parse(oldWorkspace); } catch { fail(); }
      if (old?.state !== 'consumed' || old.attempt_id !== c.predecessor_id) fail();
    }
  } else if (oldWorkspace || legacyMarkers.length) {
    throw new Error('Original attempt already opened; reconcile without retry');
  }
  const approved = window.confirm(
    'AZUMS PRIVATE OPERATOR UTILITY — this is not a Turnkey dashboard feature.\n\n' +
    'Create ONE UNFUNDED customer workspace with Solana and EVM accounts.\n' +
    `Customer: ${org}\nParent: ${parent}\nAttempt: ${attempt}\n` +
    `Exact intent SHA-256: ${reservation.intent_sha256}\nExpires (UTC): ${reservation.expires_at_utc}Z\n\n` +
    'Your existing Turnkey root passkey approves this exact request directly. The child has one customer passkey only. ' +
    'No platform policy, signing, export, recovery, funding or broadcast permission is granted. ' +
    'The durable Azums guard admits one attempt; Turnkey root itself has no provider-enforced one-use counter.\n\n' +
    'Review the complete frozen intent file first. Continue to your device approval?'
  );
  if (!approved) return {state:'not_submitted',reason:'review_declined'};
  if (Date.now() >= end) throw new Error('Original window expired; do not retry');
  // Persist before opening the device prompt. Even a cancelled or lost result is
  // never automatically retried. No assertion or secret is persisted.
  sessionStorage.setItem(marker, JSON.stringify({state:'consumed',at:new Date().toISOString()}));
  if (continuing) {
    sessionStorage.setItem(continuationMarker, JSON.stringify({state:'consumed',attempt_id:attempt,predecessor_id:continuation.predecessor_id,authorization_id:continuation.authorization_id,at:new Date().toISOString()}));
  } else {
    sessionStorage.setItem(workspaceMarker, JSON.stringify({state:'consumed',attempt_id:attempt,at:new Date().toISOString()}));
  }
  const body = JSON.stringify({type:'ACTIVITY_TYPE_CREATE_SUB_ORGANIZATION_V8',timestampMs:String(Date.now()),organizationId:parent,parameters:JSON.parse(parameters)});
  const hash = await sha(encoder.encode(body));
  const decode = s => Uint8Array.from(atob(s.replace(/-/g,'+').replace(/_/g,'/').padEnd(Math.ceil(s.length/4)*4,'=')), c => c.charCodeAt(0));
  const encode = b => btoa(String.fromCharCode(...new Uint8Array(b))).replace(/=/g,'').replace(/\+/g,'-').replace(/\//g,'_');
  let dispatched = false;
  try {
    const credential = await navigator.credentials.get({publicKey:{rpId:'turnkey.com',challenge:encoder.encode(hash),userVerification:'required',timeout:Math.min(120_000,end-Date.now()),allowCredentials:rootCredentials.map(id => ({type:'public-key',id:decode(id)}))}});
    if (Date.now() >= end || !credential || !rootCredentials.includes(credential.id)) throw new Error('Original device approval unavailable or expired');
    const response = credential.response;
    const data = JSON.parse(new TextDecoder().decode(response.clientDataJSON));
    const auth = new Uint8Array(response.authenticatorData);
    if (data.type !== 'webauthn.get' || data.origin !== 'https://app.turnkey.com' || data.challenge !== encode(encoder.encode(hash)) ||
        data.crossOrigin === true || (data.topOrigin && data.topOrigin !== data.origin) || auth.length < 37 ||
        (auth[32] & 5) !== 5 || encode(auth.slice(0,32)) !== encode(await crypto.subtle.digest('SHA-256',encoder.encode('turnkey.com')))) {
      throw new Error('Original verified device context required');
    }
    const stamp = JSON.stringify({credentialId:credential.id,authenticatorData:encode(response.authenticatorData),clientDataJson:encode(response.clientDataJSON),signature:encode(response.signature)});
    if (Date.now() >= end) throw new Error('Original window expired before submission');
    dispatched = true;
    const reply = await fetch('https://api.turnkey.com/public/v1/submit/create_sub_organization',{
      method:'POST',headers:{'Content-Type':'application/json','X-Stamp-Webauthn':stamp},body,
      credentials:'omit',redirect:'error',cache:'no-store',referrerPolicy:'no-referrer',signal:AbortSignal.timeout(Math.max(1,Math.min(20_000,end-Date.now()))),
    });
    // Provider replies can contain public attestations. Retain only the activity
    // identifier; Rust independently re-reads the complete authoritative result.
    const raw = await reply.text();
    if (raw.length > 2_000_000) throw new Error('Provider reply exceeds bound');
    const activity = JSON.parse(raw).activity;
    const id = activity?.id;
    if (!reply.ok || typeof id !== 'string' || !/^[a-f0-9-]{36}$/.test(id)) throw new Error('Reconcile original provider result');
    const result = {state:'submitted_requires_rust_reconciliation',activity_id:id,request_sha256:await sha(encoder.encode(body)),intent_sha256:reservation.intent_sha256};
    // The only DOM output is a clearly labelled, non-sensitive result identifier.
    const output = document.createElement('pre');output.id='azums-oneoff-device-result';output.textContent='AZUMS PRIVATE OPERATOR RESULT\n'+JSON.stringify(result,null,2);document.body.prepend(output);
    return result;
  } catch {
    const state = dispatched ? 'unknown_outcome' : 'not_submitted_device_unavailable';
    const output = document.createElement('pre');output.id='azums-oneoff-device-result';output.textContent=`AZUMS PRIVATE OPERATOR RESULT: ${state}. Do not retry; reconcile or close the original guard.`;document.body.prepend(output);
    return {state};
  }
}
