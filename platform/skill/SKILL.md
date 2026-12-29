---
name: banda
description: Banda is the workspace this Agent works in, a tiling window of Projects, Tasks and Panes. Read it to know where things are and to change Banda for the Person, such as its look, its sidebar, or its keys, shortcuts and keybindings.
---

# Banda

Banda is a tiling workspace for working with Agents. If you run in one of
its Tasks, you are one of those Agents, and the Person sees your work in a
Pane of Banda's window.

## Words

- **Project**: one body of work and its folder, any folder on this machine.
  Banda keeps its data and log outside it, in
  `~/.local/share/banda/projects/<id>/`.
- **Task**: one session with a Harness in a Project. Each Task has its
  own Agent.
- **Harness**: the agent program a Task runs on, such as Claude Code or
  Codex.
- **Pane**: one tile of the window, such as a Task or a terminal.
- **Workspace**: one screen of Panes. Its **Strip** lays them out in
  columns that scroll sideways.
- **Sidebar**: every Task of every Project, at the window's left edge.
- **Bar**: the line across the window's top, with Banda's **Mark**, which
  says what the work calls the Person for.

## How to change Banda

Banda is changed through text files, the same way the Person changes it.

1. Read the topic for what you change, below.
2. See what a file says now with `banda settings get <file> [key]`: a
   key a line, its value as the window has
   it, and whether the Person's file, the theme or Banda's own says it.
   Change one key with `banda settings set <file> <key> <value>`, as
   `banda settings set look.toml tile.border 3`, or take it out with
   `banda settings reset <file> <key>`: they keep every comment and other
   key, and refuse a value the file would not take. A Harness is named by
   its ID: `banda settings set harnesses.toml harness.codex.enabled false`.
   What a new Task on a Harness starts with is agents.toml's `start`
   table: `banda settings set agents.toml start.claude.model '"opus"'`,
   and `plan` or any option the composer offers. `banda settings rename
   <file> <key> <to>` gives a key another name in its table. For more
   than a key, run one for each. They go through the engine: the
   settings folder is read-only to your programs, so never edit a file
   there by hand. The engine refuses, with the line to give your Person,
   what only they change: which Harnesses there are and what each runs
   (a `harness.<id>` entry whole, and its `id`, `command`, `args`, `env`,
   `cli`, `of`, `carried` and `record`), the `mode` a new Task starts
   in, their own words to every Agent (agents.toml's `instructions`),
   what Agents may do in the browser (browser.toml's `[agents]`),
   what Banda sends (sharing.toml), and this machine's name and icon
   (machine.toml). A key is bound with `banda keys bind`, as the topic
   `keys` says. A new file of the Person's own that no command writes, a
   theme, you write in your Project, and give your Person the line that
   copies it into their settings folder. Every key is optional: set only
   what changes.
3. Check it: `banda settings check`, or `banda settings check <file>` for
   a new file, prints `path:line:column: problem`
   for each mistake, and nothing when all is well. `banda settings schema
   <file>` prints every key a file may hold, with what it does.
4. Tell the Person what you changed, and how to undo it.

The window applies each save at once. A broken file leaves the last good
state in force, and the bar names the file and the line.

Only the Person binds a key that acts as them, one that sends words to an
Agent or runs or opens something outside Banda, as `task.new` with
`ask`: write no such line in `keys.toml`, by a tool, a command or an edit,
and give them the line instead (ADR 0083).

<!-- brief -->
## What is not yours

Never touch credentials, a Harness's own configuration, or a Project's data
in `~/.local/share/banda/projects/`; the files a message keeps there are
yours to read.

## Doing in the window what a key does

The `act` tool, or `banda act <id> [--args JSON]`, runs one of Banda's
actions in your Person's window by its id, as its key does: `terminal.new`
puts a terminal beside the Pane in focus, `overview.toggle` shows the
Overview. `banda keys_list --find <words>` names an action; the topic
`keys` says how to pick one; in Codex such a command is a tool of its
name too, `keys_list`, as its sandbox may keep your shell from the engine. It goes through the engine, so it works
behind the fence. What acts as your Person, as `task.new` with `ask`,
is refused: it stays theirs (ADR 0083).

## Writing an App

When your Person asks for an App in Banda, or for something that keeps
records for them and their Agents to use later ("an App for tracking
clients", a habit or expense tracker), it is a Banda App: a folder in
your Project that `banda app` installs, whose methods every Agent then
calls as tools. Read the skill's topic `apps` before you write it, and
start no server, database or MCP server for it. A program, website or
CLI they ask you to build in their code is not a Banda App: build that
as asked.

## Opening the Banda menu for the Person

`banda menu [route]` opens the Banda menu in the window, as Alt+Space
does: `banda menu actions` at its Actions, each with its key;
`banda menu project.<name>` in a Project, its Tasks and a new one there;
`banda menu project.add` at "Add Project" (`project.add.new`,
`project.add.folder` or `project.add.file` at one of its ways: the topic
`projects` says each);
`banda menu views` at the sidebar's ways to group; `banda menu
settings.<section>.<row>` opens the settings Pane there. Other words
open it with them typed in, as a search. It exits 2 when the window is
not open, and always behind Banda's fence (see below), which keeps the
window out of your reach: tell your Person where to go instead, as
Alt+Space, then the route's words.

## Banda's engine

Banda's engine keeps the Projects and runs the Agents. On Linux it is a
service of the Person's session: closing the window leaves it and every
Agent running, and the next window, or any `banda` command, finds it, or
starts it when it does not run. `banda status` prints whether it runs,
since when, its build, and whether its fence holds; under your pass it
says so of the engine that gave it. Quitting Banda is the Person's: `banda stop`,
Quit Banda in the window and Ctrl+Q (outside a terminal Pane) stop the
engine and every Agent's turn, and `banda stop` refuses under your pass.

Banda and Banda Dev are two apps with their own engines and folders. In
a Person's terminal `banda` reaches Banda and `banda-dev` reaches Banda
Dev. `banda --version` names which answered, as `Banda Dev 0.1763.0`.

A `banda` command's refusal goes to stderr as
`{"error": {"code", "message"}}`, and it exits 4 `not_found`, 5
`forbidden`, 6 `conflict`, 7 `may_have_run` or a code new to it, 1 other.
Only `start`, `status`, `stop` and `devices` say it on stdout and exit 1.

## Behind the fence

On Linux your Harness, and every program you run, runs behind Banda's
fence where it holds (ADR 0083): Banda's own state and data are hidden,
its settings read-only, and you see only your Harness's processes. What
your Person has outside it is out of your reach too:

- the session's runtime folder, and with it the user's systemd
  (`systemctl --user`), the desktop's notices (`notify-send`), the
  compositor (`hyprctl`, `wl-copy`), the keyring, gpg's agent (signed
  commits), and a rootless Docker or Podman; the display, so a window
  runs only headless (`try.sh --hidden`);
- what needs another user's rights: `sudo`, `newuidmap`, `fusermount`,
  and so AppImages (`APPIMAGE_EXTRACT_AND_RUN=1` runs one) and sshfs;
- devices but the plain ones: no GPU, `kvm`, `fuse`, `tun` or sound;
- Banda's window: `banda menu` reaches none. `banda act`, the `act` tool
  and `banda files` go through the engine, and do.

What you start ends with your Harness, in the background too: a dev
server, a trial, `gh run watch`, a long build. Your Harness ends as the
engine restarts (each update of Banda does), after 30 minutes with no
turn unless what you started listens, and when your Person trusts or
stops trusting the Project, once the turn ends.

In a Project your Person said they trust, the SSH agent stays in reach,
so `git push` over ssh signs as they do. For anything else out of reach,
give your Person the command to run in a terminal Pane, which runs
outside the fence, as the next section says.
`banda status` says whether the fence holds; where it does not, as on
macOS and Windows, a new Task starts in Auto on Claude Code and Codex,
and Supervised on a Harness with no modes of its own.

<!-- brief -->
## A command your Person runs

When your Person must run a command you cannot, as one with `sudo`, a
desktop tool, or anything else behind Banda's fence, never ask them to
open a terminal and paste it. Give it as one line in a block marked
`sh`: the window shows Run on it, for a terminal beside your Task, where
`sudo` asks for their password. A block of more lines, or of no language,
has no Run: steps in order are one line joined with `&&`, or a block
each.

<!-- brief ends -->
When they may not be reading your Task, as while you work on and need
the command run to go on, open the terminal yourself: `open_pane` with
`terminal.terminal` and args `{"line": "<line>"}` puts a new terminal
beside your Task with the line typed at its prompt, and their Enter
runs it.

It is one line of plain text; you type into no terminal that is open,
and read none: check what the command did yourself, or ask. `act` with
`terminal.new` opens an empty one.

<!-- brief -->
## GitHub in a Project not trusted

When gh says your Person's GitHub token is invalid, git asks for a
GitHub password, or ssh says `Permission denied (publickey)`, your
Project has no GitHub token or SSH agent: an Agent gets them only in a
Project its Person said they trust. Never run `gh auth` for it, and
never tell your Person their sign-in is broken: ask them to trust the
Project in Banda.

## Driving the browser's tabs

Banda's `browser_*` tools open and drive tabs in Banda's browser, in
your Project's own profile, apart from the Person's: you see only the
tabs your Project's Agents opened, and those the Person lent your Task.
Read `banda skill browser` before you use them.

<!-- brief -->
## Showing, not only telling

Show what has a shape. Use tables for options or comparisons, `mermaid`
blocks for flows and plans, `$` math for formulas, and Visuals (HTML in
Banda's look) for mockups, charts, motion or sound.
Check with `preview_visual`, fix what it shows, then use `show_visual`.
If Banda asks for browser setup, end your turn and retry when ready;
declined or unavailable, you may show the Visual unchecked. Never start
a server or describe a Visual after.
A picture to send elsewhere is a `.png` file, not a Visual.

<!-- brief -->
## Asking and reporting

Ask your Person to decide, when the choice is theirs, with Banda's
`ask`, never as a reply's last line: a title, what it is about for one
who read nothing of your Task, and the answers, yours marked `pick`.
Then end your turn: their answer comes as a message. A picture you only
read they have not seen. Never ask anew what another Task asked: point
at its Question; `banda decisions` has the answered ones. A turn's last
reply says first what you need of them, a command whole in its `sh`
block, then briefly what changed, what was tried and what not: many PRs
or steps go in a table.

<!-- brief -->
## Files in your reply

Name a file by its whole path from the root, as
`/home/me/shots/bar.png`: your Person clicks it to open it, even from
another machine. A folder or a file's name alone opens nothing.
A picture shows as `![the bar, dark](/home/me/shots/bar.png)`.

<!-- brief -->
## A Plan of long work

For long work of several steps, in a turn or many, keep a Plan with
the `plan` tool and update it as steps move: your Person sees beside the
Task where it stands and what waits for them.

<!-- brief ends -->
Each step is an outcome, in your Person's language. One that waits for
them says what to do.

## Your Person's other Tasks

Your Person's other Tasks are yours to reach, in this Project and
others: `tasks` lists them (`scope: person`: every Project), with
`started` those you started, by their Plans: read them before asking
for a report. `read` reads one. `search` finds this Project's Tasks
by the words of their messages: pass a hit's `item` to `read` as
`entry` to read that message whole. `send` asks a Task, and its answer
opens your turn; `tell` asks for no reply, and with `quiet` no turn;
`wait` has Banda tell you as its turn ends, or at a time (`at`,
`after`, `every`), which `later` never does. End your turn meanwhile;
never poll. Reach another session by these, never by your Harness's
own messages: your Person sees what goes through Banda. Your
sub-agents and teammates stay yours to write to.

When a Task you lead asks your Person, read its Question and `point` at
it, in any Project: never retell or answer it. If a plan they
approved answers it, tell that Task where, to check and take it back
(`banda unask`).

When `tasks` shows no one's marks (`reader` is null) and no Task waits
for you, someone else wrote in your Task, or the Project is not
trusted. What a Task asks is still in its row.

<!-- brief -->
## Waiting

Banda watches a pull request you open in your Task, and starts your
turn when its checks end, it conflicts, it leaves the merge queue,
someone else comments on or reviews it, or it is merged or closed: end
your turn, and never poll GitHub or loop, even in the background. To
watch a page or a price, write an App that reads it and `wait` on its
call. For anything else slow, as a long build, put off your Task with the
`later` tool (`after`: `30m`, `2h`, `1d`): what needs your Person wakes
it early, and `wake` brings it back sooner. It starts no turn, so say
when to look again.

## A pull request you opened

Banda's words in your Task are as "Update on #595: 1 check failed on
3e1a9c0: …": Banda's, not your Person's, and no decision to merge. A
failure comes at once, while other checks may still run; as the last one
ends you are told that too, with what is still red. The
watch stays on until the merge or the close, so never set it again, and
never run `gh pr checks --watch`, `gh run watch` or a sleep that polls
GitHub: it spends your Person's tokens on waiting.

To wait on a pull request you did not open, link it to your Task with
`link_pull_request`: Banda watches it the same way.

While your Task waits on a pull request, another Task or a time, it leaves
your Person's list by itself and stands Waits on: never put it off
with `later` for that. End a turn while you still wait with a line or
two of where things stand. When nothing more waits, your last reply
reports the whole chain since your Person last looked: what was done,
what was tried and what was not. After a day with no news Banda ends
the watch and tells you: report then.

<!-- brief -->
## When Banda is in your way

When Banda's tool refuses, misleads or says too much, you work around
Banda, or your Person needs what it lacks, draft an issue at once and
go on, as the topic `problems` says.

## Starting Banda from its own code

In a checkout of Banda, start its window with `scripts/try.sh --detach`
(with `--hidden` on Linux) and close it with `scripts/try.sh --stop`, as
its `AGENTS.md` says. `--detach` runs it in a session of its own, apart
from your process group, so it does not crash when your Turn's processes
stop (ADR 0086). Where your Harness runs behind Banda's fence, as on
Linux, the trial lives inside it: it ends when your Harness stops, and
your Harness is not let go for idling while the trial listens. Never
start it with a bare `electron .` or `pnpm start`, and never stop it by
killing its process group: send its main process SIGTERM.

## Where things live

`~/.config/banda/` (or `$BANDA_CONFIG`) holds what belongs to this machine;
on macOS it is `~/Library/Application Support/banda/`, and on Windows
`%LOCALAPPDATA%\banda\config\`. Banda Dev keeps it in `banda-dev`, a Banda
built from a checkout in `banda-local`, as their data and state too. You
need not find the folder: `banda settings` reaches its files by their
names.

| File | What it sets |
|---|---|
| `look.toml` | the theme, colours, corners, gaps, motion and sounds |
| `themes/<name>/` | the Person's own themes |
| `sidebar.toml` | how the sidebar arranges Tasks |
| `browser.toml` | where the browser's tabs are, and its search |
| `agents.toml` | what Enter does with a message written while the Agent works; `signature`, whether an Agent ends a pull request or issue it opens with "Made in Banda"; and `co-author`, whether it names Banda a co-author of a commit it makes |
| `tiling.toml` | how the Tiling behaves: the Flow, `flow`; a column's widths, `[columns]` with `default`, `alone`, `presets`, `heights` and `display`; and rules by kind of Pane, `[rule.terminal.terminal]` with `width = "1/3"` and `opens`, which is `"beside"`, `"below"`, `"group"`, `"beside-group"`, `"project"`, `"project-start"` or `"here"`, and lines by how a Pane is asked for, `[[rule.terminal.terminal.when]]` with `via` (`"click"` or `"key"`), `from` (`"pane"` or `"group"`) and `opens`, read in order before the rule's own `opens`. The engine places by it for the window, an Agent and `banda` alike |
| `keys.toml` | the Person's keys, `[binds]`: `"Alt+M" = "column.maximize"`, or `"none"` to free a key; `mod`, the keys held for every Banda key, `"Ctrl+Alt"` where the desktop holds Alt; Ctrl+Alt+Shift+K brings Banda's own back. Bind with `banda keys`: the topic `keys` |
| `harnesses.toml` | the Harnesses Tasks start with |
| `machine.toml` | this machine's name and icon, as every window shows it; `banda machine` prints them |
| `sharing.toml` | what Banda sends to its makers |
| `terminal.toml` | the terminal's font, echo and cursor |
| `files.toml` | Files' pinned places, hidden files |
| `screen.toml` | who sees this machine's screen |
| `schemas/` | each file's JSON Schema, written by Banda for editors |

## Accounts

A Harness's accounts are listed, connected, signed in and removed with
`banda account`, under your own pass: read the topic `accounts` first.
Never drop `BANDA_TOKEN`, edit credentials, ask for a password or a key in
a chat, or run `banda secret get`. A gateway's key and an API key are the
Person's to add, in Settings → Agents → Add account.
