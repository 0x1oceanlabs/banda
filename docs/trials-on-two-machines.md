# Trials on two machines

How an Agent tries a slice that needs two machines (a window on one, a
Task, a tab or a terminal on the other) with no step of Roma's: a trial
on arc, a trial on devbox, joined through a test relay of its own. Each
trial is the one `scripts/try.sh` makes ([AGENTS.md](../AGENTS.md#see-what-you-changed)),
with its own keys and Projects, so Roma's Banda, Banda Dev, their networks
and relay.banda.so's list are never touched.

The road is the one Roma takes with relay.banda.so (an invitation pasted
in Add a machine, ADR 0177), with no `tailscale serve`: the window
reaches the other machine by its host key, through the relay. Below,
*the machine* is the trial whose Task or tab is used, and *the device* is
the trial whose window joins it. Either may be on either machine.

## 1. Two trials

The same commit on both, from a worktree of each machine's own:

```sh
# arc: a short trials folder, as a Copy's long path makes the window's socket path too long
export BANDA_TRIALS=/tmp/claude-1000/two CARGO_TARGET_DIR=~/.cache/banda-target
scripts/try.sh --hidden --detach

# devbox, in its worktree of the same commit
ssh devbox 'cd ~/code/banda-worktrees/<slug> && source ~/.cache/banda-dev-libs/env.sh \
  && export BANDA_FENCE_TESTS=skip && scripts/try.sh --hidden --detach'
```

A first build takes many minutes: run each in the background
(`run_in_background`), not in a loop that waits. Each trial's own `banda`
is in its folder (`$BANDA_TRIALS/<slug>/banda`, or
`~/.local/state/banda-trial/<slug>/banda`); every command below that
says `banda` means that one, never `bin/banda`.

Each trial names itself after its machine. Where arc's own Banda is
`arc` too, give the trial another name, so its rows read apart:
`banda settings set machine.toml name arcm`.

## 2. The test relay

On one machine both reach on the tailnet, here devbox:

```sh
ssh devbox 'cd ~/code/banda-worktrees/<slug> && scripts/test-relay.sh start'
# http://100.74.190.39:43340
```

[`scripts/test-relay.sh`](../scripts/test-relay.sh) builds iroh-relay
once, at the version `infra/relay` runs, and starts it over plain HTTP on
that machine's tailnet address. Its folder and port are every
session's on that machine, and another's relay may hold port 43340
already: give yours a folder and a free port of its own, and the same
two to `stop`:

```sh
ssh devbox 'cd ~/code/banda-worktrees/<slug> \
  && BANDA_TEST_RELAY=~/.local/state/banda-test-relay-<slug> \
     BANDA_TEST_RELAY_ADDRESS=100.74.190.39:<port> scripts/test-relay.sh start'
```

It lets everyone in. To try the refusals
Roma sees, start it with `--list`: it then lets in only the keys put on
its list (`allow KEY`), as relay.banda.so does.

## 3. The machine's relay

On the machine's trial:

```sh
banda settings set machine.toml relay http://100.74.190.39:43340
banda settings set machine.toml serve-door false
```

Set the same `relay` on the device's trial too: the machines meet each
other by their host keys at their own relays, so both must be at one,
and with `--list` both host keys are on the list. A machine the relay
does not let in is not met, and nothing but `engine.log` says so (#2831).

Its engine dials in at once: its `engine.log` says
`home is now relay http://…`. With `serve-door` off it serves no door on
the tailnet, so the device has no other road and the relay is the one
tried. With `--list`, put the machine on the list by its host key first:
`scripts/test-relay.sh allow $(banda status | jq -r .host_key)`.

## 4. The invitation, and Connect

On the machine's trial:

```sh
id=$(banda devices invite | jq -r .ok.id)
banda call network.invitation "{\"id\":\"$id\"}" | jq -r '.ok.links[0]'
# http://100.74.190.39:43340/#<host key>.<secret>
```

That link brings a device of the machine's owner. One that brings a new
Person as a member of the machine (ADR 0179, decision 15) is
`banda call network.invite '{"role":"member","name":"Lena"}'` (or `admin`, `viewer`; the name is needed with a role),
whose link is read by its id the same way.

The link is at the relay, first, because `machine.toml` names one. It
lets in one device, within five minutes. In the device's window:
Settings → Machines → Add a machine, paste it, Connect. Over CDP (a
trial that knows no other machine yet shows no machines pill in its
bar, so the way is Settings):

```sh
D="scripts/drive.mjs --trial <slug>"      # BANDA_TRIALS as the trial was started with
$D click 'role=button[name="Settings"]'
$D click 'role=button[name="Machines"]'
$D fill 'role=textbox[name="Address of the machine to add"]' "$LINK"
$D click 'role=button[name="Connect"]'
```

On devbox, run them through `ssh devbox 'cd <worktree> && …'`.

## 5. They see each other

- The device's `hosts.toml` (`<trial>/config/hosts.toml`) has the
  machine, by the name its door says, with `relay` and no `ssh`.
- The device's Machines row says `live · via relay`, and the bar's
  machines pill names it.
- The machine's `banda devices list` names the device.
- A Task on the machine, opened from the device's window, answers a
  turn: with the fake agent, `You said: …`.

## 6. Stop it all

```sh
scripts/try.sh --stop <slug>                               # each trial, with the BANDA_TRIALS it was started with; from a Copy, in its folder with no slug
ssh devbox 'cd <worktree> && scripts/try.sh --stop <slug>'
ssh devbox 'cd <worktree> && scripts/test-relay.sh stop'
git worktree remove <worktree>                             # each, once its PR merged
```

`--forget` in place of `--stop` drops a trial's keys, Projects and
network too.

## Known pits

- **The relay refuses the device.** With `--list`, Connect says
  "… refuses this device: its key is not in the relay's list (not
  authorized)" and shows the device's key in hex.
  `scripts/test-relay.sh allow <hex>`, then a new invitation, then
  Connect.
- **Right after the relay restarts** (each `allow` and `deny` restarts
  it, as iroh-relay reads its list only at start), the machine takes up
  to some 20 s to come back to it, and a Connect in that time says
  "Nothing answers" (#2811). Connect again.
- **A spent invitation.** Each lets in one device within five minutes:
  ask for a new one at each try.
- **A relay is there already.** Another session's test relay may hold
  port 43340: `test-relay.sh start` then says its log names an address
  in use. Start your own beside it, with a folder and port of your own:
  `BANDA_TEST_RELAY=~/.local/state/banda-test-relay-<slug>
  BANDA_TEST_RELAY_ADDRESS=<tailnet ip>:<port> scripts/test-relay.sh start`,
  and stop it with the same two.
- **One relay for both.** With `serve-door` off on both, the two
  machines meet by their host keys through the relay, each from its own:
  set the same `relay` in both machine.toml, or the log made after the
  join stays where it was made. A Banda older than #2828 does not meet
  so at all: there, serve the machine's door before the join
  (`serve-door true`, port 9443 for a trial).
- **One machine joins the other's network.** Connect in a window makes
  the window's machine take the added one into its own network. For the
  other way round, carry the three steps by hand, as
  `client/desktop/e2e/hosts.spec.ts` does: `network.admit` on the
  machine whose network it is, `network.join` on the one that joins,
  then `network.take` on the first.
- **As an Agent, by hand.** The trial's `banda` drops `BANDA_TOKEN` and
  `BANDA_ENGINE`, so a call through it is the console's, the owner's,
  whatever pass you give it. To call as an Agent, run the trial's
  `bin/banda` with the trial's folders and the Agent's pass: the
  Harness process's from `/proc/<pid>/environ`, or a Task's session
  pass from `FAKE_AGENT_SHELLS`. That file holds only the last session
  opened, and the title's run writes over it a second later: copy it as
  the turn starts.
- **Two trials on one machine** work the same way, with two worktrees;
  the relay may then listen on `127.0.0.1` (`BANDA_TEST_RELAY_ADDRESS`).
- **A browser tab on the machine** needs Banda's browser set up there.
  On devbox the system keeps Chromium's sandbox from it, and the setup
  asks for a password a trial has no screen to show: put the machine
  whose tabs are tried on arc, and the window on devbox.
- **An Agent's tool calls by hand.** The fake agent keeps the MCP
  config its Task was given only where its Harness says where:
  `env = { FAKE_AGENT_MCP = "<trial>/mcp.json" }` in the trial's
  `config/harnesses.toml`, before the Task starts.
- **devbox** runs the window only with `~/.cache/banda-dev-libs/env.sh`
  sourced, and `BANDA_FENCE_TESTS=skip`; never with the system's
  Chromium. Stop only your own trials and relay.
