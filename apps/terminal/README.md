# Terminal

The terminal App: a program on a PTY in the engine, drawn by Ghostty in
its Pane. [The architecture](../../docs/architecture.md#modules) is the
map this page is one part of. A change to this App changes this page in
the same PR.

## What it does

- **A Terminal is a program on a PTY** in the engine, run as the Person:
  their shell in the Project's folder, or a program with its arguments,
  never a shell line, such as a Harness's sign-in. It starts in the
  Project's environment (ADR 0084), as does every server run in it. It
  needs the Run right, and it belongs to its Project. The window chooses
  its ID, so a Pane names its terminal before the engine answers
  (`terminal.open`). Opening one whose program ended runs the program
  again.
- **Its program runs in the terminals' holder** on Linux and macOS (ADR 0175):
  `banda hold`, a process apart from the engine, which the engine starts
  and owns (`platform/environments`' `hold`). The App asks for a PTY as
  before and says its program is to outlive the engine
  (`Program::outliving`), with what every engine after knows it by:
  its ID, Project and how it was opened (`handover.rs`' `Identity`). A
  Harness's sign-in does not, and stays the engine's child. Where no holder starts, the PTY is the
  engine's own.
- **A stop hands each terminal over** (ADR 0175, decision 5):
  an engine that stops for an update, Restart or its service's stop
  leaves each open terminal whose program runs a record with it in the
  holder
  (`handover.rs`: its history with its run and numbers, how many bytes of
  output that holds, its size, title, marks and calls;
  `PtyControl::keep`), and tells its holder. The next engine takes each up as its Project opens, before it
  listens: what the holder kept after the bytes the record holds goes on
  the history, so a window that drew the terminal hears only what it
  missed. One that printed more
  meanwhile than the holder keeps is drawn again from its tail, in a new
  run. A terminal whose program ended, one closed and still stopping,
  and one in a Project that did not open, is not taken up but stopped.
- **After a crash a terminal goes on** (decision 6): the holder keeps
  what an engine that ended with no word left, and the next takes each
  up as above, its screen drawn again from the holder's last 1 MiB in a
  new run, and sends it its size again so a full-screen program draws
  itself. Its snapshot says `redrawn`, and the Pane says "Drawn again
  from the last 1 MiB" until the Person types.
- **Quit ends them** (decision 9): `banda stop`, or the window an engine
  is the child of closing, tells the holder to end, and every terminal
  with it. A holder no engine came back to in 5 minutes ends so too.
- **A holder of another build drains** (decision 7): each holder
  listens at a name of its own, `hold-v<version>.<when>.sock` in the
  state folder, as the unit `<folder>-hold-v<version>-<when>`. An engine
  owns every one there and takes their terminals up; it tells each but
  one of its own build to drain, so it takes no new terminal and ends
  with its last, and starts one of its build where none is left. It
  hands each over, or ends each on Quit, as it stops.
- **An update waits for no terminal in a holder** (decision 10): the
  module tells the engine how many terminals are open (`Hands`) only of
  those that would end with it, so an update restarts under a shell
  that runs. One with no holder, as before a holder starts, still holds
  it.
- **Quit asks about a command that runs** (decision 9): the module
  tells `Hands` too how many terminals run a command in front of the
  shell, held ones as well, and `machines.at_work` says it for Quit's
  question. A shell at its prompt is not counted.
- **What it printed stays in memory**, the newest 2 MB, never in the log: a
  screen repaints megabytes. A restart leaves it in the holder's memory,
  for the next engine alone. The bytes become text as they come, a
  character split between reads whole. A window's screen keeps
  `scrollback` rows of `terminal.toml` (10,000) above what it shows, so
  more than the engine's 2 MB while it stays drawn; drawn again, as after
  a crash, it has the 2 MB.
- **A window watches it through a stream** (`terminal.watch`): the screen
  so far first, then what it prints and the size a window gives it, then
  how it ended. Every window that opens it sees the same screen, and a
  window that falls behind gets the whole screen again.
- **A window back after a reconnect goes on from what it drew**
  (`terminal.watch {after}`, #1236; ADR 0106, law 4). The screen and each
  piece of output say how much of the terminal's output they reach
  (`Drawn`: the history's run, and a count of its pieces). The contract's
  session asks a stream again with what its caller says then
  (`Engine.stream`, its params as a function), so the Pane asks with what
  it drew by then. The terminal answers `resumed`: what the window
  missed, which may be nothing, and its size and its end, with no screen
  again. What it missed is old, so the Pane types none of the screen's
  answers to it, as for a snapshot. A place the history no longer keeps,
  one it never reached, or another run's (a terminal opened again under
  its ID) gets the whole screen as before, and so does a window of an
  engine older than this.
- **Typing waits at most 5 seconds** for a program that does not read.
- **Banda marks a shell's prompts and commands** (OSC 133, #1833): a
  bash, zsh or fish started with no arguments reads Banda's file
  (`engine/shell/`, written into the engine's state as it starts): zsh
  through a `ZDOTDIR` of Banda's, bash through `--rcfile`, fish through
  a `vendor_conf.d` on `XDG_DATA_DIRS`. Each reads the Person's own files
  first and puts back what it was started with. The engine reads the
  marks as the shell prints them (`marks.rs`): where its prompt stands,
  so a line an Agent wrote is typed there and not before (ADR 0151), and
  when a command ran and ended, with its status (not on macOS's bash
  3.2, which has no PS0: there only prompts). Under a ble.sh the
  Person's bashrc attached, as Omarchy's, the marks are added in its
  hook (`blehook PRECMD`): ble.sh keeps the prompt command it found as
  it attached and puts it back at each prompt, over what is set after.
  `shell-integration =
  false` in `terminal.toml` turns it off at the next shell.
- **It says what calls its Person** (ADR 0161, `terminal.calls`), and
  again as that changes; the window tells them as it does an Agent's
  call. `marks.rs` reads all a program says to its terminal, as it
  prints: the shell's marks, the bell outside any sequence, a notice
  (OSC 9, 777 `notify`, kitty's 99) and its own state (OSC 7501), a
  sequence cut between reads whole, one over 4 KB dropped, a stranger's
  words made one plain line. `calls.rs` makes that a call: a command
  that ran longer than `notify-after` in `terminal.toml` (10 seconds; 0
  for never) calls `done` or `failed` as it ends, but for 130 and 141,
  and never in a bash before 4.4, which marks no command's start;
  the bell and a notice call `asking`; OSC 7501 calls, or says the
  program works and how far, and a new prompt or the program's end takes
  back `working` and `blocked`. A call is named by the command that
  ended or the program in front, stays until `terminal.seen`, and the
  same call again is no news. A shell Banda marks shows what runs in
  front even when it was opened by name. Once a command has run a
  second, it says since when (`runs`), till it ends or a prompt comes:
  one as short as `ls` moves nothing in a window.
- **A file dropped on it types its path** (#1833), quoted for a shell,
  as a paste does (`pane/src/dropped.ts`): a row of Files of the
  terminal's machine, and a file from another app while the terminal
  runs on this computer, its path as the desktop reads it
  (`PaneDevice.pathOf`, Electron's `webUtils.getPathForFile`). A row of
  Files of another machine types nothing and says where it is. Another
  app's file with no path on the terminal's machine, as any in a
  browser's tab or one dropped on a terminal of another machine, is kept
  there first where a file dropped on a Thread is (`bytes.keep`, #4600),
  and its path there typed in its place among the others, which type
  their own (#4622). One that cannot be kept types none of the drop and
  says why.
- **A program may write the clipboard, never read it** (OSC 52, #1833):
  nvim or tmux, here or over ssh, puts text on the clipboard of the
  device whose window draws it, from the Pane the Person types in alone.
  The Pane finds the sequence in the output it is sent
  (`pane/src/clipboard.ts`), cut between pieces or not, up to about 1
  MB, and drops one that another sequence, CAN or SUB ends; what a
  screen draws again whole, after a restart, writes nothing. A read
  (`?`) is answered with nothing.
- **A new shell here starts where the last one was** (#1479): reopened
  once its program ended, a terminal starts in the folder its shell's
  last look saw, while that is still there.
- **A close stops all in the terminal's session** (#464). The program
  leads a session and a process group of its own. A close sends all in
  the session a hangup and a request to stop, then a kill to what still
  runs a second later: a job in a group of its own or under `nohup`, and
  what the shell left after it ended, as a terminal that ended holds its
  program till it closes. What left the session lives on, as `setsid`
  does: a daemon, tmux, an editor's window; a server of it still shows
  with its Stop. A close ends every watch.
- **It says how many of a Project's terminals run a program in front**
  (`terminal.running`), and again as that changes: one the shell put in
  front, as `vim` or `cargo build`, or the program a terminal was opened
  with, until it ends. A shell that waits for what is typed runs none.
  The count comes from the looks that name a shell's header, so it costs
  no polling of its own. It is there so a machine's update can wait while
  one runs, as it waits for a Turn (ADR 0106, decision 4).
- Its methods are the `methods!` table in `apps/terminal/engine/src/lib.rs`.
- **Its Pane** (`apps/terminal/pane`) draws a terminal with Ghostty:
  T3 Code's adapter over `libghostty-vt` compiled to WebAssembly,
  vendored in `client/ghostty`, on a canvas in the window's colours.
  - Opened from the menu, it starts the Person's shell, and starts it
    again when its engine lost it and has not restarted since. Under a
    new boot of the engine, its shell gone with it, it says "Its shell
    ended with Banda" and waits for "New shell here" (ADR 0106, decision
    4; ADR 0175, decision 8). The Pane keeps that boot in its args, so
    one restored after Banda quit says so too, rather than start a shell
    by itself (#1477). A Pane kept from before it kept one starts its
    shell once more, as before.
  - Closed, it stops its shell, once no other Pane shows it, on any
    device (#2447): the engine keeps which Panes show each terminal from
    what the workspaces say (`pane.shown`, `pane.left`; `shown.rs`) and
    stops the one the last leaves, with no window (P1-8). If the machine
    cannot yet acknowledge the change the Project kept, the Listener
    retries just that acknowledgement and still hands back the decision
    to stop the shell (#4012). A terminal no
    Pane ever showed, as one the CLI opened, it leaves alone. A Pane of
    another machine's Project is heard the same: the engine of the
    machine whose window shows it carries each word there (`stood`, ADR
    0182), and keeps it while that machine is away, for 7 days. Closed
    then, the window says "Closes on arc once it is back"; once arc is
    back, its shell stops, a shell kept by its holder across a restart
    of arc's engine too (ADR 0175). A machine removed from the network
    lets go of the shells its Panes showed, as a device removed does. Only a member of this machine's
    network is carried a word: closed on a machine reached only over
    ssh, the window says "Still running on arc: it is not in your
    network. Add it in Settings → Machines."
  - Another Pane that started a program opens it on that terminal, as a
    sign-in does: `{kind: "terminal.terminal", args: {terminal, title,
    shell: false, done}}`. `done` is a list of commands the Pane sends
    once the program ended with code 0, in order, each only once the one
    before went through, as `a && b` does. Each says where it runs: a
    Project, or with none, the machine (ADR 0040, decision 5). Its ID keeps
    each once only. Then the Pane closes.
  - An Agent opens it with a line alone (`open_pane`, args `{line}`; ADR
    0151): one line of plain text, which `agent_pane.rs` holds. From a
    session in a Copy, the workspaces add that Copy (`copy`), so its
    shell starts there (ADR 0145, decision 10). The Pane
    takes its own ID for its shell's and hands the line to
    `terminal.open`. The engine types it with no Enter into the shell
    that open starts, once the shell printed and went quiet (its prompt
    stands), and into a terminal once while the engine runs: two windows
    that show the Pane, or a device that shows it later, type nothing
    more. The Pane says "An Agent typed this line. Enter runs it." till
    the Person types or pastes. An Agent types into no terminal that is
    open.
  - It sends what the Person types one call after another, as the engine
    runs calls side by side.
  - Its Watch (`TerminalWatch.tsx`) lists a terminal that calls as an
    item that is no Task. Its machine's inbox (`calls.inbox`, P4-5b)
    says each Project's calls, as the engine hands it what `terminal.calls`
    says (`HeardCalls`); an engine whose inbox does not carry them has the
    Watch follow `terminal.calls` in each Project, until #4968. Each is
    listed as `Listed.task: false` (ADR 0161, decision 1), which its Pane shows
    (`PaneKind.shows`). So the Window tells of it as of a Task's call:
    its sound, a toast or a notice whose button goes to the terminal, the
    bar's Mark, and nothing while the Person looks at it. No list of
    Tasks and no count takes it. The Pane in focus in a window in front
    says `terminal.seen`, which takes the call back, in a window of its
    own too: each Pane, and the Watch where it reads them itself, follow
    a Project's calls on one stream (`calling.ts`). What a terminal calls for while that Pane is
    looked at, the Watch lists nowhere, so a bell rung under the Person's
    eyes moves nothing in the Window.
  - What it says it is called (`PaneProps.label`, `labelOf` in
    `calling.ts`) carries where it stands (ADR 0161, decision 5): while
    it calls and the Person looks elsewhere, the call's Mark, its words
    and since when, under the name of the command that called; while it
    works, the working Mark and how far, or since when; while a command
    runs, since when. Its sidebar row draws the Mark in its icon's place
    and the time or how far in its detail's, in the call's colour. Its
    header's Mark the App draws in the Slot `pane.header` (`header.tsx`),
    from what its Pane said (`sayLabel`, as the Slot gives the Pane
    alone), as the Tiling draws none and only leaves its icon out. The
    label, the look and `terminal.seen` live in a leaf beside the
    screen (`Says`), so a title or a call draws no screen again.
  - Its keys go from prompt to prompt (ADR 0161, decision 7):
    `Ctrl+Shift+PageUp` and `PageDown`, `⌘⇧` on a Mac (#2484)
    (`terminal.prompt.before`, `terminal.prompt.after`, the terminal's
    scope, so Keys changes them). The prompt before or after the one at
    the view's top comes to its top, its row lit for a moment; down past
    the last, the view goes to the bottom. They go by the rows the shell
    marked (OSC 133), which Ghostty keeps: a shell Banda does not mark has
    none, and no mark is drawn beside a prompt.
  - Closing the Pane closes its terminal. Moving it to another column or
    workspace draws it again and does not.

## In a Copy

A terminal whose args name a Copy of its Project's folder (ADR 0145,
decision 10) asks all it asks in that Copy (`Engine.in`), so its shell
starts in the Copy's folder, and its header says the Copy after what
runs. `terminal.run` takes the Copy from the Task that ran the line.
