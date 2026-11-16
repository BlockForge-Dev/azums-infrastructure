# M28 local recovery runbooks

Use **Recovery workspace** to inspect the original source, assigned owner, current observation, opening snapshot and immutable event history. All listed conclusions are scoped to retained local fixtures. Do not convert missing evidence into failure, release a financial hold through case notes, or create a replacement economic instruction to make an incident disappear.

| Script | Fault and expected evidence | Safe next step |
| --- | --- | --- |
| `payout_ack_loss.py` | Modeled network effect committed before HTTP acknowledgement loss; source remains unknown with one dispatch and a held reservation | Look up original signed identity; resolve case only after retained final evidence |
| `payout_absent.py` | Original dispatch committed but no network record observed | Escalate; lookup absence is inconclusive and source stays held |
| `payout_worker_crash.py` | Actual worker exits after durable dispatch and before acknowledgement | Let the lease expire; look up original identity; never submit another attempt |
| `payout_pending.py` | Original submitted instruction remains pending | Preserve source hold, inspect and escalate; pending does not mean failed |
| `payout_failed.py` | Retained modeled evidence explicitly confirms failure for the original signed identity | Existing payout engine controls release; resolve administrative case using that evidence |
| `payout_reorg.py` | Retained finality becomes orphaned/action-required | Hold source and escalate; no new payout or manual release |
| `signer_rejection.py` | Invalid customer protocol signature is rejected before network dispatch | Inspect binding/approval; record rejection and escalate, without declaring a chain failure |
| `sponsor_denial.py` | Sponsor halt/eligibility blocks preparation with no company fee reservation or dispatch | Inspect company fee policy and authorized principal policy; case notes grant neither signature |
| `cctp_delayed_attestation.py` | Source burn finalizes while attestation/destination completion is pending | Retain original burn identity; inspect attestation; a destination signature remains a separate customer action |
| `sweep_unknown.py` | Sweep payout acknowledgement is lost; deposit and cap allocations stay held | Look up the original payout; existing treasury reconciliation controls the original allocations |
| `webhook_ack_loss.py` | Local receiver records one effect but acknowledgement is lost | Existing delivery retry reuses event identity; require one receiver effect and matching payload digest |
| `outbox_replay.py` | Delivery exhausts retry cycle into dead-letter | Restore authorized endpoint, replay original delivery/body and verify one inbox effect |
| `indexer_gap.py` | Solana missing parent/range is rejected without cursor or event advancement; an additional Base stream retains an unadvanced source before backfill | Supply the correct retained backfill through the existing indexer API; preserve rejected-page history |
| `rpc_outage.py` | Modeled RPC error response fails validation with no cursor progress | Record source outage, then replay valid retained input; this is not evidence of a real provider outage |
| `receipt_ack_loss.py` | Issuer persists its signature but acknowledgement is lost | Look up the original receipt; independently verify its as-of package; no signing retry |
| `receipt_absent.py` | Issuer result remains unavailable and no signature is found | Escalate; do not relabel absence as definite issuance failure or automatically sign again |
| `manual_exception.py` | Invoice dispute/customer exception overrides modeled fulfillment | Assign finance ownership and document investigation; do not claim independent ERP settlement |
| `resolved_source_changes.py` | Supporting finality changes after an administrative resolution | Keep old resolution immutable; show changed-source warning and open a new case |

Before recording resolution, compare the source's original signed digest, transaction/mint/event identity and dispatch counts. Review source-specific holds and current authority. For an unknown monetary effect, retain reservations and document escalation with supporting links. A case's state never substitutes for the source transaction, customer ledger or independent chain/ERP evidence.

Live provider escalation, emergency production controls, funded balance operations, independent incident response, restore/rollback drills and customer communications require the separately approved production runbooks and responsible operator. These scripts contain no real provider credentials and send no customer notifications outside the local receiver fixtures.
