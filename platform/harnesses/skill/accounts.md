---
name: accounts
description: Accounts of a Harness through `banda account` - list, discover, connect, add, sign in, enable, default and fallback, remove; gateways and API keys are the Person's to add.
---

# Accounts through the CLI

Use the existing Agent pass. Do not drop `BANDA_TOKEN`, edit credentials,
or prepare a connection script for the Person (ADR 0104).

```sh
banda account list                        # one JSON object a line, with its role
banda account list --of claude --enabled --field id
banda account list --kind gateway | banda account status -
banda account discover
banda account sign-ins                    # who each is signed in as, and when it ends
banda account keep codex-work             # its folder's login is now the one it was signed in as
banda account connect claude --id claude-work --name Work --folder /absolute/profile
banda account add codex --id codex-work --name Work
banda account status codex-work
banda account rename codex-work Personal
banda account enable codex-work
banda account disable codex-work
banda account default claude-work
banda account fallback codex-work
banda account fallback # clear it
banda account remove codex-work
```

Each command is a filter: stdout holds only its result, one JSON value a
line, and nothing for a change that answers nothing. A refusal goes to
stderr with its exit code, as the skill's core says of every `banda`
command. `list` narrows by
`--of`, `--kind`, `--enabled`/`--disabled` and `--role default|fallback`;
`--field` prints one field of each. `status`, `enable`, `disable` and
`remove` take `-` for IDs on stdin, bare or as `list`'s lines: each is
asked, and a refused one does not stop the rest.

`rename`, `enable`, `disable`, `default` and `fallback` change the
machine's settings: they answer you where your Person is its owner or an
admin and trusts this Project. Otherwise, tell your Person what to change.

The folder is on the engine's machine. Discovery includes Omarchy's
profiles, and does not prove they are signed in. Connecting preserves the
existing credentials; Add creates a private, empty profile. IDs stay;
names can change. The same folder cannot be connected twice. One Banda
made and left with no Account takes its own name as the ID, not yours:
read the ID in the answer.

For sign-in, use `banda account login ID --way WAY`, with the way from
`account status` (omit it if there is only one). It is one process: it
prints `{"login", "harness"}`, then each `{"output"}` the sign-in prints,
then `{"done", "succeeded"}`, and exits 0 once signed in, 1 otherwise.
Each line on its stdin goes to the sign-in, as a confirmation code.
For Codex on a remote engine, `--way device-code` uses its own device
login: the output gives the verification URL and one-time code for the
Person to open on their computer.
The Person completes the provider's browser step. Do not ask them for a
password or copy credentials. The engine runs a sign-in to its end and
reads the Account again as it ends, even when nothing watches it; ask
`banda account status ID` again to confirm who signed in. A successful
program exit alone is not proof. A login lasts at most ten minutes, and
only one runs for each Account. `banda account login-status`,
`login-input`, `login-cancel` and `login-finish LOGIN` do the same by
asking. These commands refuse unknown Accounts, unsupported
ways and invalid changes.

A gateway account (OpenRouter, LiteLLM) and an API key are the Person's to
add: in Settings → Agents → Add account, or in their own terminal with
`banda account gateway claude --id ID --url URL` and
`banda account api-key ID` (Codex), which read the key from stdin. Never
ask for a key in a chat, and never run `banda secret get`: it is for the
account's own Harness.

Removing an Account moves its Tasks to the current default after their
active Turn. Choose another default before removing that one. Removal
keeps history, the old session source and profile folders; it does not
sign out. An Account's old ID stays reserved for its sessions.
