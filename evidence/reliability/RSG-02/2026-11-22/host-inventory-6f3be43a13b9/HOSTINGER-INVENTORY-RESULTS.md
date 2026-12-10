# Hostinger read-only inventory — 22 November 2026

Status: PASS for the executed inventory. Hosted reliability, provider acceptance and production readiness remain unaccepted. One pinned-host SSH session completed; no deployment, restart, configuration/DNS change, provider API request, signing, purchase or funds movement was performed.

Source: application `56d13ddd2f251780e6374ea4fcada4b8ed8bcdab08aff2f04d57a30ce980faa0`; build checkpoint `40eb75a2baa12bc120183fe64ec5bfcccf0f6a28`; reviewed local handoff `1163f9313894328df361b2cbe8de4fa451e70ec0`. Image archive digests remain in the unchanged [local release manifest](release-manifest.json). This inventory is a later evidence scope, not a rewrite of the sealed local packet.

## Measured host baseline

| Item | Observed result |
| --- | --- |
| OS / architecture | Ubuntu 26.04.1 LTS; Linux 7.0.0-38-generic; x86_64 |
| CPU | 2 logical processors |
| RAM | 7,935 MiB total; 6,503 MiB available at inspection |
| Swap | None configured |
| Root filesystem | 98,148 MiB total; 67,651 MiB available; 32% used |
| Load averages | 0.07 / 0.19 / 0.20 at inspection |
| Workloads | 16 running containers sharing this host: staging, production and website |
| Public listeners observed | TCP 22, 80 and 443; no public PostgreSQL listener observed |
| Host UFW | Inactive; other filtering layers were not inspected, so this does not prove absence of all firewall protection |
| Staging resource limits | All 7 inspected staging containers have no explicit Docker CPU or memory ceiling |

There is useful snapshot headroom for planning within the existing KVM2. This is not a peak-load measurement, capacity certification or permission to buy/upgrade infrastructure. Production co-residency makes host-wide firewall/ingress changes sensitive.

## Actual staging revision and database

Staging backend/worker/observer/mailer reference `azums-real:real_20261120T112123Z_0b3cf3f1`; immutable image ID `sha256:fa9eb5c5cd0fa624b0f33b645fc8318337e0b81f92151fa3d558fdebaa962e8b`. Staging presentation/SSR reference `azums-app:real_20261120T113531Z_09c8897a`; image ID `sha256:dcb9cbd2c6427cd48840670051839d5d1666986a7dd43cdf94f6fd88fb6be1b0`. The new local release is not deployed.

PostgreSQL uses the same pinned PostgreSQL 17 image as local acceptance. Its port has no host publication. The observed staging database has 45 successful migrations, 171 public tables, 20 connections and logical size 19,519,155 bytes. All 45 migration checksums match the candidate SQL bytes exactly. The candidate has 66 migrations; 21 are newer than staging.

A subsequent isolated LOCAL test seeded prefix 45 from those matching source bytes, observed 171 tables, and successfully upgraded to 66 with the verified release image. It also repeated accepted synthetic-data restore/restart preservation and rejection of fixture startup flags. This did not copy, modify or validate actual hosted customer data, decrypt historical hosted records, or prove rollback compatibility of the older hosted binary.

## Provider configuration observed without using it

- Alchemy and Turnkey platform settings are mounted read-only into the staging API and observer.
- AnChain settings are mounted read-only into the staging API. The absence of a local AnChain settings file must not be interpreted as absence on the VPS.
- Paystack settings, a file named `billing_test_key`, and a billing catalog are mounted read-only. API/payment-worker flags show Paystack enabled and test-transport-only false. Filenames and flags do not establish the actual credential mode, authorization, subscription acceptance or eligibility; secret contents were not read.
- No customer-local Turnkey credential mount was observed in these staging containers. This does not establish absence of all Azums-held signing authority in provider organizations.
- Fixture/fault flags collected on the API, payment worker and mailer are false. The observer did not declare those three flags in the inspected whitelist. Up status and provider mounts do not certify genuine workflows.
- The existing one-off watchdog timer is scheduled. No Azums database backup timer was identified in this timer listing; manual or differently scheduled backups may exist. Encryption, offsite copies and restore remain unverified.

Existing provider-consuming services were left unchanged. This run initiated zero provider-account/API calls and grants no additional provider spending authority.

## Evidence, commands and limits

System operation: `RSG02-HOST-INVENTORY-20261122`. Original approved remote script from `tools/rsg02_host_inventory.py` was executed unchanged through `tools/rsg02_host_inventory_native.py`; pinned host-key checking, explicit identity, no agent/forwarding, batch mode, one connection attempt and bounded time/output were used. Paramiko import failed before any connection; the existing native Windows SSH client was then used. Expected incremental infrastructure cost: zero beyond the prepaid VPS. Actual billing balance/quotas were not queried.

Commands: the reviewed OS/resource/container/firewall/timer reads plus one staging database READ ONLY transaction for migration checksums and aggregate metadata. Local follow-up: `python tools/rsg02_runtime.py .local/rsg02/20261121T222247Z-5e023960 --prefix 45`.

Private inventory: `.local/rsg02/20261121T222247Z-5e023960/host-inventory.json`, SHA-256 `6f3be43a13b911d776fb7a249370681661accf3b35c4b799dc47623aabe81bd6`. Checksum comparison: `host-migration-compatibility.json`. Local prefix-45 result: `runtime-7329ee32/validation.json` in the same private folder. No secret values or customer rows were requested or emitted.

Remaining prerequisites: [read-only configuration/security review](PREDEPLOYMENT-READONLY-APPROVAL.md), actual role/ingress/backup assessment, approved provider budgets and ownership proofs, compatibility against hosted data/older image, then a separately reviewed staging-only change/deployment packet. No current finding authorizes fixing the host automatically.
