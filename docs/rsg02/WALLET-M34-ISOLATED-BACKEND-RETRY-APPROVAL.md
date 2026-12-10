# M34 Wallets corrected isolated backend check

The approved renderer recovery passed on Linux. The earlier backend check stopped during input verification, before starting the database or API. The revised test verifies the cached PostgreSQL 17 image by its exact previously accepted Docker image ID, architecture and major version. It reports source, API image and PostgreSQL verification separately. It verifies the prior terminal receipt before creating a new attempt directory. [Previous check results](WALLET-M34-STAGING-BUILD-RESULT.md)

| Bound input | SHA-256 or Docker image ID |
| --- | --- |
| Frozen source manifest | `7b95d632b10074b05cb23762a5be90b51e3a5af4918c6e88d7fa17790124ccdb` |
| Prior backend hold receipt | `8d825c7973fbff3d742c3a8712a54c3d1694d6e56f8fad2ef7a07afcc795ada7` |
| Cached PostgreSQL image | `sha256:67f41722b7a8cbdb868a44a4995c846eddfdc2973bccb291ce937dce88ad5675` |
| Staging API candidate | `sha256:472fd3aa16586f440afb3367560739c488419b2574341be35ac7e5401e91d843` |
| Closed recovery API | `sha256:2f0555b22583e8f1845f1b69a278d60724f3b2d4dd30594876994a3a8c518067` |
| Corrected runtime plan | `1102bc85f6763a20c6f64c24a8c9feece2b266f3163503e710ef17ffc198e1dd` |
| Corrected runtime program | `ee9e12536bfc16dfbb9383b880ea1df3beee377852ada10086415220f9790466` |

The test starts the same two verified API images in turn against a disposable schema 79 database. It checks readiness, the four required read-only column grants, role substitutions and excess access, the inactive worker gates, preservation of durable fixture state and removal of the isolated resources. Five correction tests and nine original tests passed locally.

The scope allows one pinned SSH connection for up to seven minutes, launched within fifteen minutes of approval. The runtime program has a five-minute fixture cap and fifty-five seconds for cleanup. The isolated containers use at most one CPU and 1,280 MiB memory together, 128 processes per container and up to 1,024 MiB PostgreSQL temporary storage. There are no public ports, host database mounts, live service changes, database exports, image pulls, provider calls, wallet creation or deployments. Expected provider spend is US$0.

The affirmative decision is **Approve the corrected isolated M34 backend check**.
