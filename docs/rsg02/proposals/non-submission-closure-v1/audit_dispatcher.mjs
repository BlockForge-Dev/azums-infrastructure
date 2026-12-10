// Static parsing only. Never evaluate these browser programs or open a passkey.
import fs from 'node:fs';
import crypto from 'node:crypto';
import {createRequire} from 'node:module';
const require=createRequire(import.meta.url);
const ts=require('../../../../apps/web/node_modules/typescript');
const root=new URL('../../../../',import.meta.url);
const privateBase=new URL('.local/launch/provider-acceptance-private/wallet-replacement-20261120/',root);
const hash=b=>crypto.createHash('sha256').update(b).digest('hex');
function source(path,expected){const b=fs.readFileSync(path);if(hash(b)!==expected)throw Error('Pinned dispatcher input changed');return b.toString('utf8');}
function parse(text){const f=ts.createSourceFile('audit.js',text,ts.ScriptTarget.Latest,true,ts.ScriptKind.JS);if(f.parseDiagnostics.length)throw Error('Invalid source; do not execute');return f;}
const unwrap=n=>ts.isParenthesizedExpression(n)?unwrap(n.expression):n;
function normalized(n){n=unwrap(n);const children=[];ts.forEachChild(n,c=>{children.push(normalized(c));});return {kind:ts.SyntaxKind[n.kind],text:!ts.isSourceFile(n)&&typeof n.text==='string'?n.text:undefined,children};}
const norm=n=>JSON.stringify(normalized(n));
function literal(n){n=unwrap(n);if(ts.isStringLiteral(n))return n.text;if(ts.isNumericLiteral(n))return Number(n.text);if(n.kind===ts.SyntaxKind.TrueKeyword)return true;if(n.kind===ts.SyntaxKind.FalseKeyword)return false;if(n.kind===ts.SyntaxKind.NullKeyword)return null;if(ts.isArrayLiteralExpression(n))return n.elements.map(literal);if(ts.isObjectLiteralExpression(n)){const value={};for(const p of n.properties){if(!ts.isPropertyAssignment(p)||(!ts.isIdentifier(p.name)&&!ts.isStringLiteral(p.name)))throw Error('Non-data property');value[p.name.text]=literal(p.initializer);}return value;}throw Error('Only JSON data literals are accepted');}
function invocation(f){if(f.statements.length!==1||!ts.isExpressionStatement(f.statements[0]))throw Error('Unexpected wrapper');const call=unwrap(f.statements[0].expression);if(!ts.isCallExpression(call)||call.arguments.length!==1)throw Error('Unexpected call');const fn=unwrap(call.expression);if(!ts.isFunctionExpression(fn)||!fn.body)throw Error('Expected reviewed function');return {fn,review:literal(call.arguments[0])};}
const historical=source(new URL('historical-dispatcher.mjs',import.meta.url),'bef03b2794d62fde4f30e24a00d2d82f175810bc0752c7289db5f15065685c12');
const prepared=source(new URL('device-source.js',privateBase),'00b43a5261eecdcead771e44c955dc7e6eda483fda6da287729a592885d07202');
const typed=source(new URL('device-source-typed.js',privateBase),'eff5e145b90e7cfa3ce8593bd4d911279e06caa7c3da4dd0d81eefcd414e7f19');
const h=parse(historical).statements.find(n=>ts.isFunctionDeclaration(n)&&n.name?.text==='approveOneoff');
const a=parse(prepared),b=parse(typed),ia=invocation(a),ib=invocation(b);
if(!h||norm(h.body)!==norm(ia.fn.body)||norm(a)!==norm(b))throw Error('Typed dispatcher differs from reviewed code/data');
// Negative controls ensure the visitor reaches the request, URL and later code.
for(const [from,to] of [['timestampMs:String(Date.now())','timestampMs:String(0)'],['https://api.turnkey.com/public/v1/submit/create_sub_organization','https://wrong.invalid/public/v1/submit/create_sub_organization']]){
 const changed=prepared.replace(from,to);if(changed===prepared||norm(parse(changed))===norm(a))throw Error('Incomplete AST comparison');
}
const canonical=v=>JSON.stringify(v,(_,x)=>x&&typeof x==='object'&&!Array.isArray(x)?Object.fromEntries(Object.keys(x).sort().map(k=>[k,x[k]])):x);
const history=JSON.parse(fs.readFileSync(new URL('evidence/wallet-creation/2026-11-20/replacement-attempt.json',root)));
const reserved=history['replacement-reserved-status-20261120.json'],review=ia.review;
for(const key of ['id','organization_id','provider_parent','armed_at_utc','expires_at_utc','intent_sha256','state','dispatch_attempts'])if(review.reservation[key]!==reserved[key])throw Error('Frozen reservation differs');
if(review.plan.id!==reserved.id||review.plan.provider_parent!==reserved.provider_parent||hash(canonical(review.plan.parameters))!==reserved.intent_sha256)throw Error('Frozen creation target differs');
const proof={schema:'AZUMS_ORIGINAL_DISPATCHER_BOUND_V1',attempt_id:reserved.id,organization_id:reserved.organization_id,provider_parent:reserved.provider_parent,intent_sha256:reserved.intent_sha256,historical_helper_sha256:hash(historical),prepared_artifact_sha256:hash(prepared),typed_artifact_sha256:hash(typed),normalized_program_sha256:hash(norm(a)),normalized_helper_body_sha256:hash(norm(h.body)),prepared_and_typed_code_and_inputs_equivalent:true,original_armed_at_utc:reserved.armed_at_utc+'Z',original_expires_at_utc:reserved.expires_at_utc+'Z',request_timestamp_upper_bound_ms:Date.parse(reserved.expires_at_utc+'Z'),bound_basis:'Reviewed helper generates timestamp in the frozen window and checks expiry before requesting a device signature and immediately before submit.',trusted_scope:'Requests produced by the reviewed Azums dispatcher only; no assertion about arbitrary out-of-band root actions.',does_not_assert_prompt_was_never_approved:true,programs_executed:false,provider_requests:0,negative_controls_passed:2};
process.stdout.write(JSON.stringify(proof,null,2)+'\n');
