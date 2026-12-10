// Read-only proof at the provider's own API origin. No creation/signing API.
// No assertion, signature, credential identifier, session or API key is exported.
export async function installTransportProof(review) {
  const expectedOrigin = 'https://api.turnkey.com';
  const parent = '60d45888-5f74-48f4-bfcf-104c6ff09050';
  const root = '97c7d707-69c2-4a17-9bca-0e9b5cf67f2e';
  if (location.origin !== expectedOrigin || window.top !== window || !isSecureContext ||
      !review || review.parent !== parent || review.root !== root ||
      !Array.isArray(review.credentials) || !review.credentials.length || review.credentials.length > 20 ||
      !review.credentials.every(v => typeof v === 'string' && /^[A-Za-z0-9_-]{20,2048}$/.test(v)) ||
      !/^[a-f0-9]{32}$/.test(review.nonce)) throw new Error('Exact read-only provider proof required');
  const marker = 'azums-read-only-transport-proof:' + review.nonce;
  if (sessionStorage.getItem(marker) || document.getElementById('azums-read-only-transport-proof')) {
    throw new Error('Original proof already opened; inspect it without retry');
  }
  sessionStorage.setItem(marker, 'network_preflight_started');
  const body = JSON.stringify({organizationId: parent});
  const sha = async value => Array.from(new Uint8Array(await crypto.subtle.digest('SHA-256', new TextEncoder().encode(value))), v => v.toString(16).padStart(2, '0')).join('');
  const output = document.createElement('section');
  output.id = 'azums-read-only-transport-proof';
  output.style.cssText = 'position:fixed;inset:24px;z-index:2147483647;background:#101b24;color:#fff;padding:32px;font:18px system-ui;overflow:auto;border:2px solid #10b981;border-radius:16px';
  const title = document.createElement('h1');
  title.textContent = 'Azums private read-only connection check';
  const explanation = document.createElement('p');
  explanation.textContent = 'This private Azums utility is running at the Turnkey API origin. It checks only the current parent account identity. It cannot create a wallet, grant permission, sign a transaction, export a key or move funds.';
  const state = document.createElement('pre');
  state.id = 'azums-read-only-transport-result';
  state.style.whiteSpace = 'pre-wrap';
  const button = document.createElement('button');
  button.textContent = 'Verify read-only connection with my Turnkey passkey';
  button.style.cssText = 'padding:16px;background:#059669;color:#fff;border:0;border-radius:8px;font:inherit';
  button.disabled = true;
  output.append(title, explanation, state, button);
  document.body.prepend(output);
  let calls = 0;
  const publish = value => {
    state.textContent = 'AZUMS READ-ONLY TRANSPORT RESULT\n' + JSON.stringify({...value, provider_requests: calls, wallet_creation: false, policy_changes: false, transaction_signing: false, funds_moved: false}, null, 2);
  };
  const request = headers => {
    calls += 1;
    return fetch('/public/v1/query/whoami', {method: 'POST', headers: {'Content-Type':'application/json', ...headers}, body,
      credentials:'omit', mode:'same-origin', redirect:'error', cache:'no-store', referrerPolicy:'no-referrer', signal:AbortSignal.timeout(12000)});
  };
  try {
    const response = await request({});
    // The real server must reject an unstamped request before a device prompt.
    if (![401, 403].includes(response.status)) {
      publish({status:'UNSTAMPED_PREFLIGHT_NOT_ACCEPTED', http_status:response.status});
      return;
    }
  } catch {
    publish({status:'NETWORK_PREFLIGHT_BLOCKED_NO_DEVICE_PROMPT'});
    return;
  }
  const deadline = Date.now() + 300000;
  publish({status:'REAL_SAME_ORIGIN_NETWORK_VERIFIED_AWAITING_USER_DEVICE'});
  button.disabled = false;
  button.onclick = async () => {
    if (button.disabled || Date.now() >= deadline) return;
    button.disabled = true;
    sessionStorage.setItem(marker, 'native_prompt_requested_no_retry');
    const decode = value => Uint8Array.from(atob(value.replace(/-/g,'+').replace(/_/g,'/').padEnd(Math.ceil(value.length/4)*4,'=')), c => c.charCodeAt(0));
    const encode = value => btoa(String.fromCharCode(...new Uint8Array(value))).replace(/=/g,'').replace(/\+/g,'-').replace(/\//g,'_');
    let submitted = false;
    try {
      const hash = await sha(body);
      publish({status:'NATIVE_READ_ONLY_APPROVAL_REQUIRED'});
      const credential = await navigator.credentials.get({publicKey:{rpId:'turnkey.com', challenge:new TextEncoder().encode(hash),
        userVerification:'required', timeout:Math.min(120000,deadline-Date.now()), allowCredentials:review.credentials.map(id => ({type:'public-key',id:decode(id)}))}});
      if (!credential || !review.credentials.includes(credential.id) || Date.now() >= deadline) throw new Error('Native approval unavailable');
      const response = credential.response;
      const client = JSON.parse(new TextDecoder().decode(response.clientDataJSON));
      const auth = new Uint8Array(response.authenticatorData);
      if (client.type !== 'webauthn.get' || client.origin !== expectedOrigin || client.challenge !== encode(new TextEncoder().encode(hash)) ||
          client.crossOrigin === true || (client.topOrigin && client.topOrigin !== expectedOrigin) || auth.length < 37 || (auth[32] & 5) !== 5 ||
          encode(auth.slice(0,32)) !== encode(await crypto.subtle.digest('SHA-256',new TextEncoder().encode('turnkey.com')))) throw new Error('Native context mismatch');
      const stamp = JSON.stringify({credentialId:credential.id, authenticatorData:encode(response.authenticatorData),
        clientDataJson:encode(response.clientDataJSON), signature:encode(response.signature)});
      submitted = true;
      const reply = await request({'X-Stamp-Webauthn':stamp});
      if (!reply.ok) { publish({status:'PROVIDER_REJECTED_READ_ONLY_STAMP',http_status:reply.status}); return; }
      const raw = await reply.text();
      if (raw.length > 32768) throw new Error('Bounded identity response required');
      const identity = JSON.parse(raw);
      if (identity.organizationId !== parent || identity.userId !== root) throw new Error('Parent root identity mismatch');
      publish({status:'PASS_REAL_NATIVE_READ_ONLY_TRANSPORT', origin:expectedOrigin, root_identity_verified:true,
        request_sha256:hash, provider_date:reply.headers.get('Date'), observed_utc:new Date().toISOString(), browser_security_bypassed:false});
    } catch {
      publish({status:submitted?'READ_ONLY_RESULT_UNCERTAIN_NO_RETRY':'NATIVE_DEVICE_UNAVAILABLE_OR_CONTEXT_REJECTED'});
    }
  };
}
