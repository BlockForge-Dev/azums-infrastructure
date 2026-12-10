# M34 Wallets isolated runtime and renderer recovery review

## Backend runtime

The verified Linux images are ready for one runtime test against a disposable schema 79 PostgreSQL database on the existing Hostinger VPS. This test covers the exact candidate and closed recovery images from the completed build. [Build result](WALLET-M34-STAGING-BUILD-RESULT.md)

| Bound input | SHA-256 or Docker image ID |
| --- | --- |
| Frozen source manifest | `7b95d632b10074b05cb23762a5be90b51e3a5af4918c6e88d7fa17790124ccdb` |
| Backend build result | `2831e581334776bdb89c03a783f03a57f0c6053e960fd1593d3da77514e13062` |
| Staging API candidate | `sha256:472fd3aa16586f440afb3367560739c488419b2574341be35ac7e5401e91d843` |
| Closed recovery API | `sha256:2f0555b22583e8f1845f1b69a278d60724f3b2d4dd30594876994a3a8c518067` |
| Runtime plan | `afc0e3b96efa32106e19fe55744c495d20c90df9a34a0b6c80b2552842dbe52a` |
| Reviewed program | `58d99bbd30461d54a8ab6d99088410bbcc6bd53ada89d26403ac07288d36b977` |

The program checks both images' readiness on an internal Docker network. It verifies that the existing grants reject the candidate worker, then applies the exact four additional column reads to the disposable database. It checks that the worker reaches its activation gates, substitutions and wider grants are rejected, and the fixture's durable data remains unchanged. Nine local tests verified the runtime controls. [Runtime controls](../../.local/wallet-launch-candidate/runtime/README.md)

The scope permits one pinned SSH connection for up to seven minutes, starting inside a fifteen-minute approval window. The fixture uses cached PostgreSQL and has a combined cap of one CPU and 1,280 MiB memory, with 128 process slots per container and up to 1,024 MiB PostgreSQL temporary storage. It uses synthetic data, no host database mounts and no public ports. Cleanup targets only the disposable containers and private network created by the fixture. Expected additional provider spend is US$0. No deployment, live database access, service changes, image pulls, provider calls, wallet creation, signing, funds movement or push is authorized.

The renderer recovery below is independent of the database fixture. The tests run sequentially to preserve host resources.

## Lovable renderer recovery

The renderer recovery verifies the closed earlier attempt and the retained Linux image archive from the prior wallet rollout. It verifies the archive digest, Linux configuration and all eleven base layer digests. It uses the archive directly to assemble one candidate, with the frozen renderer replacing the older application files. It then loads only the new candidate image, verifies a re-export and smoke-tests the pages without access to a backend or provider. [Prior build result](WALLET-M34-STAGING-BUILD-RESULT.md)

| Bound input | SHA-256 |
| --- | --- |
| Prior closed build packet | `bf70daa6abc6ecf059ee12ef67564510ffc583e0bf8cc24172dfbb5dcf029ea8` |
| Retained Linux renderer archive | `3ded170e2e3cdf88280e1799049818a78de52ef76bf0b47926d6531f3db0ca57` |
| Retained Linux config | `d3db38669c4f857bfd0f5da9418acfd62009f2aa8d7cac71d36950556732debe` |
| New compiled renderer context | `7fab9ab8a1b8ca02a24b0ce25a4aed7d3b43ca168a6746f995a97369d7e85407` |
| Renderer recovery program | `57b1702760a535107ac273b423f9431f378af25bc66a10311f45292ce836bb9c` |

The second pinned SSH connection has a twelve-minute cap. The smoke container uses 0.5 CPU, 512 MiB memory and 128 process slots with Docker networking disabled. The candidate has its own private working directory and image tag, `azums-wallet79-ui-recovered:d7757d75863e4c53`. The program stops if the archive or earlier outcome cannot be verified. Cleanup removes only its own smoke container.

The complete scope is at most two pinned SSH connections in twenty-two minutes from approval. Both tests use only artifacts on the VPS or the exact supplied context. Expected additional provider spend is US$0. No image pulls, use of the live database, service replacements, changes to running staging or production, provider requests, wallet creation or push are authorized.

The exact affirmative decision is **Approve both isolated M34 wallet checks**.
