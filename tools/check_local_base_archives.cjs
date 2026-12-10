// Authenticate only the restored disposable-QA archives. The fixed key is the
// isolated Rust test key. No provider request, signing or submission occurs.
const { readFileSync } = require('node:fs');
const { createDecipheriv, createHash } = require('node:crypto');
const assert = require('node:assert/strict');
const rows = JSON.parse(readFileSync(process.argv[2], 'utf8'));
const key = Buffer.alloc(32, 7);
const sha = bytes => createHash('sha256').update(bytes).digest('hex');
function open(hex, aad, secret = key) {
  assert.match(hex, /^[a-f0-9]+$/); assert.equal(hex.length % 2, 0);
  const raw = Buffer.from(hex, 'hex'); assert(raw.length >= 28 && raw.length <= 16384);
  const cipher = createDecipheriv('aes-256-gcm', secret, raw.subarray(0, 12));
  cipher.setAAD(Buffer.from(aad)); cipher.setAuthTag(raw.subarray(-16));
  return JSON.parse(Buffer.concat([cipher.update(raw.subarray(12, -16)), cipher.final()]));
}
assert(rows.length >= 2, 'success and failed original archives required');
for (const row of rows) {
  const c = row.context;
  const context = { environment: c.environment, organization_id: c.organization_id, transfer_id: c.transfer_id, user_operation_hash: c.user_operation_hash };
  assert.equal(context.environment, 'staging');
  const aad = 'AZUMS-BASE-USEROP-ORIGINAL-V1\n' + JSON.stringify(context);
  const archive = JSON.parse(row.archive_document), admission = JSON.parse(row.admission_archive);
  assert.equal(archive.version, 1); assert.equal(admission.version, 1);
  const retained = open(archive.encrypted_hex, aad);
  const prepared = open(admission.encrypted_hex, 'AZUMS-BASE-USEROP-ADMISSION-V1\n' + aad);
  const plan = JSON.parse(row.plan_document);
  assert.equal(plan.network, 'base_sponsored');
  assert.deepEqual(retained.operation, plan.transfer);
  assert.deepEqual(prepared.operation, plan.transfer);
  assert.equal(prepared.owner_observation_sha256, sha(row.owner_document));
  assert.equal(retained.owner_observation_sha256, prepared.owner_observation_sha256);
  assert.equal(sha(retained.original_code_review), retained.original_code_review_sha256);
  assert.equal(retained.original_code_review, prepared.original_code_review);
  assert.equal(retained.original_code_review_sha256, prepared.original_code_review_sha256);
  const proof = open(row.customer_cipher_hex, `native-signature:${c.organization_id}:${c.transfer_id}`);
  assert.equal(proof.fee_payer_signature, undefined); assert.equal(proof.event_account_signature, undefined);
  const raw = Buffer.from(retained.signature_hex, 'hex');
  assert.equal(raw.length, 66); assert.equal(raw[0], 0); assert([27, 28].includes(raw[65]));
  assert.equal(raw.subarray(1,33).toString('hex'), proof.r);
  assert.equal(raw.subarray(33,65).toString('hex'), proof.s);
  assert.equal(row.user_operation_hash, context.user_operation_hash);
  assert.throws(() => open(archive.encrypted_hex, aad, Buffer.alloc(32, 8)));
  assert.throws(() => open(admission.encrypted_hex, aad));
  for (const field of ['organization_id', 'transfer_id', 'user_operation_hash']) {
    const changed = { ...context, [field]: 'changed' };
    assert.throws(() => open(archive.encrypted_hex, 'AZUMS-BASE-USEROP-ORIGINAL-V1\n' + JSON.stringify(changed)));
    assert.throws(() => open(admission.encrypted_hex, 'AZUMS-BASE-USEROP-ADMISSION-V1\nAZUMS-BASE-USEROP-ORIGINAL-V1\n' + JSON.stringify(changed)));
  }
}
console.log(JSON.stringify({ status: 'PASS', authenticated_original_archives: rows.length, preserved_customer_proofs: rows.length,
  independent_ecdsa_verification: false, financial_provider_requests: 0, genuine_provider_acceptance: false }));
