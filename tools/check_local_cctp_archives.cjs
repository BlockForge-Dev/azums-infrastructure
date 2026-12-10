// Independent decryption of disposable-QA recovery records, never live records.
// The fixed key below is ONLY the existing Rust isolated-test Config key.
const { readFileSync } = require('node:fs');
const { createDecipheriv, createHash } = require('node:crypto');
const assert = require('node:assert/strict');
const digest = value => createHash('sha256').update(value).digest('hex');
const cases = JSON.parse(readFileSync(process.argv[2], 'utf8'));
assert(cases.length > 0, 'populated isolated source archives required');
const key = Buffer.alloc(32, 7);
function open(row, expected = row.context, secret = key, archive = JSON.parse(row.archive_document)) {
  assert.deepEqual(Object.keys(archive).sort(), ['encrypted_hex', 'version']);
  assert.equal(archive.version, 1);
  assert.match(archive.encrypted_hex, /^[a-f0-9]+$/);
  assert(archive.encrypted_hex.length >= 56 && archive.encrypted_hex.length <= 16440 && archive.encrypted_hex.length % 2 === 0);
  const bytes = Buffer.from(archive.encrypted_hex, 'hex');
  // Context comes from the expected immutable parent/original joins, not ciphertext.
  const context = { environment: expected.environment, organization_id: expected.organization_id,
    workflow_id: expected.workflow_id, source_transfer_id: expected.source_transfer_id,
    source_network: expected.source_network, source_transaction_id: expected.source_transaction_id };
  assert.equal(context.environment, 'staging');
  const decipher = createDecipheriv('aes-256-gcm', secret, bytes.subarray(0, 12));
  decipher.setAAD(Buffer.from('AZUMS-NATIVE-CCTP-SOURCE-ARCHIVE-V1\n' + JSON.stringify(context)));
  decipher.setAuthTag(bytes.subarray(-16));
  const plain = Buffer.concat([decipher.update(bytes.subarray(12, -16)), decipher.final()]);
  assert(plain.length <= 8192);
  const body = JSON.parse(plain);
  const original = JSON.parse(row.source_document);
  assert.equal(digest(row.source_document), row.source_document_sha256);
  assert.equal(body.source_document_sha256, row.source_document_sha256);
  assert.equal(body.transaction_id, context.source_transaction_id);
  assert.equal(original.source_transaction_id, context.source_transaction_id);
  assert.equal(original.source_network, context.source_network);
  assert.equal(original.source_burn_verified, true);
  assert.equal(original.destination_mint_verified, false);
  assert.equal(original.completed_financial_operation, false);
  assert.equal(original.independent_finality_certified, false);
  assert.equal(original.evidence.genuine_provider_acceptance, false);
  assert.equal(body.message_hex.length, 752);
  assert.equal(digest(Buffer.from(body.message_hex, 'hex')), original.emitted_message_sha256);
  assert.deepEqual(body.evidence, original.evidence);
  return original;
}
for (const row of cases) {
  open(row);
  assert.throws(() => open(row, row.context, Buffer.alloc(32, 8)));
  for (const field of ['organization_id', 'workflow_id', 'source_transfer_id']) {
    assert.throws(() => open(row, { ...row.context, [field]: '11111111-1111-4111-8111-111111111111' }));
  }
  const archive = JSON.parse(row.archive_document);
  const bytes = Buffer.from(archive.encrypted_hex, 'hex'); bytes[12] ^= 1;
  assert.throws(() => open(row, row.context, key, { ...archive, encrypted_hex: bytes.toString('hex') }));
}
console.log(JSON.stringify({ status: 'PASS', authenticated_original_archives: cases.length,
  wrong_key_context_and_tamper_rejected: true, fresh_provider_state_asserted: false,
  provider_requests: 0, production_recovery_certified: false }));
