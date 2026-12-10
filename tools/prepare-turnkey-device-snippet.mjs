// Produces a private, reviewable browser-console expression. It never executes it,
// reads a private credential, sends a request, or grants provider permissions.
import fs from 'node:fs';
import {createHash} from 'node:crypto';
import {approveOneoff} from './turnkey-oneoff-device.mjs';
const [planPath,reservationPath,credentialsPath,outputPath]=process.argv.slice(2);
if (!outputPath || process.argv.length !== 6) throw new Error('Expected frozen plan, reserved status, public root credential IDs and new private output path');
function read(path) {
  const bytes=fs.readFileSync(path);if(bytes.length>65536)throw new Error('Bounded reviewed input required');
  return JSON.parse(bytes.toString('utf8'));
}
const plan=read(planPath), reservation=read(reservationPath), roots=read(credentialsPath);
if(roots.root_user_id!=='97c7d707-69c2-4a17-9bca-0e9b5cf67f2e' || roots.organization_id!=='60d45888-5f74-48f4-bfcf-104c6ff09050' ||
   reservation.id!==plan.id || reservation.state!=='reserved' || reservation.dispatch_attempts!==1 || reservation.closed_at!==null ||
   !Array.isArray(roots.credential_ids) || !roots.credential_ids.length)throw new Error('Original consumed reservation and reviewed public device identities required');
const canonical=v=>JSON.stringify(v,(_,x)=>x&&typeof x==='object'&&!Array.isArray(x)?Object.fromEntries(Object.keys(x).sort().map(k=>[k,x[k]])):x);
const sha=v=>createHash('sha256').update(v).digest('hex');
if(sha(canonical(plan.parameters))!==reservation.intent_sha256)throw new Error('Original intent digest differs');
const review={plan,reservation,rootCredentials:roots.credential_ids};
const source=`(${approveOneoff.toString()})(${JSON.stringify(review)})`;
fs.writeFileSync(outputPath,source,{flag:'wx',mode:0o600});
console.log(JSON.stringify({attempt_id:plan.id,intent_sha256:reservation.intent_sha256,snippet_sha256:sha(source),expires_at_utc:reservation.expires_at_utc+'Z',executed:false,provider_permission_granted:false}));
