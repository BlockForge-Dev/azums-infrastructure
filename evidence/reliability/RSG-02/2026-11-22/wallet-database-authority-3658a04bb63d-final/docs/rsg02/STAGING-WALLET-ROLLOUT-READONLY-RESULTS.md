# Staging wallet rollout recheck: executed reads only

Founder approval: `call_07f30439e3764766902a560c688c589e`. One pinned SSH session completed at 12:10:57 Lagos time on 22 November 2026. This allowance is consumed. Remote source SHA-256: `89828c766bf5249ed32d3f067b57cd81d6b6ee7356c5e8336f75fec98ed1813b`. No retry, provider call, credential-file read, customer/passkey data read, mutation, restart, deployment or push occurred.

Private result: `.local/rsg02/20261121T222247Z-5e023960/wallet-rollout-readonly-20261122T111057Z.json`. A local exclusive receipt was consumed before connecting. The exact approved [scope](STAGING-WALLET-ROLLOUT-READONLY-APPROVAL.md), transport and offline target/redaction tests remain retained.

| Observation | Result |
| --- | --- |
| Database environment | `staging` / `azums_staging` |
| Schema | 45 successful migrations; all 45 checksums match current source |
| Current DB principal | `azums_staging`: superuser, role/database creation, replication, bypass-RLS and inheritance enabled |
| Active client backends | 14 connections using that principal at observation time |
| New separated deployment roles | Not observed |
| Original guard | `f1577464-b68b-43c1-abc2-da162d1b7f17`, closed `unknown`, reservation count one |
| Original intent | SHA-256 `72fc761e535710e6f9316a6314679702633328e0f556d708ba5390465ab98ff7` |
| Provider IDs on guard | No activity or child recorded |
| Original expiry | 20 November 2026 07:58:42.213 Lagos time |
| Host resources | Two logical CPUs, 8,321,179,648 bytes RAM, 6,813,790,208 bytes available RAM, 70,927,290,368 bytes free disk at observation |

There are seven running staging services: presentation, web, API, payment worker, native observer, mailer and PostgreSQL. Backend service image identity remains `sha256:fa9eb5c5cd0fa624b0f33b645fc8318337e0b81f92151fa3d558fdebaa962e8b`. Presentation/web use `sha256:dcb9cbd2c6427cd48840670051839d5d1666986a7dd43cdf94f6fd88fb6be1b0`. PostgreSQL uses the retained pinned PostgreSQL 17 identity.

Their compose labels refer to different release directories. A rollout must preserve the actual current presentation image and service-specific bindings; blindly running one old release's full compose project could replace another service with stale configuration. This observation is not authority to do so. Existing background workers were observed running; this read neither started nor stopped them and makes no claim about provider traffic outside this approved invocation.

The newer local schema-68 reconciliation and database-role repair are not deployed. The observed guard still needs fresh authenticated provider evidence under the approved policy; absence of IDs in PostgreSQL does not establish Turnkey non-acceptance or authorize retry. No live disposition, enrollment window or wallet was created.

Next prepare and locally verify an exact compatible staging release and role/credential change, including backup, service maintenance boundaries, provider/background-work isolation, preserved frontend image and forward recovery. Deployment/live database edits require their own reviewed approval. A later fresh provider observation also requires a separate bounded budget. The policy-only decision and this read approve neither.
