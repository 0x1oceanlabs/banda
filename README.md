# Banda

![Get your gang together.](docs/images/gang.png)

**Banda is an open-source workspace for you, your team, and your AI agents.**

Choose your agents. Connect your computers. Keep your work yours.

[**Download**](https://banda.so/#install) ·
[Watch Basement Radio (24s, MP4)](https://raw.githubusercontent.com/0x1oceanlabs/banda/main/docs/images/basement-radio.mp4) ·
[Install](#install-it) ·
[Team setup](docs/team-server.md) · [Contributing](CONTRIBUTING.md)

![A demo Task in Banda beside the poster for Basement Radio](docs/images/banda.png)

[![Latest release](https://img.shields.io/github/v/release/0x1oceanlabs/banda?label=release)](https://github.com/0x1oceanlabs/banda/releases/latest)
[![Downloads](https://img.shields.io/github/downloads/0x1oceanlabs/banda/total?label=downloads)](https://github.com/0x1oceanlabs/banda/releases)
[![License](https://img.shields.io/github/license/0x1oceanlabs/banda)](LICENSE)
[![Build](https://img.shields.io/github/actions/workflow/status/0x1oceanlabs/banda/ci.yml?branch=main&label=build)](https://github.com/0x1oceanlabs/banda/actions/workflows/ci.yml?query=branch%3Amain)

## What you can do

- **Bring your own Agent.** Use Claude Code, Codex, Antigravity, Grok Build,
  or any Agent that speaks the [Agent Client Protocol](https://agentclientprotocol.com/).
- **Work side by side.** Open a terminal, browser, file or diff beside a
  conversation. The Inbox shows which Agents need you.
- **Switch Agents mid-conversation.** Banda keeps the conversation and
  gives the next Agent a selection of its history.
- **Put that old ThinkPad to work.** Run Tasks on [another machine](docs/hosts.md)
  from your laptop or invite teammates to [a shared server](docs/team-server.md).
- **Build a tool together.** Ask one Agent to make a Banda App. Use it yourself
  or with another Agent in the same Project.

## Install it

### macOS

On Apple silicon, install Banda with [Homebrew](https://brew.sh).

```sh
brew install --cask 0x1oceanlabs/banda/banda
```

Open **Banda** from Applications. The build is signed ad hoc and isn't
notarized. The cask removes the quarantine flag.

<details>
<summary>Mac login items and uninstalling</summary>

Banda's engine, which runs your Agents, starts as you log in to the Mac,
and keeps running if the app quits unexpectedly. macOS says "Background
Items Added" once, and lists it in System Settings → General → Login
Items & Extensions as "banda", from an unidentified developer, since the
app is signed ad hoc. **Quit Banda** (⌘Q) stops the engine and its
Agents, and so does logging out.

- To start the engine only as you open Banda, set
  `start-at-login = false` in `machine.toml` (Banda's settings, or
  `~/Library/Application Support/banda/machine.toml`). Switching
  "banda" off in System Settings instead makes the engine stop with the
  app.
- `brew uninstall --zap --cask banda` removes everything, the login
  start too. A plain `brew uninstall` leaves it.

</details>

### Linux

Download the x64 [AppImage](https://banda.so/#install)
and run these commands in the download folder.

```sh
chmod +x ./banda-*-x86_64.AppImage
./banda-*-x86_64.AppImage
```

It needs FUSE 3 and adds itself to your launcher on its first start.

### Windows

Download the [Windows installer](https://banda.so/#install)
and run it. The installer works for your user without administrator rights.
It's unsigned, so SmartScreen may warn and Smart App Control can block it.

### Check a download

GitHub attests each file of a release as built from this repository's
`main`. With the [GitHub CLI](https://cli.github.com), signed in, check
the file you downloaded:

```sh
gh attestation verify <file> --repo 0x1oceanlabs/banda --source-ref refs/heads/main
```

It fails for a file changed since, and for releases before 5779.

## What it needs

Install an Agent on the machine where you want it to work and sign in if
it needs an account. Banda includes adapters for Claude Code and Codex.
To add your own ACP Agent, open **Settings → Agents**
and enter its launch command under **Add an Agent**.

Add a folder as a **Project**, start a **Task** and give your Agent a job.

## What it sends

You can run Banda on your own machines without a Banda account.
If you opt in, Banda sends problem reports or usage counts to PostHog
in the US. **Settings → Sharing** shows
what was sent. See [the full list of events and fields](docs/sharing.md).

Banda also fetches a few things by itself, such as its own updates:
[what, from where and how to turn it off](docs/sharing.md#what-banda-fetches-whatever-sharing-says).

Your Agents can send requests and project context to their providers.
The browser connects to the sites you and your Agents open.

## Updates

<details>
<summary>Stable and Dev releases, automatic updates and restarts</summary>

Banda is the stable release. Banda Dev follows each green push to `main`.
To install Dev, use the `banda-dev` cask or the files named `banda-dev`.

The widget on the bar checks for updates a minute after launch,
then every hour. The Banda menu's **Check for updates** checks at once.

- **Linux AppImage:** downloads a new version in the background and
  installs it when you quit. **Update now** in the widget downloads and
  restarts at once; the popover warns that a restart stops active turns.
- **macOS:** Homebrew downloads a new version in the background. **Restart
  window** in the widget installs it and opens Banda again; with no window
  open, only the menu bar icon, Banda does that by itself. Agents keep
  working either way. A Banda that Homebrew did not install, or a Homebrew
  that fails, offers the command instead:

  ```sh
  brew update && brew upgrade --cask banda
  ```

  If the Mac's files are still being published, Banda checks again in a
  minute.

Banda and Banda Dev keep their data and settings apart from each other
and from Banda Local, which runs from a checkout.

</details>

## Build it

[Architecture](docs/architecture.md) · [Decisions](docs/adr/) ·
[Glossary](GLOSSARY.md) · [Contributing](CONTRIBUTING.md)

<details>
<summary>Run, test and package Banda from source</summary>

### Run it from a checkout

You need Rust (stable), Node 24 and pnpm 11.

```sh
pnpm install
cargo build                              # the engine and the fake agent
pnpm --filter @banda/desktop start     # builds the page and opens the window
```

A build from a checkout is Banda Local: it keeps its things in folders of
its own (`~/.config/banda-local`, `~/.local/share/banda-local`,
`~/.local/state/banda-local`) and its window's class is `banda-local`, so
it runs beside an installed Banda without touching its Projects (ADR 0033).
`BANDA_CHANNEL=stable` or `dev`, set for `cargo build` and the window's
build alike, makes it Banda or Banda Dev instead.

To try the window without a paid model on Linux, put this in
`~/.config/banda-local/harnesses.toml`:

```toml
[[harness]]
id = "fake"
name = "Fake AI"
command = "/path/to/banda/target/debug/banda-fake-agent"
```

For the page with live reload, run `pnpm --filter @banda/web dev` and,
beside it, `pnpm --filter @banda/desktop dev`.

### Try a branch

```sh
scripts/try.sh                   # this checkout or worktree
scripts/try.sh agents-turn-run   # a worktree's slug in ../banda-worktrees
```

It builds the tree and opens a Banda Local window from it, with a trial
of its own in `~/.local/state/banda-trial/<slug>`: its Projects and
settings never touch the Banda you work in, and trials of several
branches run at once. The fake agent is its Harness, so a trial costs no
tokens; `--real` offers real Agents instead, `--fresh` forgets
the trial's Projects, `--no-build` starts what was built last, `--list` and
`--forget` look after the trials. Set `CARGO_TARGET_DIR` to one folder
for every tree and only Banda's own crates build again.

A trial's window serves CDP, and `scripts/drive.mjs` drives it: takes its
picture, reads what it shows, clicks, types and presses keys. That is how
an Agent tries what it changed ([`AGENTS.md`](AGENTS.md), "See what you
changed").

### Pack it

```sh
scripts/package.sh dev    # or stable, or local
```

It builds the engine for release, the page and the window, and packs an
AppImage on Linux or an Apple silicon app in a zip on macOS, under
`client/desktop/dist/<channel>/` (ADR 0033). On Windows, under Git Bash, it packs a
per-user installer for x64, with the Node the adapters run on there (ADR
0090). `BANDA_VERSION` names its version; unset, it is Banda Local's,
`0.0.0-local`. A release's is `MAJOR.N.0`, N counting main's commits up to
its own, with the numbers in
[`.github/release.toml`](.github/release.toml) (ADR 0092, decision 5). A Dev's or a Stable's `banda --version` says the
commit it was packed from and that commit's date beside the version. The release workflow packs and publishes Dev on a
green push to `main`
([`.github/workflows/release.yml`](.github/workflows/release.yml)).

Every Dev release carries Windows' installers too, Banda's and Banda
Dev's, unsigned. [`.github/workflows/release-windows.yml`](.github/workflows/release-windows.yml)
installs, reinstalls and uninstalls one for a PR that changes the
installer.

The ways to bring Banda to Linux: [`docs/research/2026-11-02-linux-distribution.md`](docs/research/2026-11-02-linux-distribution.md).

### Check it

```sh
scripts/check.sh               # everything: Rust, types, lints, tests, the window
scripts/check.sh --no-window   # without the window's end-to-end tests
```

</details>

## License

Banda is under the [Apache License 2.0](LICENSE). It includes code from T3
Code, Ghostty and the Nerd Fonts under their MIT licenses; [`NOTICE`](NOTICE)
says which and where.

---

**Let's keep computers personal.**
