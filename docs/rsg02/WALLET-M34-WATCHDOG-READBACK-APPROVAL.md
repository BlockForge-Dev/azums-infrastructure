# M34 wallet watchdog readback

The verified rollout reached the post-install database checks, then held on data drift. The first terminal receipt reports the original staging services restored and the temporary traffic gate removed. Both retained backup projections contain identical schema, sequence state and 246 other relation projections. The only difference is the staging wallet expiry heartbeat table. The shipped timer runs independently of HTTP and appends a heartbeat on each successful tick. The latest rollout did not retain the changed relation at failure time. [Rollout evidence](WALLET-M34-STAGING-ROLLOUT-RESULT.md)

| Reviewed input | SHA-256 |
| --- | --- |
| Verified rollout packet | `48bb28d727c9e9bb1063884adfe5a51aab33c64cc04a8959613e84ac8f89863d` |
| On-host terminal receipt | `07d045b647847b7f627110d8e2c54668bad1655b230f70d19bbe4e3fa26f0129` |
| Exact host readback | `330f375503754f396a58afa827e1ccce622ab1ab2c5afe554eff632ba43abae3` |
| Pinned local runner | `1025d08c1bd10de64ca7b999bfebfabb49279d3a1fb27cb884aeb2cd30c39154` |

The Windows runner requires matching first and final terminal receipts before contacting Hostinger. One pinned SSH session may run for up to 90 seconds, with no retry. It reads the exact closed job markers, checks metadata for the staging expiry timer and service, compares their definitions with the reviewed files and makes one bounded read-only PostgreSQL query. The query reports whether a heartbeat timestamp falls strictly between the recorded installation and recovery markers. Expected provider spend is US$0.

The result contains the safe install hold reason and booleans only. It excludes raw SQL output, wallet records, credentials, heartbeat counts and timestamps. This check does not change infrastructure, stop a watchdog, change data, export a backup, run a provider request, create a wallet or deploy anything. A heartbeat in the install window supports the diagnosis. It does not identify all differences at the exact comparison time.

Approval response `Approve the M34 watchdog readback`.
