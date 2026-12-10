# M34 isolated Linux diagnostic approval

The fenced rollout stopped at `REHEARSAL_LINUX_COMMAND_HELD` before maintenance. The staging change was never started. A local WSL rehearsal verified the private namespace topology, synthetic routes and cleanup. The local Ubuntu instance lacks the `nft` executable, so the exact firewall rehearsal still requires Hostinger. [Fenced rollout result](WALLET-M34-STAGING-ROLLOUT-RESULT.md)

| Reviewed input | SHA-256 |
| --- | --- |
| Closed rollout packet | `d89a8778ea1d1aa61ce0b4e69806222ac20a4e71da0b29c54f062675880b2441` |
| Closed rollout result | `edf190ebfab624c6769233b1dba10bb6dcc48be92a1de5cdaadec85b0882391e` |
| Exact original fence helper | `17d9215b512962b579e09da94e9143efddb0a76ff6c16ca21d87a78f1a8cb4f3` |
| Isolated diagnostic rehearsal | `cb10dea6d02e076722fb49ca24b27739579864f37ebbb6ebff40ab572e825735` |
| Host diagnostic control | `6263b868dfdbb47d3eb7beb94f613549cc2b95234852884b7ff36ff05182c1f1` |
| Pinned local runner | `86f8c0a84b50c71a4a451209e1fb1989864edce539b997725bf74e0ed691d86d` |

One pinned SSH session is permitted for up to 120 seconds, with a maximum 100-second private rehearsal and no automatic retry. The runner reserves the session once and expires 15 minutes after explicit approval. Expected additional provider cost is US$0. The only remote writes are two reviewed files in a new, private diagnostic directory. The preserved rollout job is read only.

The diagnostic checks the prior job and its control hashes, then runs the existing fence helper against synthetic sockets and interfaces inside separate Linux network and mount namespaces. It returns the failing command category and cleanup result, or a passing isolated rehearsal receipt. The transport excludes raw command output and credentials. The staging and production services, real firewall, databases and provider accounts stay outside the diagnostic. This scope grants no release installation, backup export, wallet creation or funds movement.

Approval response `Approve the isolated M34 fence diagnostic`.
