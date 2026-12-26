---
status: accepted
date: 2026-11-06
---

# A Thread moves between accounts and Harnesses, and keeps its history

Roma has two Claude Max accounts and Codex. When one Claude account runs out, the Thread stops with "You can try again after 14:20". Every Thread on that account stops with it. Today the only way on is a new Thread on another entry, which starts from nothing.

What Banda has:

- A second account is a second Harness entry with its own configuration folder (ADR 0003 decision 4, ADR 0055 decision 1).
- A Thread's Harness is chosen when it starts, and stays (ADR 0006 decision 1).
- A Thread keeps its Harness's session as evidence: `Evidence {harness, session}`. A process of another entry opens a new session.
- Banda keeps every item of a Thread in the Project's log (ADR 0002). That log is the history a Thread can take anywhere.

Evidence: [the research](../research/2026-11-06-accounts-and-switching.md) covers T3 Code read from its code, Claude Code, Codex, ACP, OpenCode, Cursor, Amp, Conductor and the account switchers. Its part 4 is a spike of one Claude session continued on two accounts. The mockups are in Roma's `~/Banda/artifacts/accounts/`:

- `accounts-v1.html`: the picker, the limit card, the divider and Add account;
- `accounts-v2-mark.html`: the account's mark;
- `accounts-v3-palette.html`: the colours.

Roma, 2026-11-06:

- Switching is manual only, for now.
- A Thread moves to another Harness in the same Thread.
- Sessions are Banda's, not the Harness's folders: store C.
- API keys come in two levels, the Harness's own sign-in first.
- The mark is the pill (C).
- The palette has four colours, the fourth graphite.
- A new Thread starts on the default account, with a warning when that account is spent.
- "Move all" stays.
- The key is `Mod+Shift+↑/↓`.

## Decision

The points Roma decided are marked _decided_.

1. **An account is one sign-in of a Harness.**
   - In `harnesses.toml` an account is an entry with `of = "<harness>"`. It takes that Harness's program, adapter and CLI, and adds its own `name`, folder and kind. An entry without `of` is a Harness, and its own default account.
   - An existing second entry (Banda's adapter with its own `CLAUDE_CONFIG_DIR` or `CODEX_HOME`) is read as an account of that Harness. The settings Pane offers to write the `of`.
   - **Kinds:**
     - `subscription`: signed in through the Harness's own sign-in (ADR 0004).
     - `api`: the Harness's own API-billed sign-in: Claude Code through Anthropic Console, `codex login --with-api-key`. The Harness keeps the key.
     - `gateway`: a base URL, such as OpenRouter or LiteLLM, and a key.
   - A new account gets a folder Banda makes: `~/.local/share/banda/accounts/<id>/`. Add account also lists the folders already signed in on this computer, such as `~/.claude_second`, to take as they are.
   - **A gateway's key is the only secret Banda keeps.** It goes in the machine's `secrets`:
     - the system keyring where there is one;
     - a 0600 file on a host with no screen;
     - or a reference such as `op://` or `pass`.

     The Harness asks for it with `banda secret get <account>`, Claude Code's `apiKeyHelper` and Codex's `auth.command`, so the key never sits in a file or in an environment. The window can write a key and never read it back. ADR 0004 gains this one exception: a key the Person typed into Banda.

   - As built (step 8, the engine):
     - `harnesses.add_gateway` makes the account: a new folder, `kind = "gateway"` and its address as `url` in `harnesses.toml`. The list makes its `env` from the `url`. Claude Code gets `ANTHROPIC_BASE_URL`, and `apiKeyHelper = "banda secret get <id>"` in the folder's `settings.json`. Codex gets a provider of its own in `CODEX_CONFIG`, `banda-gateway`: its `base_url`, `wire_api = "responses"`, and `auth.command = "banda"` with `auth.args = ["secret", "get", "<id>"]` and two minutes' `auth.timeout_ms`, for the keyring's prompt and then a password manager's (#3817). `MODEL_PROVIDER` chooses it. The carried codex-acp starts its app server with that provider too (a patch), as Codex refuses a chat whose provider is not its process's. A `gateway` with no `url` is the Person's own, reached as its `env` says: Banda keeps no key for it.
     - The key goes in the keyring, named by Banda's data folder (`banda`, `banda-dev` or `banda-local`) and the account's ID. A host with no keyring keeps it in a 0600 file in the state folder's `secrets/`, and so does one whose keyring refuses it: the file is read first, as the keyring may hold an older key (#3817). `BANDA_KEYRING=off` keeps it in files, for tests.
     - The Person reads it, and so does a pass that runs that account: each pass names the account its process or session runs (`runs` in `passes.sqlite3`), as the agents engine issues it. Claude Code's own environment carries its Thread's session pass, so that pass counts. The Agent's shell shares it, so it could read the key too. The Harness holds the key in memory anyway.
     - `harnesses.secret` is no Agent tool. A pass reaches it because its `methods!` line is marked `pass` (`Module::passes_reach`), not because `banda mcp` lists it.
     - A gateway account's status is its address and whether a key is kept: no Harness starts. `harnesses.set_key` (or `banda secret set`) replaces the key. Removing the account forgets it. Banda reads no usage limits for it.
     - The `api` kind: Codex's key goes to `codex login --with-api-key` (`harnesses.api_key`), which keeps it in the account's own `auth.json`. Claude Code's is its `console-login` way.
   - As built (step 8, the window): Add account asks first how the account pays.
     - A subscription goes on as before.
     - An API key account is named and given its emblem. Then Claude Code's signs in to Anthropic Console, and Codex's takes an OpenAI key in the dialog. Its status offers only the `console-login` way for Claude Code and none for Codex, whatever else the Harness offers.
     - A gateway is chosen from presets (OpenRouter, z.ai, Kimi, LiteLLM, each where its Harness speaks to it) or the Person's own address, with its key. The dialog says where the key went and never shows it again.

2. **A Thread runs on an account, and moves** (_decided_). This replaces ADR 0006 decision 1.
   - Each Turn records its Harness, account and model.
   - The Thread's current account is a setting of the Thread, as its model is.

3. **The sessions are Banda's** (_decided_).
   - **Claude Code.** The carried adapter gives the Agent SDK a `sessionStore` that the engine keeps, in the Project. Any Claude account continues a Thread's session, on this computer or, later, on another host.
   - **One adapter process per account.** The process's environment picks the account: the entry's `CLAUDE_CONFIG_DIR`, else the engine's own, as Limits and Usage read it. It never goes in a session's options, because on a resume the SDK follows the process's environment instead (the spike's trap, research part 4).
   - **Codex.** An account's folder is a shadow of the shared `CODEX_HOME`: every entry is linked except `auth.json`, `auth.lock` and `models_cache.json`, as T3 Code does.
     - The engine makes the shadow as the account's process starts. An entry the account's folder has of its own stays, its own `config.toml` say. Its own `sessions` and `archived_sessions` move into the shared ones, file by file. What cannot move is set aside as `<name>.before-banda`.
     - A session that moves to another Codex account first loses its hidden reasoning: the reasoning items go from its rollout before the new account opens it. This replaces "retry once after `invalid_encrypted_content`" (step 4): the reasoning is sealed for the account that wrote it, so the first request on the new account would fail anyway. The visible conversation, tool calls and their results stay.
     - Windows has no shadow, as links need the Person's leave there: each Codex account keeps its own sessions, and a Thread moves to none.
   - `Evidence` names a session by its store (the Harness), not by the entry. `continued_by` asks whether the store matches.

4. **Moving to another account of the same Harness is one click.**
   - The model picker lists the Harness's accounts under the effort slider. Each row has its fullest window as a thin bar, or its reset time when the account is spent.
   - A move continues the same session. Only the prompt cache and the hidden reasoning are lost. There is no confirmation.
   - While a turn runs, it finishes on the old account, and the next turn starts on the new one. A line above the composer says so.
   - The Thread shows a divider: "Claude · Work → Personal · same session". Its hover says the first turn reads the Thread without the cache.

5. **Moving to another Harness is a handoff, in the same Thread** (_decided_).
   - The new Harness starts its own session and receives the history from Banda's log: the first request and the newest messages, up to about 16k tokens. Tool calls go as text.
   - It is told that the rest can be read through `banda` (ADR 0019).
   - The picker confirms this once per Thread, saying what goes and what does not: the reasoning, the cache, the tools' state.
   - The divider unfolds what went, what was left out, and what did not go.
   - Going back to a Harness the Thread used before continues that Harness's own session, and sends only what it missed.
   - Codex's own Claude importer may replace the plain text for Claude → Codex later. That is not part of this ADR.
   - As built (step 5): the history goes before the first message on the new Harness, inside a `[Banda: …]` header and `<history>` tags. It includes messages, tool calls as one line each, plans and answered Questions. Thoughts, notices, pages and issues stay out, and an item longer than 6 KB is cut. A message that runs a slash command goes as it is, without the history. The pending history stays in the Project until an ordinary prompt succeeds, so a slash command, a failed attempt or an engine restart does not consume it. The sessions of the Harnesses the Thread left are kept by where they live (`agents_threads.sessions`). "What it missed" is every entry after that Harness's last turn. Every move writes the Thread's divider, a `moved` item: `same`, `handoff` or `back`, with what went.

6. **A usage limit is a pause, not a failure.** Amended by [ADR 0093](0093-an-account-has-an-emblem-the-person-picks-and-a-new-thread-has-a-fallback-account.md), decision 8: the card's main way on is the fallback account. The turn's red failure becomes a card. It names the account, the window and the reset, and says the turn goes on where it stopped. It offers:
   - **Continue on the account of the same Harness with the most room.** This is the main button: no loss.
   - **The other Harness**, through the confirmation in decision 5.
   - **Wait until the reset**: ADR 0074's snooze until then (PR 630's "Snooze until"). The Thread then retries the turn by itself.
   - **⋯**:
     - the API account, with the price of a turn;
     - "Move all N Threads of Work to Personal";
     - "Accounts…".

   Each way on continues the stopped turn (`agents.retry`) on the new account.

   As built (step 7):
   - The card replaces the red line wherever the stopped turn can go again. The ways on are the fallback when it has room, else the account of the Thread's Harness with the most room, else another Harness's. Then come the best of each kind that is not first.
   - Another Harness asks with the picker's confirmation until the Thread's first handoff.
   - Each way on is one command, `agents.go_on`: the Thread wakes if it was put off, moves, and the stopped turn goes again, in one write.
   - "Wait until 14:20" puts the Thread off and has it go on by itself. While it waits, the card says so and offers "Go on now with …". The Later line above the composer wakes it.
   - The ⋯ menu holds "Try again here", "Move all N Threads of Work to Personal" (when more than one waits) and "Accounts…", which opens Settings → Agents.
   - An account that is itself stopped, on hold or with a billing issue, has no reset. The card says which, in the Harness's words too, and "Try again here" stands on the card (Roma, 2026-12-26, #5574).
   - The API account with the price of a turn waits for step 8, which adds API accounts.

7. **Banda never moves a Thread by itself** (_decided_).
   - Every move is the Person's click or key. That keeps within each vendor's "ordinary, individual use" (research part 3).
   - "Move all" (_decided_) is in the card's ⋯ and in the limits widget's popover, beside a spent account. It is still one click by the Person.
   - Whether an Agent may move its own Thread is not decided here.
   - As built (step 7): "Move all" moves the Threads of every Project on the machine whose latest turn the account's limit ended. Each goes on through `agents.go_on`, as the card's way on does. The widget's popover shows "N Threads wait · Move to Personal" under a spent account. That row is a Slot of the limits widget, `limits.account`, which Threads fills (ADR 0082, decision 8), so the Harnesses' widget knows nothing of Threads. "Move all" goes only to an account of the same Harness, where each Thread keeps its session.

8. **A new Thread starts on the Harness's default account** (_decided_). Replaced by [ADR 0093](0093-an-account-has-an-emblem-the-person-picks-and-a-new-thread-has-a-fallback-account.md), decision 7: while the default is out, a new Thread starts on the fallback. If that account is spent, the chip shows the warning dot and its popover names the reset. Banda does not pick another account for it.

9. **The account's mark is a pill** (_decided_). Replaced by [ADR 0093](0093-an-account-has-an-emblem-the-person-picks-and-a-new-thread-has-a-fallback-account.md), decision 1: the mark is the account's emblem.
   - The pill is a dot in the account's colour and the first letter of its name, on a pale ground of the same colour. The letter takes the text's colour.
   - It stands after the Harness's logo wherever the account's name is not written: the composer's chip and the sidebar's rows.
   - Where the name is written (the picker, the divider, the limit card) the dot alone shows. Charts and legends keep the dot.
   - Two accounts of one Harness with the same first letter get two letters. `mark = "…"` in the entry overrides it.

10. **Four account colours** (_decided_). Amended by [ADR 0093](0093-an-account-has-an-emblem-the-person-picks-and-a-new-thread-has-a-fallback-account.md), decision 3: the Harness's own colour is a fifth, and the green and the light orange change. They replace `--account-1…5` (ADR 0055 decision 4).

    | Slot | Colour | Light | Dark |
    |---|---|---|---|
    | 1 | violet | `#8557c8` | `#a072e6` |
    | 2 | rose | `#ad3272` | `#c54987` |
    | 3 | green | `#17a750` | `#1eab53` |
    | 4 | graphite | `#424242` | `#b7b7b7` |

    - Blue, yellow, orange and red stay with what they mean: working, near a limit, out, needs you, and Claude's logo. Banda's blue accent stays the focus's (ADR 0075).
    - Every pair is apart for colour-blind reading (ΔE ≥ 8.9) and for normal vision (≥ 15.7), and each colour is at least 13 from the status colours. This was checked with the dataviz validator against `#fff` and `#141417`.
    - Graphite has no chroma on purpose. No fifth vivid colour fits: each one tried came within ΔE 14 of the others.
    - A fifth account and later take the colours again from the first. Their letter still tells them apart. An account's colour can be picked in Add account and in its ⋯.

11. **`Mod+Shift+↑` and `Mod+Shift+↓` move the Thread to the previous or next account of its Harness** (_decided_). They are the actions `thread.account.previous` and `thread.account.next` (ADR 0071).
    - As built (step 6): T3 Code's Mod is Ctrl (⌘), and Banda's Mod+Shift+↑/↓ (Alt) already move a Pane (ADR 0025). So the keys are Ctrl+Shift+↑/↓ (⌘⇧↑/↓) in the Thread's scope, the actions `agents.thread.account-previous` and `agents.thread.account-next`. An account that is out is passed over.
    - The confirmation of decision 5 shows until the Thread's first handoff: a Thread that moved to another Harness once moves without it.

## Consequences

- ADR 0006 decision 1, ADR 0055 decisions 1 and 4, and ADR 0004 change as above.
- `GLOSSARY.md` gets **Account** ("one sign-in of a Harness: a subscription, an API key or a gateway"). The Thread entry changes: "Its Harness is chosen when it starts and stays with it" becomes "it runs on an account of a Harness, and may move to another".
- The Project's store holds Claude sessions, so a Thread's size on disk grows by its transcript. The Harness's own folder keeps its copy too, swept by `cleanupPeriodDays`.
- `sessionStore` is `@alpha` in the Agent SDK. A change in it is a carried-adapter change, tested in CI (ADR 0059). If it goes away, a Claude account move falls back to the handoff of decision 5.
- The usage limit's card builds on PR 630's snooze offer.
- Codex's accounts share one `sessions` folder, so the Usage Pane counts their Codex use as one (ADR 0055 decision 1 reads the journal by folder). Counting by account would read each Turn's account instead.

## Steps

Each step is its own PR. Window steps follow the mockups.

1. This ADR and the research.
2. **The engine's accounts:** `of`, `kind`, `mark` and colour in `harnesses.toml`; reading existing second entries as accounts; hosts per account with their own `CLAUDE_CONFIG_DIR` or `CODEX_HOME`; each Turn records its account.
3. **Claude's store:** the carried adapter's `sessionStore` on the engine, `Evidence` by store, and moving between Claude accounts.
4. **Codex's shadow homes** and moving between Codex accounts.
5. **The handoff** to another Harness: the budgeted history, `banda` to read the rest, the divider item, and going back with only what was missed.
6. **The window:** accounts in the picker, the pill and the four colours, the divider, the confirmation and the keys.
7. **The limit card:** the ways on, "Move all", and the widget's action, on top of PR 630.
8. **Add account:** subscription, API key and gateway, the folders found, the machine's `secrets`, and `banda secret get`.
