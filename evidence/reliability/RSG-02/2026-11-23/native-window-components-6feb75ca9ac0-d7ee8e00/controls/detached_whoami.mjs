// Private read-only operator utility. The browser makes ZERO network requests.
// The native approval is encrypted to a temporary local operator key before
// leaving this provider origin. It authorizes only the frozen whoami request.
export async function installDetachedWhoami(review) {
  const origin='https://app.turnkey.com',parent='60d45888-5f74-48f4-bfcf-104c6ff09050';
  const validWindow=t=>Number.isSafeInteger(t?.issued_epoch)&&Number.isSafeInteger(t?.expires_epoch)&&t.issued_epoch*1000<=Date.now()&&t.expires_epoch*1000>Date.now()&&t.expires_epoch>t.issued_epoch&&t.expires_epoch-t.issued_epoch<=300;
  const pending=review?.activation_pending===true;
  if(location.origin!==origin||window.top!==window||!isSecureContext||review?.parent!==parent||
     !/^[a-f0-9]{32}$/.test(review.nonce)||(!pending&&!validWindow(review))||!Array.isArray(review.credentials)||review.credentials.length!==1||
     !review.credentials.every(c=>/^[A-Za-z0-9_-]{20,2048}$/.test(c))||review.public_key?.kty!=='RSA'||review.public_key?.d)throw Error('Exact fresh read-only scope required');
  const marker='azums-detached-whoami:'+review.nonce;
  if(sessionStorage.getItem(marker)||document.getElementById('azums-detached-whoami'))throw Error('Original read-only proof exists; no retry');
  sessionStorage.setItem(marker,'prepared');
  let timing=pending?null:review;
  const encode=b=>btoa(String.fromCharCode(...new Uint8Array(b))).replace(/=/g,'').replace(/\+/g,'-').replace(/\//g,'_');
  const decode=s=>Uint8Array.from(atob(s.replace(/-/g,'+').replace(/_/g,'/').padEnd(Math.ceil(s.length/4)*4,'=')),c=>c.charCodeAt(0));
  const bytes=s=>new TextEncoder().encode(s);
  const body=JSON.stringify({organizationId:parent});
  const hash=Array.from(new Uint8Array(await crypto.subtle.digest('SHA-256',bytes(body))),b=>b.toString(16).padStart(2,'0')).join('');
  const key=await crypto.subtle.importKey('jwk',review.public_key,{name:'RSA-OAEP',hash:'SHA-256'},false,['encrypt']);
  const card=document.createElement('section');card.id='azums-detached-whoami';
  card.style.cssText='position:fixed;inset:24px;z-index:2147483647;background:#101b24;color:white;padding:24px;font:18px system-ui;border:2px solid #10b981;border-radius:12px;overflow:auto';
  const title=document.createElement('h1');title.textContent='Azums private read-only connection check';
  const description=document.createElement('p');description.textContent='Approve only a Turnkey parent identity query. Your native passkey stays on your device. The resulting one-query authorization is encrypted to this local operator before handoff. No wallet creation, provider policy change, transaction signing, key export or funds movement is permitted.';
  const result=document.createElement('pre');result.id='azums-detached-whoami-result';result.style.whiteSpace='pre-wrap';result.textContent=(pending?'PREPARED_NO_TIMER_OR_NATIVE_REQUEST':'AWAITING_NATIVE_READ_ONLY_APPROVAL')+'\nProof: '+review.nonce;
  const button=document.createElement('button');button.textContent='Approve encrypted read-only connection check';button.style.cssText='padding:16px;background:#059669;color:white;font:inherit;border:0;border-radius:8px';
  button.disabled=pending;
  card.append(title,description,result,button);document.body.prepend(card);
  card.addEventListener('azums-arm-detached-whoami',event=>{
    const d=event.detail;
    if(!pending||timing||d?.nonce!==review.nonce||!validWindow(d)||!/^[a-f0-9]{64}$/.test(d.founder_decision_sha256))return;
    timing={issued_epoch:d.issued_epoch,expires_epoch:d.expires_epoch};button.disabled=false;result.textContent='AWAITING_NATIVE_READ_ONLY_APPROVAL\nProof: '+review.nonce;
  });
  button.onclick=async()=>{
    if(button.disabled||!timing||Date.now()>=timing.expires_epoch*1000)return;
    button.disabled=true;sessionStorage.setItem(marker,'native_approval_requested_no_retry');
    try{
      result.textContent='NATIVE_READ_ONLY_APPROVAL_REQUIRED';
      const credential=await navigator.credentials.get({publicKey:{rpId:'turnkey.com',challenge:bytes(hash),userVerification:'required',
        timeout:Math.min(120000,timing.expires_epoch*1000-Date.now()),allowCredentials:review.credentials.map(id=>({type:'public-key',id:decode(id)}))}});
      if(!credential||!review.credentials.includes(credential.id)||Date.now()>=timing.expires_epoch*1000)throw Error('Device unavailable');
      const r=credential.response,client=JSON.parse(new TextDecoder().decode(r.clientDataJSON)),auth=new Uint8Array(r.authenticatorData);
      if(client.type!=='webauthn.get'||client.origin!==origin||client.challenge!==encode(bytes(hash))||client.crossOrigin===true||
        (client.topOrigin&&client.topOrigin!==origin)||auth.length<37||(auth[32]&5)!==5||
        encode(auth.slice(0,32))!==encode(await crypto.subtle.digest('SHA-256',bytes('turnkey.com'))))throw Error('Exact native context required');
      const stamp={credentialId:credential.id,authenticatorData:encode(r.authenticatorData),clientDataJson:encode(r.clientDataJSON),signature:encode(r.signature)};
      const aes=crypto.getRandomValues(new Uint8Array(32)),iv=crypto.getRandomValues(new Uint8Array(12));
      const aesKey=await crypto.subtle.importKey('raw',aes,'AES-GCM',false,['encrypt']);
      const payload=bytes(JSON.stringify({nonce:review.nonce,body,stamp}));
      const aad=bytes('AZUMS-READ-ONLY-WHOAMI:'+review.nonce);
      const data=await crypto.subtle.encrypt({name:'AES-GCM',iv,additionalData:aad},aesKey,payload);
      const wrapped=await crypto.subtle.encrypt('RSA-OAEP',key,aes);aes.fill(0);
      const envelope={version:1,nonce:review.nonce,key:encode(wrapped),iv:encode(iv),data:encode(data)};
      const output=document.createElement('textarea');output.id='azums-detached-whoami-capsule';output.setAttribute('aria-label','Encrypted read-only approval capsule');output.readOnly=true;output.value=JSON.stringify(envelope);output.style.cssText='width:95%;height:100px';card.append(output);
      result.textContent='ENCRYPTED_READ_ONLY_APPROVAL_READY\nNo browser API request was sent. This is not a verified provider result.';
    }catch{result.textContent='READ_ONLY_DEVICE_OR_ENCRYPTION_FAILED_NO_RETRY';}
  };
}
