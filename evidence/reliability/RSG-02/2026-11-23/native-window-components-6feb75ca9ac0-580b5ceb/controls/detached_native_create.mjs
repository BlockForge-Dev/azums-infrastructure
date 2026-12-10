// Private operator handoff; not part of the customer frontend. ZERO fetch calls.
export async function installDetachedNativeCreate(review) {
  const origin='https://app.turnkey.com',parent='60d45888-5f74-48f4-bfcf-104c6ff09050';
  const attempt='314db30e-3943-47f9-9409-8db7f479451b',intent='98ec4471c74dcadf92280429ea4e877bedd7521c4f95d21375f763e7a4dc3f7d';
  const hex=b=>Array.from(new Uint8Array(b),v=>v.toString(16).padStart(2,'0')).join('');
  const bytes=s=>new TextEncoder().encode(s);
  const sha=async s=>hex(await crypto.subtle.digest('SHA-256',bytes(s)));
  const encode=b=>btoa(String.fromCharCode(...new Uint8Array(b))).replace(/=/g,'').replace(/\+/g,'-').replace(/\//g,'_');
  const decode=s=>Uint8Array.from(atob(s.replace(/-/g,'+').replace(/_/g,'/').padEnd(Math.ceil(s.length/4)*4,'=')),c=>c.charCodeAt(0));
  if(location.origin!==origin||window.top!==window||!isSecureContext||review?.activation_pending!==true||review.parent!==parent||review.attempt_id!==attempt||
    !/^[a-f0-9]{32}$/.test(review.nonce)||!/^[a-f0-9]{8}-[a-f0-9]{4}-[a-f0-9]{4}-[a-f0-9]{4}-[a-f0-9]{12}$/.test(review.window_id)||review.window_id===attempt||
    !Array.isArray(review.credentials)||review.credentials.length!==1||!review.credentials.every(c=>/^[A-Za-z0-9_-]{20,2048}$/.test(c))||review.public_key?.kty!=='RSA'||['d','p','q','dp','dq','qi','oth'].some(k=>k in review.public_key))throw Error('Exact unarmed native creation scope required');
  const marker='azums-native-create:'+review.window_id;
  if(sessionStorage.getItem(marker)||document.getElementById('azums-native-create'))throw Error('Existing creation scope retained; no retry');
  sessionStorage.setItem(marker,'prepared_no_authority');
  const key=await crypto.subtle.importKey('jwk',review.public_key,{name:'RSA-OAEP',hash:'SHA-256'},false,['encrypt']);
  let active=null,arming=false;
  const card=document.createElement('section');card.id='azums-native-create';
  card.style.cssText='position:fixed;inset:24px;z-index:2147483647;background:#101b24;color:white;padding:24px;font:18px system-ui;border:2px solid #10b981;border-radius:12px;overflow:auto';
  const title=document.createElement('h1');title.textContent='Azums private one-time customer wallet setup';
  const description=document.createElement('p');description.textContent='Create exactly one unfunded workspace for Obinna Victor using the customer passkey already saved on Azums. It contains one Solana and one EVM account. Azums receives no customer signing, export, recovery or funds authority, and no reusable provider permission. Your Turnkey device approval authorizes this creation only; ownership is independently checked afterward.';
  const result=document.createElement('pre');result.id='azums-native-create-result';result.style.whiteSpace='pre-wrap';result.textContent='PREPARED_NO_TIMER_OR_NATIVE_REQUEST\nProof: '+review.nonce;
  const button=document.createElement('button');button.textContent='Approve one unfunded customer workspace';button.disabled=true;
  button.style.cssText='padding:16px;background:#059669;color:white;font:inherit;border:0;border-radius:8px';
  card.append(title,description,result,button);document.body.prepend(card);
  card.addEventListener('azums-arm-native-create',async event=>{
    const d=event.detail;
    if(active||arming||d?.nonce!==review.nonce||d.window_id!==review.window_id||!/^[a-f0-9]{64}$/.test(d.founder_decision_sha256)||
      !Number.isSafeInteger(d.issued_epoch)||!Number.isSafeInteger(d.expires_epoch)||d.issued_epoch*1000>Date.now()||d.expires_epoch*1000<=Date.now()+360000||d.expires_epoch-d.issued_epoch>900||
      typeof d.body!=='string'||d.body.length>32768||!/^[a-f0-9]{64}$/.test(d.request_sha256))return;
    arming=true;
    try{
      const body=JSON.parse(d.body);
      if(Object.keys(body).length!==4||body.type!=='ACTIVITY_TYPE_CREATE_SUB_ORGANIZATION_V8'||body.organizationId!==parent||body.timestampMs!==String(d.issued_epoch*1000)||
        body.parameters?.subOrganizationName!=='Azums staging control proof '+attempt||await sha(d.body)!==d.request_sha256||await sha(JSON.stringify(body.parameters))!==intent)throw Error('Frozen request mismatch');
      active={...d};button.disabled=false;result.textContent='AWAITING_ONE_UNFUNDED_CREATION_APPROVAL\nProof: '+review.nonce+'\nExpires: '+new Date(d.expires_epoch*1000).toISOString()+'\nRequest SHA-256: '+d.request_sha256;
    }catch{result.textContent='FROZEN_CREATION_SCOPE_REJECTED_NO_RETRY';}
  });
  button.onclick=async()=>{
    if(button.disabled||!active||Date.now()>=active.expires_epoch*1000-360000)return;
    button.disabled=true;sessionStorage.setItem(marker,'native_approval_requested_no_retry');
    try{
      result.textContent='NATIVE_ONE_WORKSPACE_DEVICE_APPROVAL_REQUIRED';
      const hash=await sha(active.body);
      const credential=await navigator.credentials.get({publicKey:{rpId:'turnkey.com',challenge:bytes(hash),userVerification:'required',timeout:Math.min(120000,active.expires_epoch*1000-Date.now()-360000),allowCredentials:review.credentials.map(id=>({type:'public-key',id:decode(id)}))}});
      if(!credential||!review.credentials.includes(credential.id)||Date.now()>=active.expires_epoch*1000-360000)throw Error('Native approval outside bounded dispatch time');
      const r=credential.response,client=JSON.parse(new TextDecoder().decode(r.clientDataJSON)),auth=new Uint8Array(r.authenticatorData);
      if(client.type!=='webauthn.get'||client.origin!==origin||client.challenge!==encode(bytes(hash))||client.crossOrigin===true||(client.topOrigin&&client.topOrigin!==origin)||auth.length<37||(auth[32]&5)!==5||encode(auth.slice(0,32))!==encode(await crypto.subtle.digest('SHA-256',bytes('turnkey.com'))))throw Error('Exact verified native context required');
      const stamp={credentialId:credential.id,authenticatorData:encode(r.authenticatorData),clientDataJson:encode(r.clientDataJSON),signature:encode(r.signature)};
      const aes=crypto.getRandomValues(new Uint8Array(32)),iv=crypto.getRandomValues(new Uint8Array(12));
      const aesKey=await crypto.subtle.importKey('raw',aes,'AES-GCM',false,['encrypt']);
      const payload=bytes(JSON.stringify({nonce:review.nonce,window_id:review.window_id,body:active.body,stamp}));
      const aad=bytes('AZUMS-ONE-UNFUNDED-CREATE:'+review.window_id+':'+review.nonce);
      const data=await crypto.subtle.encrypt({name:'AES-GCM',iv,additionalData:aad},aesKey,payload);
      const wrapped=await crypto.subtle.encrypt('RSA-OAEP',key,aes);aes.fill(0);
      const envelope={version:1,nonce:review.nonce,window_id:review.window_id,key:encode(wrapped),iv:encode(iv),data:encode(data)};
      const output=document.createElement('textarea');output.id='azums-native-create-capsule';output.setAttribute('aria-label','Encrypted one-workspace creation capsule');output.readOnly=true;output.value=JSON.stringify(envelope);card.append(output);
      result.textContent='ENCRYPTED_ONE_WORKSPACE_APPROVAL_READY\nNo browser provider request sent. Creation and ownership remain unverified until Rust reconciles the actual provider result.';
    }catch{result.textContent='NATIVE_CREATION_APPROVAL_OR_ENCRYPTION_FAILED_NO_RETRY';}
  };
}
