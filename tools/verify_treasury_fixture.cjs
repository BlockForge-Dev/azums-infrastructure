// Independent OpenSSL protocol-possession check. Never verifies chain ownership.
const {createPublicKey,verify,createHash}=require('node:crypto');
let raw='';process.stdin.setEncoding('utf8');process.stdin.on('data',v=>{raw+=v;if(raw.length>8192)process.exit(1);});
process.stdin.on('end',()=>{try{
 const {challenge:c,customer_signature:s}=JSON.parse(raw),fields=['protocol','environment','organization_id','treasury_id','wallet_id','binding_id','binding_revision','network_id','customer_public_key','recipient_reference','nonce','expires_at'];
 if(Object.keys(c).length!==fields.length||fields.some(f=>!(f in c))||c.protocol!=='azums-treasury-fixture-v1'||!['local','sandbox'].includes(c.environment)||!['solana-mainnet','base-mainnet'].includes(c.network_id)||c.recipient_reference!=='fixture_wallet_tr_'+c.wallet_id.replaceAll('-','')||!/^[0-9a-f]{64}$/.test(c.customer_public_key)||!/^[0-9a-f]{128}$/.test(s))throw Error('invalid public challenge');
 const ordered=Object.fromEntries(fields.map(f=>[f,c[f]])),json=JSON.stringify(ordered);
 const key=createPublicKey({key:Buffer.concat([Buffer.from('302a300506032b6570032100','hex'),Buffer.from(c.customer_public_key,'hex')]),format:'der',type:'spki'});
 if(!verify(null,Buffer.from('AZUMS-FIXTURE-ONLY|azums-fixture-signer-v1|treasury-ownership-v1|'+json),key,Buffer.from(s,'hex')))throw Error('signature mismatch');
 console.log(JSON.stringify({protocol_possession_verified:true,chain_ownership_verified:false,challenge_sha256:createHash('sha256').update(json).digest('hex')}));
 }catch{console.error('treasury protocol verification failed');process.exitCode=1;}});
