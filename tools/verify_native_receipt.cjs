// Independent verifier. Trust anchors and expected context must come from callers.
// A valid company signature authenticates an as-of statement, not external finality.
const {createHash,createPublicKey,verify}=require('node:crypto');
const {readFileSync}=require('node:fs');
const MAX=1048576;
const hash=b=>createHash('sha256').update(b).digest('hex');
function must(value){if(!value)throw Error('Native receipt verification failed');}
function canonical(value){
  if(typeof value==='number')must(Number.isSafeInteger(value));
  if(Array.isArray(value))return value.map(canonical);
  if(value&&typeof value==='object')return Object.fromEntries(Object.keys(value).sort().map(k=>[k,canonical(value[k])]));
  return value;
}
function verifyNativeReceipt(signed,expected){
  must(expected&&/^[a-f0-9]{64}$/.test(expected.trustedIssuerKey));
  must(signed&&typeof signed.document_bytes==='string'&&Buffer.byteLength(signed.document_bytes)<=MAX);
  must(signed.issuer_public_key===expected.trustedIssuerKey&&signed.signature_algorithm==='Ed25519'&&/^[a-f0-9]{128}$/.test(signed.signature));
  const pub=Buffer.from(expected.trustedIssuerKey,'hex');
  const key=createPublicKey({key:Buffer.concat([Buffer.from('302a300506032b6570032100','hex'),pub]),format:'der',type:'spki'});
  must(verify(null,Buffer.from('AZUMS-NATIVE-OUTCOME-V1\n'+signed.document_bytes),key,Buffer.from(signed.signature,'hex')));
  const doc=JSON.parse(signed.document_bytes);
  must(JSON.stringify(canonical(doc))===JSON.stringify(canonical(signed.document)));
  must(doc.protocol==='azums.native-outcome.v1'&&doc.environment==='staging'&&expected.environment==='staging');
  must(doc.organization_id===expected.organizationId&&doc.source_id===expected.sourceId&&doc.source_kind===expected.sourceKind);
  must(['checkout','transfer','deposit','cross_chain'].includes(doc.source_kind)&&doc.issuer_key_id===hash(pub)&&doc.as_of_snapshot===true);
  for(const k of ['independent_finality_certified','customer_ledger_credit_verified','business_fulfillment_verified','financial_credit_created'])must(doc[k]===false);
  must(doc.source_sha256===hash(JSON.stringify(canonical({record:doc.source_record,assertions:doc.business_assertions}))));
  const f=doc.facts;
  const isolated=expected.allowIsolatedTestAsset===true&&f.asset==='TEST_USDT'&&f.network==='solana_devnet';
  const token=isolated?'C9cmcgqgaD1P1wGjyHpc1SLsHCiD8VHJCKyGciPrGyDe':{base_sepolia:'0x036CbD53842c5426634e7929541eC2318f3dCF7e',solana_devnet:'4zMMC9srt5Ri5X14GAgXhaHii3GnPAEERYPJgZJDncDU'}[f.network];
  must(token&&f.token_identifier===token&&(isolated||f.asset==='USDC')&&f.decimals===6);
  must(Array.isArray(f.provider_evidence_sha256)&&f.provider_evidence_sha256.length<=1000&&f.provider_evidence_sha256.every(s=>/^[a-f0-9]{64}$/.test(s)));
  const amount=s=>{must(typeof s==='string'&&/^(0|[1-9][0-9]{0,77})$/.test(s));const n=BigInt(s);must(n<(1n<<256n));return n;};
  const expectedAmount=f.expected_raw===null?null:amount(f.expected_raw),observed=f.observed_raw===null?null:amount(f.observed_raw);
  if(['observed_complete','observed_partial'].includes(f.status)){
    must(expectedAmount!==null&&expectedAmount>0n&&observed!==null&&observed>0n&&f.provider_evidence_sha256.length>0);
    must(f.status==='observed_complete'?observed>=expectedAmount:observed<expectedAmount);
  }else if(f.status==='observed_deposit')must(expectedAmount===null&&observed!==null&&observed>0n&&f.provider_evidence_sha256.length>0);
  else if(f.status==='failed_finalized')must(observed===0n&&f.provider_evidence_sha256.length>0);
  else if(f.status==='uncertain')must(observed===null);
  else must(['pending','expired','late','review'].includes(f.status));
  if(doc.source_kind==='cross_chain'){
    const r=doc.source_record,a=amount(r.amount_raw),maximum=amount(r.max_protocol_fee_raw),minimum=amount(r.minimum_net_raw);
    must(r.id===doc.source_id&&r.source_network!==r.destination_network&&['base_sepolia','solana_devnet'].includes(r.source_network)&&r.destination_network===f.network);
    must(a>0n&&a<=100000000n&&maximum<a&&minimum===a-maximum&&expectedAmount===minimum);
    if(f.status==='observed_complete'){
      const net=amount(r.net_amount_raw),fee=amount(r.protocol_fee_raw),c=r.completion,s=r.source_observation,d=r.destination_observation;
      must(r.state==='completed'&&r.source_recovery_status==='ready'&&net>0n&&net+fee===a&&fee<=maximum&&observed===net);
      must(c.native_workflow_settlement_observed===true&&amount(c.amount_raw)===a&&amount(c.net_amount_raw)===net&&amount(c.protocol_fee_raw)===fee);
      must(JSON.stringify(canonical(c.source_burn))===JSON.stringify(canonical(s))&&JSON.stringify(canonical(c.destination_mint))===JSON.stringify(canonical(d)));
      must(s.source_burn_verified===true&&s.destination_mint_verified===false&&s.source_network===r.source_network&&s.destination_network===r.destination_network);
      must(d.destination_network===r.destination_network&&d.destination_mint_verified===true&&d.source_burn_verified===false&&amount(d.net_amount_raw)===net);
      must(typeof s.source_transaction_id==='string'&&s.source_transaction_id.length>0&&typeof d.destination_transaction_id==='string'&&d.destination_transaction_id.length>0&&s.source_transaction_id===r.source_transaction_id&&d.destination_transaction_id===r.destination_transaction_id);
      must(JSON.stringify(f.provider_evidence_sha256)===JSON.stringify([hash(JSON.stringify(canonical(s))),hash(JSON.stringify(canonical(d)))]));
    }else if(f.status==='failed_finalized')must(r.state==='source_failed');
    else must(['uncertain','pending','expired','review'].includes(f.status)&&observed===null);
  }
  must(Array.isArray(doc.business_assertions)&&doc.business_assertions.length<=100);
  const seen=new Map(),superseded=new Set();
  for(const a of doc.business_assertions){
    must(['customer_ledger_credit','business_fulfillment'].includes(a.kind)&&!seen.has(a.id)&&a.recorded_at_epoch<=doc.issued_at_epoch);
    must(typeof a.reference==='string'&&a.reference.trim()&&Buffer.byteLength(a.reference)<=160&&typeof a.statement==='string'&&a.statement.trim()&&Buffer.byteLength(a.statement)<=2000&&!/[\u0000-\u001f\u007f-\u009f]/u.test(a.reference+a.statement));
    if(a.supersedes!==null){must(seen.get(a.supersedes)===a.kind&&!superseded.has(a.supersedes));superseded.add(a.supersedes);}seen.set(a.id,a.kind);
  }
  return {status:'PASS',scope:'AUTHENTICATED_COMPANY_AS_OF_STATEMENT',receipt_id:doc.receipt_id,outcome:f.status,independent_finality_certified:false,business_assertions_independently_verified:false};
}
if(require.main===module){
  try{
    const [file,trustedIssuerKey,organizationId,sourceKind,sourceId,...extra]=process.argv.slice(2);
    must(file&&trustedIssuerKey&&organizationId&&sourceKind&&sourceId&&(extra.length===0||(extra.length===1&&extra[0]==='--allow-isolated-test-asset')));
    const raw=readFileSync(file);must(raw.length<=MAX*3);const envelope=JSON.parse(raw);
    console.log(JSON.stringify(verifyNativeReceipt(envelope.receipt??envelope,{trustedIssuerKey,organizationId,sourceKind,sourceId,environment:'staging',allowIsolatedTestAsset:extra[0]==='--allow-isolated-test-asset'})));
  }catch{console.error('Verification failed. Supply receipt file, externally trusted issuer key, organization, source kind and source ID.');process.exitCode=1;}
}
module.exports={verifyNativeReceipt};
