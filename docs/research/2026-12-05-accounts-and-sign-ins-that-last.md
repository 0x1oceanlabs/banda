# Accounts and sign-ins that last: why sign-ins drop, and what the Harnesses allow

Evidence for how Banda manages several Accounts of one Harness, on one
machine and on several, beside other programs that start the same
Harnesses.

- **Date:** 2026-12-05.
- **Sources:** two of Roma's machines (a laptop with Banda, Banda Dev,
  Omarchy's account manager and T3 Code; a server with Banda, Banda Dev
  and T3 Code), read for structure only, never for a token; Banda's
  `platform/harnesses` and ADRs 0043, 0055, 0078, 0093, 0104, 0105
  (Omarchy), 0106, 0108, 0120, 0141; Omarchy's
  `omarchy-agent-account-*` scripts; T3 Code's source; the docs of
  Claude Code, Codex, OpenCode, Oh My Pi, Gemini CLI, Cursor and
  Copilot CLI.
- **Limits:** research, not a decision. Tags: [here] seen on these
  machines, [docs] official docs, [src] read in source, [issue] a
  user's report, [inf] inferred. The web pages were read by an Agent
  through a fetch that summarises: check a phrase on its page before
  quoting it again. No long-lived token was made or tried.

## 1. What happened

Sign-ins of four Claude Code Accounts kept dropping on both machines.
The causes found:

| Cause | How it works |
| --- | --- |
| One sign-in in two folders | Claude Code's refresh token works once [docs]. Its lock holds within one folder [docs]. A copy in another folder or on another machine dies at the first refresh [inf, matches what was seen]. |
| Omarchy seats an Account | `omarchy agent account use` moves the chosen `.credentials.json` into `~/.claude` and removes it from the Account's folder, so running sessions follow [src]. Banda pointed fixed Accounts at those folders: one looked signed out, and the default ran as another login [here]. |
| Omarchy copies to a machine | `omarchy agent account copy <host>` sends the same refresh token over ssh, with no warning [src]. |
| A sign-in has an end | A browser sign-in ends about 30 days after it was made; using it does not move the date [docs]. The client keeps the server's `refresh_token_expires_in`, 30 days when none is sent [src]. Sign-ins made on 13 November ended on 12-13 December [here]. |
| Banda Dev keeps its own | Banda and Banda Dev keep separate `harnesses.toml`, Account folders and keyring names (ADR 0141). The server's Banda Dev had two Account folders of its own: one dead, one signed in as the wrong login [here]. |

Several programs on one folder do no harm: one folder is one lock, and
Claude Code orders the refreshes itself [docs]. T3 Code and Banda both
only set `CLAUDE_CONFIG_DIR` [src]. What breaks a sign-in is a file
copied or moved.

## 2. What the Harnesses allow

**Claude Code**

- Several accounts: one `CLAUDE_CONFIG_DIR` each, and nothing else: no
  `switch`, no profiles [docs]. On macOS the Keychain entry is keyed to
  the folder [docs; one old report says otherwise, issue].
- `claude auth status` gives `loginExpiresAt`, with no network. The
  only renewal is a new sign-in [docs].
- `claude auth login --email <address>` fills the address in [here].
- `claude setup-token` prints a token for `CLAUDE_CODE_OAUTH_TOKEN`:
  one year, never refreshed, spends the subscription. It cannot start
  Remote Control or fetch claude.ai's connectors [docs]. Users report
  that limits cannot be read with it and that it is revoked only by
  hand at claude.ai [issue].
- No helper supplies a claude.ai token: `apiKeyHelper` returns an API
  key [docs].
- Terms: a third party may not "collect, store, or intermediate
  Claude.ai credentials or session tokens"; signing in must go through
  Anthropic's own flow. An end user signing in to the unmodified Claude
  Code with their own subscription is allowed [docs].

**Codex**

- `auth.json` in `CODEX_HOME`, or the keyring. "Use one `auth.json` per
  runner": never one file for several machines [docs]. A server signs
  in with `codex login --device-auth` [docs].

**Others**

- OpenCode keeps several accounts a provider (`opencode auth switch`),
  moved with `XDG_DATA_HOME` [docs]. Oh My Pi has `--profile` [here].
  Copilot CLI has `COPILOT_HOME`; Cursor and Gemini take a key from the
  environment on a server [docs].

All of them share one shape: a folder or a profile for each account,
and the vendor's own sign-in command.

## 3. What Banda has, and lacks

- An Account is an entry in `harnesses.toml` and a folder, for Claude
  Code and Codex. Banda never copies or moves a credential file
  (ADR 0104, ADR 0105).
- Omarchy's Account folders appear by themselves and are used in place
  (ADR 0105).
- A sign-in on another machine runs from this window (ADR 0108,
  decision 5).
- Lacking: who is really in a folder (issue 1202), the day a sign-in
  ends, a word ahead of it, one list for Banda and Banda Dev, a view
  across machines, a sign-in for a machine nobody sits at.

## 4. Other programs

| Way | Who | What goes wrong |
| --- | --- | --- |
| A folder for each account | T3 Code, Banda, Anthropic's docs | Nothing, while no file is copied |
| Swap the credential file | Omarchy, claude-swap | Stale copies; a sign-out revokes a parked token [docs of claude-swap] |
| A proxy with a pool of tokens | CCS, relay services | Refresh races; accounts closed in waves [issue]; against the terms |
| The Person's one sign-in | Zed, Conductor | No second account |

Omarchy has no way to mark an Account as kept by another program. A
running process with the folder in its environment is the one thing
that holds a seat back [src].

## Sources

- https://code.claude.com/docs/en/authentication
- https://code.claude.com/docs/en/env-vars
- https://code.claude.com/docs/en/errors
- https://code.claude.com/docs/en/legal-and-compliance
- https://code.claude.com/docs/en/agent-sdk/overview
- https://learn.chatgpt.com/docs/auth
- https://opencode.ai/docs/cli/providers
- https://github.com/realiti4/claude-swap
- https://docs.ccs.kaitran.ca/tutorials/token-management.md
- https://zed.dev/docs/ai/external-agents.md
