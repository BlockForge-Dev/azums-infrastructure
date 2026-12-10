# Wallet observation reliability

The native observer previously stopped the entire poll when its first provider
read failed. Because failed accounts had no newer observation, the same account
could remain first on the next poll and starve other customer accounts. Multiple
observer processes could also read and append the same due account concurrently.

Migration 0041 adds scheduling metadata separate from immutable wallet identity
and balance evidence. Existing accounts are backfilled; each new account receives
one schedule row in the same database transaction as its creation. An atomic
`FOR UPDATE SKIP LOCKED` claim leases one account for 90 seconds. Each poll claims
at most two accounts, separately, with a 25-second budget for each provider read.
Completion schedules the next attempt one minute later, including failures, so
other due accounts can proceed. A crashed worker's expired lease is reclaimable.
The original lease token and its expiry fence balance insertion; replayed or
replaced workers cannot append another observation. These are read retries, never
wallet creation, signing, broadcasting or financial execution retries.

Before reading balances, the observer verifies current customer control and
compares the returned root, provider account, network and address with the original
binding. Concrete control changes quarantine the enrollment. A transport failure
defers that account and leaves its previous balance evidence intact. Neither case
produces a zero balance or ledger credit. The existing restricted admin wallet table exposes the actual account status,
balance-check result and last-attempt time, including scheduled retries. The worker records a failed poll when
any attempted account was deferred, and reports `no_wallets_due` when nothing is
eligible; this no longer implies that the customer has no wallets.

The existing Lovable wallet layout displays each record's observation status.
Observations older than three minutes, missing/invalid timestamps, and timestamps
over 30 seconds ahead are historical. Quarantined accounts require review. Only
recent observations from connected accounts contribute to the overview amount;
its account-coverage label makes partial coverage explicit. Rows and exports keep
historical evidence. Display amounts are calculated from exact raw units and six
USDC decimals rather than trusting an independently supplied display string.
"Recently observed" does not certify spendability or independent chain finality.

## Validation and scope

The disposable PostgreSQL regression exercises concurrent claims, failure
isolation, active leases, expiry/reclaim, stale-worker fencing, completion replay,
quarantine and tenant boundaries without provider requests. Frontend regressions
cover historical/quarantined amounts, list/grid consistency, raw-unit precision,
missing timestamps and future timestamps. Existing commercial and staff database suites, all three contract checks, 133
Rust workspace tests, 82 frontend tests, TypeScript, the production frontend build,
Clippy, formatting and the credential-pattern gate passed separately. The three
ignored PostgreSQL suites were each executed explicitly. The staff suite was
repeated after adding the admin observation columns.

Evidence is retained in [the observation test directory](../evidence/wallet-observer/2026-11-20/).
An early local compilation caught an old test's call to the replaced observer;
the call was updated. The initial database run preceded migration registration
and failed; the final fresh-database run includes registered migration 0041. An
initial concurrent frontend run passed 80 of 82 tests but hit existing test timing
limits during Rust compilation; its assertions and timeouts were preserved for
the sequential rerun. These initial failures are not reported as passes.

This change does not establish the first customer-owned wallet. The exact
[unfunded one-off](staging-wallet-activation.md) remains unarmed and still requires
review of its operator method and genuine device approval. No reusable provider
permission, new custody authority or production payment setting is added.

## Hosted checkpoint

Application commit `021a7f5a289a52390fbd4f4bdf48c6910148de8d` is deployed on
staging as `real_20261120T022330Z_021a7f5a`. Migration 0041 applied; the previous
40 migration checksums and recorded financial fingerprints were preserved. The
private pre-migration backup archive was checked; this release did not repeat a
full restore drill. Production containers and the production contract were
unchanged. The old optional compiler-cache image was missing, so the release was
built successfully from the pinned Dockerfile with two Cargo jobs instead.

The independently authenticated QA browser confirmed the deployed coverage label,
empty genuine account records, original setup dialog, MFA, tenant isolation and
staff rejection, with no API interception or uncaught browser errors. Its first
probe had a PowerShell encoding error in the expected separator; the corrected
test used a Unicode escape and passed against the same deployed application.
All 30 referenced asset files matched their release bytes. Genuine Alchemy,
Turnkey and Paystack TEST read checks passed, the three worker heartbeats were
fresh, and the independent approval watchdog was fresh. AnChain was not queried
for a new paid score. No wallet creation, enrollment window, signing, funding,
payment or subscription operation was attempted by these checks.

GitHub's nine check jobs did not execute because of the existing account
billing/spending-limit restriction. Their failure annotations and zero executed
steps are recorded in [hosted CI evidence](../evidence/wallet-observer/2026-11-20/hosted-ci.json);
this is not a hosted CI pass. Native financial workflows and the first genuine
customer/device wallet proof remain open.
