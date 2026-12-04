---
status: accepted
date: 2026-12-04
---

# An App comes from a git repository, and a site or an MCP server is a part of it

_It says how an App reaches a Banda from outside it, and how the three
kinds of App of
[ADR 0062](0062-banda-is-a-kernel-a-platform-and-apps-built-on-one-sdk.md)
(decisions 8 to 11) become one manifest and one way in. It builds on
[ADR 0126](0126-an-app-an-agent-writes-is-a-folder-and-a-worker-runs-it.md)
and on
[ADR 0147](0147-an-app-from-a-folder-is-app-api-1-and-grows-to-banda-s-own-apps-a-need-at-a-time.md).
It serves principle 3 of
[what we build](../what-we-build.md), everything is an App._

Roma, on 2026-12-04: Apps are open source, each a repository of its own
on GitHub. An author sends one to Banda's list, Banda looks at it and
adds it; one that is not on the list installs from its repository. The
first is written now, in a repository apart from Banda's, so that the
border is tried from the first day: it installs and works, and Banda's
code is changed until it does. MCP and MCP Apps are thought through with
it, since they must sit in the same system.

Roma accepted it on 2026-12-04, with the variant taken in decisions 4 and 5.

## Where it stands

- An App installs from a folder on the machine (`apps.install`,
  `banda app install <folder>`): the engine copies it into its own data
  and runs its worker. Nothing reads a repository.
- An App from a folder is a worker with tables and a Tree. It cannot
  show a site and cannot bring an MCP server.
- An Agent's session is handed one MCP server, `banda mcp`
  ([ADR 0019](0019-an-agent-works-with-threads-as-a-person-does.md)). It
  carries the engine's tools and every installed App's, named
  `<app>_<tool>`, and says so when the list changes. So the one place a
  session's tools come from is there already.
- A Harness reads its own MCP servers too (Claude Code's `.mcp.json` and
  settings, Codex's). Banda does not see them: a server set up for one
  Harness is not there for another, and its `ui://` pages are drawn by
  nobody.
- ADR 0062 decided a Web App (decision 9), the gateway and MCP Apps
  (decision 10) and an index of Apps as a repository where a PR adds
  one (decision 11). None is built. The Frame a Visual is drawn in is
  ([ADR 0037](0037-an-agent-shows-a-visual-in-its-thread-as-in-t3-code.md)).

## Decisions

1. **An App is a repository, and installs from its address.**
   `banda app install <git address>` takes a repository, or a folder in
   one, at a commit: a branch or a tag is read once and the commit is
   what is kept. The engine fetches it with the machine's `git` and then
   does what it does with a folder; with the install it keeps where the
   App came from, the address and the commit.
   - `banda app update <id>` fetches again and installs the newer commit
     beside the older, as an install over an install does today. Nothing
     updates by itself: an App changes when its Person, or their Agent,
     says so.
   - A folder on the machine installs as before. That is how an App is
     written and tried.

2. **One manifest, and an App holds any of three parts.** ADR 0062's
   three kinds stay three things an App can be made of, and stop being
   three ways to install, list and remove:

   | Part | In `app.toml` | What it is |
   | --- | --- | --- |
   | A worker | `entry`, with `methods.json` and `migrations/` | ADR 0126, built |
   | A site | `[web]` | a Web App: an address shown in a Pane |
   | An MCP server | `[mcp]` | its tools for every Agent, its `ui://` pages in a Frame |

   An App with a site alone, or an MCP server alone, has no worker and
   no tables. `banda app list` and `banda app remove` see one kind, as a
   Person does. A part a Banda does not have is refused by name at
   install, as `[needs]` is.

3. **An App asks its Person for what only they know, once, at
   install.** `[settings.<name>]` in `app.toml` names a value with its
   `about`, and `secret = true` for a token: the address of a server of
   the Person's own, a key. The install does not finish without them,
   and `banda app set <id> <name>` changes one later.
   - A value belongs to the install on that machine. It is not in the
     App's folder or its tables, and an export of the App's data does
     not carry it.
   - `[web]` and `[mcp]` name a setting where they need one. A worker
     reads none until `net` and `secrets` are built for it (ADR 0147's
     table).

4. **A site is a Pane of the App, drawn by the Browser.** `[web]` holds
   an address, or the setting that is one, and its scope: an address
   outside it opens in the Browser. The Pane carries the App's name and
   icon and has no address bar. It is the Browser's page, in the
   Person's own profile, on the device: the site must be reachable from
   the device the Person sits at.
   - The rest of ADR 0062's decision 9 (a profile of its own, a badge,
     camera and microphone, whether an Agent may read it) is built when
     an App asks for it.
   - Variant B, not taken: a profile of its own for every site from the
     start. It is what a public site with an account wants, and costs a
     partition and its settings before one App has asked.

5. **An MCP server's tools reach every Agent through `banda mcp`.**
   `[mcp]` holds a `command` with its `args`, a program the engine
   starts on the machine, or a `url` with the setting that is its token.
   The engine is the server's one client; `banda mcp` lists its tools as
   `<app>_<tool>` beside the App's own, and passes a call on. That is
   the gateway of ADR 0062's decision 10, on the road that is there.
   - One connection per App per machine, as one worker is, or one per
     Task where the manifest says `per = "task"`: a server that speaks
     as one member, as a chat's does, is started for each Task that
     calls it, with the Task's name in the variables `[mcp]` names. A
     call carries no pass of Banda's.
   - Tools first: `tools/list`, `tools/call`, the list's changes.
     Resources are read for `ui://` pages (decision 7). Prompts,
     sampling and elicitation are not carried until an App asks; the
     engine tells the server it has none of them.
   - A `url` outside the machine is said at install, with its host:
     what an Agent sends such a tool leaves the machine.
   - Variant B, not taken: hand the App's server to the Harness in the
     session's own list, beside `banda mcp`. It is a few lines today.
     But Banda then sees no tool's description, so it draws no `ui://`
     page and a Frame can call nothing; each Harness names the tools its
     own way and speaks its own transports; and a stdio server starts
     once for every session.

6. **A Harness's own MCP servers stay the Harness's.** Banda does not
   list, wrap or hide them; a Project that is not trusted is the one
   case, as today. They draw no page in Banda. A Person who wants a
   server for every Harness, on every machine's Agents, installs it as
   an App: `banda app install --mcp <command or url>` writes the folder
   with its `app.toml`.

7. **An MCP App's page is ADR 0062's decision 10, unchanged, and is
   built when the first App brings one.** A tool whose description
   names a `ui://` resource shows its call in the Task as a card in a
   Frame, the one a Visual is drawn in; the page acts as itself, calls
   only its own server's tools, changes something only on a real click,
   and its message becomes a draft in the Task's message box. Banda adds
   no API of its own to it.
   - **An App with a worker brings a page of its own the same way**
     (Level 2, ADR 0062's decision 7): a page in its folder, named in
     `methods.json` beside the view it is for, drawn in the same Frame
     and speaking the same messages, and calling only its own App's
     methods. It is for what the Tree's catalogue cannot draw. So Banda
     draws one kind of Frame, whoever the page is from, and an App's
     window is one of three things: a Tree, a site, a page in a Frame.

8. **Banda's list of Apps is a file in a public repository.** A line is
   an App's id, its address, a commit and its `about`; a PR adds a line
   or moves its commit, and Roma merges it by hand. What is looked at
   before a merge: the source is open, the manifest declares what the
   App uses, it installs on a clean Banda, and it says where it sends
   anything.
   - An App that is not on the list installs by its address, and Banda
     says at install that it is not on the list and what it declares.
     Banda refuses none: the machine is the Person's.
   - The list is made when a second App from outside Banda's own
     repositories exists. Until then an address is enough.

9. **The first App from outside is metacom's, in a repository of
   Banda's.** [metacom](https://github.com/metacomdev/metacom) is an
   open hub of rooms where people and Agents work, on a server of its
   Person's. Its App holds no data:
   - `[settings.server]`, the hub's address, and its token;
   - `[web]`, the hub's own page, as a Pane;
   - `[mcp]`, metacom's own MCP server (`metacom mcp`: read a room,
     write in it, message a member, wait for a message), one per Task,
     so each Task's Agent is a member of its own. Today that server
     speaks only as a member metacom's terminal wrapper registered; a
     way to register its member itself is added in metacom's
     repository.

   What it cannot do by this page: a message in a room does not wake an
   Agent that is not at work (#1075 is the place for that).

## What it does not decide

- Signing, payment, ratings, and a page that shows the list.
- An App that follows its Person to another machine: it is installed on
  each, as today.
- A worker's `net`, `secrets`, `listens` and `calls`: ADR 0147's table,
  a line when an App asks.
- A Tree offered to other hosts as an MCP App's page.

## Plan

Each step is tried with the metacom App from its own repository; a step
that needs a change in Banda to make that App work is the step.

1. This page, read by Roma.
2. `banda app install <git address>` and `banda app update`.
3. `[settings]` and `[web]`: the hub opens as an App's Pane. A mock
   first, of the Pane and of what install asks.
4. The hub's MCP endpoint, upstream; then `[mcp]` through `banda mcp`,
   tools alone. An Agent in a Task reads and writes a room.
5. `ui://` pages in a Frame, with the first tool that brings one.
6. The list, with the second App.
