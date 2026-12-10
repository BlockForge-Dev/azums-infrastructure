// Independent verification of restored disposable-QA CCTP signing records.
// This fixed key belongs only to the Rust isolated-test Config. No live input,
// provider request, signing operation or private material is printed.
const { readFileSync } = require('node:fs');
const { createDecipheriv, createHash, createPrivateKey, createPublicKey, verify } = require('node:crypto');
const assert = require('node:assert/strict');
const rows = JSON.parse(readFileSync(process.argv[2], 'utf8'));
assert(rows.length > 0, 'populated disposable event archives required');
const key = Buffer.alloc(32, 7);
const digest = value => createHash('sha256').update(value).digest('hex');
function decode58(text, size) {
  const alphabet = '123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz';
  let value = 0n;
  for (const char of text) { const index = alphabet.indexOf(char); assert(index >= 0); value = value * 58n + BigInt(index); }
  let raw = value === 0n ? Buffer.alloc(0) : Buffer.from(value.toString(16).padStart(Math.ceil(value.toString(16).length / 2) * 2, '0'), 'hex');
  raw = Buffer.concat([Buffer.alloc(text.length - text.replace(/^1+/, '').length), raw]);
  assert.equal(raw.length, size); return raw;
}
function open(hex, aad, secret = key) {
  assert.match(hex, /^[a-f0-9]+$/); assert.equal(hex.length % 2, 0);
  const raw = Buffer.from(hex, 'hex'); assert(raw.length >= 28 && raw.length <= 8192);
  const decipher = createDecipheriv('aes-256-gcm', secret, raw.subarray(0, 12));
  decipher.setAAD(Buffer.from(aad)); decipher.setAuthTag(raw.subarray(-16));
  return Buffer.concat([decipher.update(raw.subarray(12, -16)), decipher.final()]);
}
function publicKey(raw) { return createPublicKey({ key: Buffer.concat([Buffer.from('302a300506032b6570032100', 'hex'), raw]), format: 'der', type: 'spki' }); }
let customerProofs = 0; let completed = 0;
for (const row of rows) {
  const c = row.context;
  assert.equal(c.environment, 'staging');
  const context = { environment: c.environment, organization_id: c.organization_id,
    workflow_id: c.workflow_id, source_transfer_id: c.source_transfer_id, unsigned_sha256: c.unsigned_sha256 };
  assert.equal(context.unsigned_sha256, digest(Buffer.from(row.unsigned_hex, 'hex')));
  const aad = 'AZUMS-CCTP-SOLANA-BURN-EVENT-V1\n' + JSON.stringify(context);
  const archive = JSON.parse(row.archive_document);
  assert.deepEqual(Object.keys(archive).sort(), ['encrypted_hex', 'version']); assert.equal(archive.version, 1);
  const body = open(archive.encrypted_hex, aad); assert(body.length > 32 && body.length <= 4096);
  const original = JSON.parse(row.plan_document);
  assert.equal(original.network, 'cctp_solana_burn');
  assert.deepEqual(JSON.parse(body.subarray(32)), original.transfer);
  const eventPrivate = createPrivateKey({ key: Buffer.concat([Buffer.from('302e020100300506032b657004220420', 'hex'), body.subarray(0, 32)]), format: 'der', type: 'pkcs8' });
  const eventPublic = createPublicKey(eventPrivate).export({ format: 'der', type: 'spki' }).subarray(-32);
  assert.deepEqual(eventPublic, decode58(original.transfer.message_event_account, 32));
  body.fill(0);
  assert.throws(() => open(archive.encrypted_hex, aad, Buffer.alloc(32, 8)));
  for (const field of ['organization_id', 'workflow_id', 'source_transfer_id']) {
    assert.throws(() => open(archive.encrypted_hex, 'AZUMS-CCTP-SOLANA-BURN-EVENT-V1\n' + JSON.stringify({ ...context, [field]: '11111111-1111-4111-8111-111111111111' })));
  }
  if (row.customer_cipher_hex) {
    const proof = JSON.parse(open(row.customer_cipher_hex, `native-cctp-customer:${c.organization_id}:${c.source_transfer_id}`));
    assert.equal(proof.event_account_signature, undefined); assert.equal(proof.fee_payer_signature, undefined);
    const signature = Buffer.from(proof.r + proof.s, 'hex'); assert.equal(signature.length, 64);
    assert.equal(digest(signature), row.customer_signature_sha256);
    const message = Buffer.from(row.unsigned_hex, 'hex');
    assert.equal(verify(null, message, publicKey(decode58(original.transfer.owner, 32)), signature), true);
    customerProofs++;
    if (row.signature_cipher_hex) {
      const complete = JSON.parse(open(row.signature_cipher_hex, `native-signature:${c.organization_id}:${c.source_transfer_id}`));
      assert.equal(complete.fee_payer_signature, undefined);
      assert.deepEqual(Buffer.from(complete.r + complete.s, 'hex'), signature);
      const eventSignature = Buffer.from(complete.event_account_signature, 'hex'); assert.equal(eventSignature.length, 64);
      assert.equal(verify(null, message, publicKey(eventPublic), eventSignature), true);
      assert.deepEqual(decode58(row.transaction_id, 64), signature);
      completed++;
    }
  }
}
assert(customerProofs >= 2 && completed >= 2);
console.log(JSON.stringify({ status: 'PASS', recovered_original_event_archives: rows.length,
  recovered_customer_proofs_verified: customerProofs, recovered_complete_burn_signatures_verified: completed,
  wrong_key_and_tenant_parent_leg_rejected: true, authorization_renewed: false,
  provider_requests: 0, signing_requests: 0, production_recovery_certified: false }));
