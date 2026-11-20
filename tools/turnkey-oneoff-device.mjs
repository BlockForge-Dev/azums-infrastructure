// Private operator utility, never included in the customer frontend. It uses the
// founder's device directly; no cookie, API key or credential store is read.
// A committed Rust/SQL reservation MUST precede producing its reviewed input.
export async function approveOneoff(review) {
  if (window.location.origin !== 'https://app.turnkey.com' || window.top !== window) {
    throw new Error('Use the existing top-level Turnkey dashboard only');
  }
  const attempt = review?.plan?.id;
  if (!['ff2cd097-f846-4453-b395-a2c944c85771','f1577464-b68b-43c1-abc2-da162d1b7f17'].includes(attempt)) {
    throw new Error('Explicitly reviewed original or replacement attempt required');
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
  const marker = 'azums-oneoff-device:' + attempt;
  const workspaceMarker = 'azums-oneoff-workspace:' + org;
  if (sessionStorage.getItem(marker) || sessionStorage.getItem(workspaceMarker) ||
      ['ff2cd097-f846-4453-b395-a2c944c85771','f1577464-b68b-43c1-abc2-da162d1b7f17']
        .some(id => sessionStorage.getItem('azums-oneoff-device:' + id))) {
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
  sessionStorage.setItem(workspaceMarker, JSON.stringify({state:'consumed',attempt_id:attempt,at:new Date().toISOString()}));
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
