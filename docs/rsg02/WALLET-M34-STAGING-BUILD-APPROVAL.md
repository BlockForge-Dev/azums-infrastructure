# M34 Wallets isolated Hostinger build

This review covers the frozen Wallets release containing self-service provisioning, subscription limits and tenant-scoped pagination. The locally verified candidate preserves the 79 deployed migrations byte for byte. The production-style renderer rebuilt from its 163 frozen inputs. Windows Docker and Ubuntu WSL probes timed out, so Linux build and runtime acceptance are held. The exact isolated Hostinger build below is pending authorization. [Wallet acceptance](../launch/SERVICE-BY-SERVICE-ACCEPTANCE.md#service-01-azums-wallets) · [Local PostgreSQL verification](../../.local/wallet-launch-postgres/20261127T125021Z-073454079e/result.json)

## Exact inputs

| Input | SHA-256 |
| --- | --- |
| Wallet source manifest | `7b95d632b10074b05cb23762a5be90b51e3a5af4918c6e88d7fa17790124ccdb` |
| Wallet source archive, 2,480,827 bytes | `b7dd7cbce0582f8e78b5834ad5cd08b1b08afdc7627417ebc1b5ef32f5f17b0e` |
| Compiled renderer context, 6,287,360 bytes | `7fab9ab8a1b8ca02a24b0ce25a4aed7d3b43ca168a6746f995a97369d7e85407` |
| Executable build packet | `bf70daa6abc6ecf059ee12ef67564510ffc583e0bf8cc24172dfbb5dcf029ea8` |
| Pinned transport | `e4ec35506243521b5576344eea39cca02cc1d2f7290d3e9bfca8b3ba5e2572bf` |

The [build packet](../../.local/wallet-launch-candidate/build-packet.json) binds the reviewed programs and permitted artifacts. The backend program and renderer program run only through the two exact SSH phases below. [Candidate verification](../../.local/wallet-launch-candidate/releases/7b95d632b10074b05cb23762a5be90b51e3a5af4918c6e88d7fa17790124ccdb/archive-receipt.json) · [Renderer build evidence](../../.local/wallet-launch-candidate/renderer/prepared/02cca45b4635/receipt.json)

## Allowed operation

1. One pinned SSH connection of up to 45 minutes uploads the frozen source to a new private candidate directory on the existing Hostinger server. The build rechecks cached Linux Rust, runtime image, and every file in the pinned Cargo dependency set. It then compiles and tests the Rust candidate offline and verifies the candidate and closed recovery image identities. The compile container uses 1 CPU, 3 GiB RAM, 256 process slots, no network and a 40-minute internal limit. Entry requires 4 GiB available host memory, and the builder requires 8 GiB free disk.
2. One pinned SSH connection of up to 15 minutes uploads the verified renderer context to its own private candidate directory. The operation checks the exact cached Linux Node base, assembles one candidate image and smoke-tests its rendered pages without networking or exposed ports. Its proof container uses 0.5 CPU, 512 MiB RAM and 128 process slots. Entry requires 1.5 GiB available host memory and 5 GiB free disk.

The approval window lasts 63 minutes from the explicit decision and permits at most one attempt per phase. Each phase refuses missing or changed cache inputs and retains its outcome if interrupted. Cleanup targets only the owned build and smoke containers. There are no image pulls, migrations, database reads or writes, service restarts, production changes, provider requests, wallet activity or Git publication in this scope. Expected additional provider spend is US$0.

The exact affirmative decision is **Approve this isolated wallet build**. This authorizes candidate preparation and verification. Staging service replacement, read-grant changes and the ordinary two-wallet provider pilot require their own release-bound reviews. [M34 release gates](../launch/PRIVATE-BETA-RELEASE-GATES.md)
