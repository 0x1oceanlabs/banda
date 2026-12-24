# The system layer

`banda-system`: the machine's ways where the engine needs them alike on
every system, under the kernel. It knows no Project and no module, and
takes no crate of Banda's; the kernel depends on it, never the other way
(#3391). [The kernel's page](../README.md) is the part it serves.

It came out of the kernel whole. A crate that uses it takes it from
`banda-system` itself (`banda_system::host`, `banda_system::Started`, …),
and the kernel shows none of its names again (#3553). Which crates take
it is a list that only falls, and `kernel` below is named nowhere outside
`kernel/` (`kernel/tests/architecture.rs`).

## Its files

`lib.rs` names the crate's parts, `BANDA_BIN`'s variable and Banda's
version as the engine tells it, and `kernel`: what the kernel alone
takes, which it shows no module again.

| File | What it holds |
|---|---|
| `gh.rs` | gh's sign-in as gh keeps it: the account and token a trusted Project's Harnesses get |
| `host.rs` | The host system's ways, alike on each (ADR 0090): PATH, starts, paths, whole writes; `host/starts.rs` is the one door each program of the engine starts through, one at a time on macOS (#5351), `host/pieces.rs` keeps and reads a file that comes or goes in pieces, for the Project's move, a Task's carry and a file's copy (#3597), `host/beneath.rs` copies beneath Banda's folders through no link and says where beneath the folder it copies from it could not read, `host/windows.rs` holds Windows' ways |
| `https.rs` | The one HTTPS client for the requests the engine makes itself: TLS, proxies |
| `processes.rs` | This user's processes, each known by number and start, so none another took is signalled (Unix) |
| `started.rs` | What an environment hands back for each program it starts, and the handle that stops it; `started/` per system |
| `watching.rs` | One watcher of folders for the whole engine (ADR 0073). A new subscription renews the shared watch when the directory at that path has been replaced. |

## Checks

`kernel/tests/architecture.rs` holds it:

- **What it builds with.** The crates it builds with are a list that only
  falls (`system-dependencies`), none of them Banda's, and only the
  kernel takes it (`the_system_layer_is_under_the_kernel_alone`).
- **What its modules show.** Each module's `pub` names are a list that
  only falls (`system-pub-items`), as the kernel's are.
- **Its files.** Each has its line here
  (`each_file_of_the_kernel_has_its_line`).
- **The kernel's lists.** It is counted in them as the kernel is: its
  lines (`kernel-lines`), the product's words, and the repository's lists
  of what writes files, connects out, reads the home or makes an
  unbounded channel.
