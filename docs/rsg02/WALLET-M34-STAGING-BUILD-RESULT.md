# M34 Wallets candidate build result

The authorized packet `bf70daa6abc6ecf059ee12ef67564510ffc583e0bf8cc24172dfbb5dcf029ea8` used its two pinned Hostinger connections. The backend passed. The renderer held at the cached Linux Node base check. Both receipts report zero provider requests and zero service changes. [Approved scope](WALLET-M34-STAGING-BUILD-APPROVAL.md)

## Linux Rust backend

The isolated build and loaded-image verification completed in 1,176.53 seconds. The candidate and closed recovery images contain the same Linux API binary, SHA-256 `fb1e73ac0780e0bb6b552f3f9894a18623736f716f9da5ea7a4f9516ecdec922`. The compile container was removed. The built image IDs are bound to the next disposable database runtime test. [Backend build receipt](../../.local/wallet-launch-candidate/build-runs/bf70daa6abc6ecf059ee12ef67564510ffc583e0bf8cc24172dfbb5dcf029ea8-backend/result.json) · [Local runtime controls](../../.local/wallet-launch-candidate/runtime/README.md)

## Lovable renderer

The Hostinger program accepted the exact compiled context, then Docker returned an error at the reviewed cached-base lookup. The result confirms the smoke container is absent. It did not record the cause of Docker's lookup error. The source manifest and uploaded renderer context remain the evidence for recovery. The authorized renderer phase is closed. [Renderer result](../../.local/wallet-launch-candidate/build-runs/bf70daa6abc6ecf059ee12ef67564510ffc583e0bf8cc24172dfbb5dcf029ea8-renderer/stdout.private) · [Local renderer receipt](../../.local/wallet-launch-candidate/renderer/prepared/02cca45b4635/receipt.json)

## Approved isolated follow-up

The next two approved pinned connections finished. Neither check called a provider or changed a running service. [Isolated runtime and renderer recovery review](WALLET-M34-ISOLATED-RUNTIME-APPROVAL.md)

The renderer recovered from the retained archive, verified the new Linux image and passed the isolated presentation smoke test. Docker reported its test container absent afterward. The candidate image ID is `sha256:1c455498ef09600329e258a6c7772c5488e43aa2b746387781afe88cefb45ea0`. [Recovery receipt](../../.local/wallet-launch-candidate/renderer/renderer-recovery-run-57b1702760a535107ac273b423f9431f378af25bc66a10311f45292ce836bb9c/result.json)

The first backend runtime check stopped during input verification before starting a database or API container. The receipt reported `fixture_assertion_failed` without identifying the input. Code review found a mismatch between the tagged PostgreSQL reference and Docker's tagless `RepoDigests` format. The corrected test verifies the previously accepted image ID and passed five local guard tests. [Original backend hold receipt](../../.local/wallet-launch-candidate/runtime/runtime-run-afc0e3b96efa32106e19fe55744c495d20c90df9a34a0b6c80b2552842dbe52a/stdout.private) · [Corrected backend check](WALLET-M34-ISOLATED-BACKEND-RETRY-APPROVAL.md)

A fresh local PostgreSQL 17.9 cluster passed 13 checks using the corrected program and frozen schema 79. The exact four column reads worked, private checkout email and writes stayed denied, excess access was detected, and durable tables and sequences were unchanged. The local cluster and its disposable data were removed. [Native SQL witness](../../.local/wallet-launch-candidate/runtime-retry/native-acl-c6cf518a0b044032880809f3ad39d921/result.json)

## Corrected Hostinger backend runtime result

The approved retry passed all 15 checks on the disposable schema 79 database. Both verified Linux API images returned HTTP readiness. The runtime denied substituted database roles, rejected old and excessive provisioner access, and reached the expected closed activation and approval gates with exactly the four new column reads. Durable fixture tables and sequences, the frozen source and the original receipts were unchanged. Cleanup verified removal of the remaining fixture container, network and temporary credentials. The host fixture took 34.847 seconds and recorded zero provider requests, live database writes and running service changes. [Corrected runtime receipt](../../.local/wallet-launch-candidate/runtime-retry/runtime-run-1102bc85f6763a20c6f64c24a8c9feece2b266f3163503e710ef17ffc198e1dd/result.json)

Staging rollout and the genuine ordinary-dashboard two-wallet pilot remain open. [Wallet acceptance](../launch/SERVICE-BY-SERVICE-ACCEPTANCE.md#first-staging-acceptance)
