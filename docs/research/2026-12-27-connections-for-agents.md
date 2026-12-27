# Connections for Agents, and workflows

**Research · 2026-12-27.** Two drafts for after 1.0, kept so that work can
start from them. Nothing here is decided but what is marked as Roma's word,
and an ADR comes before any code. The plan stays in the issues:
[#2963](https://github.com/0x1oceanlabs/banda/issues/2963) (connections),
[#5629](https://github.com/0x1oceanlabs/banda/issues/5629) (the store of
keys) and [#5639](https://github.com/0x1oceanlabs/banda/issues/5639) (workflows).

Roma wants one part of Banda that keeps a Person's accesses, to mail, to
MCP servers, to services with a key, and gives their use to any Agent. It is
open source and useful with no cloud; Banda Cloud may later carry it between
machines. Asked how to build it, Roma answered: **«Своё, после 1.0»** (our
own, after 1.0), and not to take Executor whole.

## Connections: `ssh-agent`, for services

`ssh-agent` holds keys, signs when asked and never hands a key out. A
**connection** does so for a service: Banda holds the sign-in, makes the
request and gives back the answer.

One part of the platform, `platform/connections`, with five verbs: `add`,
`list`, `use`, `log`, `remove`. How a service signs in, refreshes and is
tried again stays behind them. No method answers a secret, and a check holds
that.

| | |
|---|---|
| A connection | A text file, `connections/<name>.toml`: its address, how it signs in, its `about` |
| Its secret | In the system's keyring, by the code Accounts have (`platform/harnesses/engine/src/accounts/secrets.rs`), taken out into a part both use |
| Who adds one | The Person, by a gesture. An Agent asks for one |
| Who uses one | Agents and Apps of a Project its Person trusts, as with the GitHub token. The Person can turn one off |
| What was done | A fact for each use: who, which, what, when. Never the content |

It is used through three doors, built in this order:

1. **An MCP server at an address.** Its tools reach every Harness by
   `banda mcp`, the one gateway
   ([ADR 0062](../adr/0062-banda-is-a-kernel-a-platform-and-apps-built-on-one-sdk.md),
   decisions 10 and 16). It is `[mcp] url` of
   [ADR 0148](../adr/0148-an-app-comes-from-a-git-repository-and-a-site-or-an-mcp-server-is-a-part-of-it.md),
   decision 5, which an install refuses today.
2. **A request.** `banda fetch <connection> <address>` for an Agent or a
   script, with a pipe after it, and the same for an App's code. The secret
   goes only to the hosts the connection names.
3. **A program that wants the key itself,** as `aws`: a local proxy adds the
   key on the way out.

Between machines the text file goes as a setting does. A key would go sealed
to the Person's devices. A browser's sign-in does not travel: each machine
signs in anew, as
[ADR 0167](../adr/0167-a-login-is-the-person-s-on-every-machine-and-one-module-answers-for-accounts.md)
has it for Accounts. Later one machine may ask another to make the request,
as `ssh -A` does, with no copy of a secret.

### The slices

1. An MCP server at an address with a browser's sign-in, on one machine, for
   every Harness, with a list of its uses.
2. Keys and `banda fetch`; an App's code uses a connection.
3. Mail, calendar and drive, through Google's own servers.
4. Between machines, and Banda Cloud.
5. The proxy for programs.

### Still open

- With the fence off
  ([ADR 0115](../adr/0115-the-fence-is-off-until-it-is-designed-whole.md))
  an Agent can read what its Person's user can. Until it is on, this keeps
  secrets out of an Agent's words and logs, and no more.
- A letter is a stranger's text and may tell an Agent what to do. Whether
  sending waits for the Person's yes is the first question of slice 3.
- A key that goes to another machine changes Roma's choice of 2026-12-11
  that the keychain's secrets do not move
  ([ADR 0184](../adr/0184-a-project-s-backup-and-its-move-are-one-file-sealed-by-the-person-s-keys.md)).
- Whether a connection may be for some Projects only.

## What there is to take

Their pages, licences and file lists were read. None was run.

| | Licence | |
|---|---|---|
| [rmcp][rmcp], the official MCP kit in Rust | Apache 2.0, older parts MIT | **Take.** MCP over HTTP with its sign-in: discovery, PKCE, registering itself, refresh, a store of one's own. It uses `reqwest` 0.13, Banda 0.12 |
| `keyring-core`, `age` | in Banda already | **Take** |
| Services' own MCP servers | a service | **Use,** in place of integrations of ours |
| [OneCLI][onecli] | Apache 2.0 | **Parts, later.** A gateway in Rust of some twenty crates, with Postgres beside them |
| [Executor][executor] | MIT | **Ideas.** Local, self-hosted and hosted alike; an account connected once, which no Agent sees. It brings Apps, a store and a server of its own |
| [MCP Gateway & Registry][registry] | Apache 2.0 | **No.** For a company, with Keycloak and MongoDB |
| [Nango][nango] | Elastic 2.0 | **No.** Its licence is not open source |

[Upsy][upsy], by Upstash, is the nearest as a product: for each assistant
and each app full access, reading only, chosen actions or nothing, with a
history and a switch. Its SDK is open; the repository of its core was not
public on this day.

### Where a program can sign in by itself

Each service's public sign-in description was read by one script, with no
account and no sign-in. "Yes" is that it announces a way for a program to
register itself; a service may still allow only programs it knows.

| Announces it | Does not |
|---|---|
| Linear, Notion, Sentry, Atlassian, Cloudflare, Vercel, Figma, Todoist | GitHub, Slack, Gmail, Google Calendar, Google Drive, Stripe |

Google's MCP servers for mail, calendar and drive are
[generally available][google]. For one Person its console makes a client
with no review of an app; one app of Banda's for everyone would need it.

## Workflows

Hooks ([ADR 0226](../adr/0226-a-task-waits-on-a-change-in-what-an-app-answers.md),
[#5626](https://github.com/0x1oceanlabs/banda/issues/5626)) complete what a
workflow needs, so no engine for them is drawn here:

| A workflow's part | What does it |
|---|---|
| When | `wait`: a time, an event, or a change in an App's answer |
| What | A document, as an Arc's goal is, that the Person and any Agent can read and change |
| Who | The Arc, or the Tasks it starts |
| The end | A message, or a Question where the Person decides |

A goal says where to come, a workflow what to do each time. A step that must
go the same way each time becomes an App's code. The first one to try, once
hooks are built: a review of each new pull request, which tells the Person
only what matters. It shows whether these parts are enough.

[rmcp]: https://github.com/modelcontextprotocol/rust-sdk
[onecli]: https://github.com/onecli/onecli
[executor]: https://github.com/UsefulSoftwareCo/executor
[registry]: https://github.com/agentic-community/mcp-gateway-registry
[nango]: https://github.com/NangoHQ/nango
[upsy]: https://upsy.ai/home
[google]: https://developers.google.com/workspace/guides/configure-mcp-servers
