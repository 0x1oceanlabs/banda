# Other machines

Banda can reach the engine of another machine you reach over ssh, such as
a devbox, beside this one's (ADR 0081, decision 4: the `ssh` route). The
sidebar shows its Projects and Threads under its name, below this
machine's, and its state in words while it is not live. Away or stopped,
its rows stay as they were, dim, each with its own words, its timers
standing, and its label says once what they are as of: "away · as of
14:02", "stopped · as of 13:51". Its row, the bar's counts, a toast,
`Alt+U` and the Banda menu open its Thread on its engine: you read it
and write to it there, as to one of this machine's.
A toast for its Thread names it after the title, and its Allow, Reject and
Try again go to its engine too. While it is not live, they, the Thread
menu's rename, Later, wake, mark and archive, and what its Thread sends,
as Stop, an answer, Implement, Try again, Fork, Edit or a new model or
mode, say so at once in a toast, in the words of its pill and the act's
("arc is away: Stop was not sent."), and send nothing to run later. One
on its way as it goes says so too ("arc went away; Stop may have gone
through."), and is not sent again once it is back. Words the Banda menu
starts a new Thread on it with are refused the same way, and wait in
that Thread's composer for you to send.

A message to a started Thread waits for its machine (ADR 0105). While
that machine is away, stopped, on another build or connecting, Send reads
"Send when back", its tooltip says until when ("Sends once arc is back,
until 14:42 ↵"), and Enter does the same. In the new window the empty
message box says it instead: "arc is away. Yours goes when it is back.",
or "Connecting to arc. Your message waits for it." The message waits at the
end of the Thread, dim, as "Waits for arc · until 14:42", with Edit and
Cancel, and the pill counts it: "arc is away · 2 min · 1 waiting". It
waits 10 minutes from when you pressed Send: "until 14:42", or a right
click on the message, opens Keep for, which keeps it 10 min, 1 hour, 1
day or 7 days from then. Once the machine is live again it goes once, by
the ID it was given as it was queued, and nothing says so. Past its time
it is not sent: its words and images go back into the draft, above
anything new there, and a toast says so ("Not sent: arc was still away
at 14:42."). One on its way as the machine goes again may have gone
through ("arc went away; your message may have gone through.").

What waits is this device's, kept in its storage per machine for its
time, so it is still there after the window starts again: the row, and
what the Pane needs before arc answers, the Thread's title, its Project,
its Harness's name and the skills its composer offers; the pill then
says "arc is away · 1 waiting", with no minutes, as the window does not
know since when. One past its time while the window was closed comes
back into the draft as it starts, with the toast, and is kept until it
is; one whose machine is live goes at once. It is one queue for every
window on the device: a message sent from a Pane in a window of its own
counts in the main window's pill, and stays as that window closes. The
main window alone sends it, and gives it back to the window that shows
its Thread. A draft is kept the same way, a new Thread's too, whatever
its machine does (#838).

A machine whose link looks up but which answers nothing, as one asleep
before ssh notices or an engine that hangs, is away too (ADR 0082,
decision 11): the window pings its engine every 15 s, and two pings in a
row that hear nothing make it away, as does a connection its engine
never opens; an act after 5 s of quiet asks it first, and with no answer
in 3 s it is away and the act says so at once. Its label's tooltip says
"arc has not answered since 14:02", and its pill and its rows count from
then. Anything it says brings it back, and what it wrote meanwhile shows.
What would reach this machine's files waits for a later step: other
Panes for its Projects say "Not on <name> yet"; in its replies a path or
an image opens nothing, a code block has no Run, and a Visual shows only
its title.

## Moving a Thread to another machine

A Thread moves from two places. "Move to Project" on its card in the
sidebar lists this machine's other Projects, then each other machine's
under its name; "Move to Project…" in the Thread menu, a click on its
title in its Pane, opens Move Thread, which lists the Projects of every
machine this window reaches, the Thread's own machine first. A machine
that is away shows its name and no Projects. A Project of the Thread's
own machine takes it at once. One on another machine opens Move Thread
with it picked, which first says what goes (ADR 0116):

- **The Thread, whole**: its conversation, images and Visuals, its marks
  and its Later. Claude Code and Codex go on there in the same session:
  Codex's journal goes into its home on the other machine, and keeps its
  reasoning where both are signed in to one account. Another Harness,
  whose session stays on the old machine, starts one there and is handed
  the Thread's history.
- **The folder's work**, when both folders are the same git
  repository: the branch, its
  commits that were never pushed and the files changed and not
  committed, as a git snapshot, with no push. The other folder comes out
  on the same branch at the same commit, the changes not committed.
  Ignored files stay, as `.env` and `node_modules`.
- Where a folder is no git repository, or the other has none of the
  branch's commits, the Thread moves alone, and the dialog says the code
  stays.
- A folder there with changes that are not committed is not touched:
  the Thread arrives in a Copy of it, with the work
  ([ADR 0145](adr/0145-a-task-works-in-its-projects-folder-or-in-a-copy-of-its-own.md)).
  So does a Thread that worked in a Copy, and one that arrives in a
  Project whose Tasks start in Copies. The Copy it left is removed once
  it arrived with its work.
- A Thread in a Copy moves to another machine, and to no other Project
  of its own.

The box under it takes a message for the Agent on the other machine. It
is sent once the Thread arrived, so the work goes on there. A Thread at
work moves when its turn ends, and "Stop and move now" stops the turn,
as Stop does, to move it at once.

The Thread's engine carries it, not the window (ADR 0125): once asked,
you may close Banda on every device. The Thread says how far
its move is in a line over its message box, in every window and on the
phone, with Cancel while nothing changed on the other machine yet. Once
that machine unpacks, it goes through; then the Thread's Pane shows it
where it went, and its line says where it came from, and what an Agent
had left listening on the machine it left: servers do not move, and its
Agent starts what it needs. A move that could
not go on says why in the Thread, which stays where it was.

The other machine lets the Thread's machine in for this one move, into
that one Project, a day at most: its Settings → Devices list it under
"Expected, to bring a Task", with Remove. The Thread's machine reaches
the other at its door on your tailnet, or by its own ssh, where its own
`hosts.toml` names that machine. Both must run a Banda that keeps a
Thread the same way; one that does not says which to update. A machine
with none of the Thread's Harness refuses it.

## hosts.toml

`hosts.toml` sits in Banda's config folder, beside `agents.toml`: for
Banda Dev, `~/.config/banda-dev/` on Linux,
`~/Library/Application Support/banda-dev/` on macOS and
`%LOCALAPPDATA%\banda-dev\config\` on Windows.

```toml
[[hosts]]
name = "devbox"                   # lowercase letters, digits and -; not local or this
ssh = "devbox"                    # what you give ssh: a Host of ~/.ssh/config, or user@machine
banda = "~/.local/bin/banda-dev"  # optional; else this build's own, found there
```

A machine's door is served on the tailnet by its own switch, Settings →
Machines → "Reach this machine from your other devices", `serve-door` in
its `machine.toml` (ADR 0152, decision 4): Banda runs `tailscale serve`
for it, on 443 for Banda and 8443 for Banda Dev, and says where, or why
not, as that Linux needs you as Tailscale's operator (`sudo tailscale
set --operator=$USER`, once) or the tailnet has HTTPS off.

A machine may be joined at its door instead, with no ssh at all (ADR
0152): its entry has `door`, an `https` address with no path, in place of
`ssh`, or beside it.

```toml
[[hosts]]
name = "harbor"
door = "https://harbor.tail1234.ts.net"
```

A machine paired with already, by ssh or at its door, may be reached
through a relay by its host key, where its door on the tailnet does
not answer (ADR 0177, decision 4): its entry has `relay`, the relay's
`http` or `https` address with no path. A machine joined at its door
needs none written: once it is in, this machine's engine keeps the
relay its `machine.toml` names (`network.shown`) in its record of the
machine, and reaches it there when the tailnet is off.

```toml
[[hosts]]
name = "arc"
ssh = "arc"
relay = "https://relay.banda.so"
```

Banda tries it where it tries the door on the tailnet, and after it:
for a machine with ssh, on each go after the first of a run, which is by
ssh and says its build anew; for one joined at its door, on each. This
machine's engine dials the host key the machine proved there, by this
device's key, which main hands it in memory, and carries a port of the
loopback to that door (`network.dial`); the row says `via relay`. A
route that refuses never takes the others down: a relay that refuses
this device leaves ssh to go on, and the machine shows refused only when
no other route reaches it, at once for a machine with no ssh, in words
that say why: "relay.banda.so refuses this device: its key is not in
the relay's list (not authorized)"; it is asked again after ten
minutes, or when you ask. A refusal that comes only after the dial
answered, as from a slow relay, is told at the next go. A machine the
relay lets this device reach but that is not there shows as away after
fifteen seconds. Live through its relay, its door on the tailnet, where this
device keeps one, is asked every few seconds, and the window moves
there as soon as it answers: main's go, and the page's connection to
that engine (`Engine.anew`). Live on the tailnet, a door that goes
silent moves the window back to its relay, dialled anew, where it has
one, with no time away. A go that reaches the relay dials it anew:
a connection that stopped carrying without closing is not waited out.
While ssh is not in yet, its door on the tailnet and its relay are asked
again every few seconds, and the first road that answers is taken: an
ssh that hangs holds no other road. A machine joined at its door is
asked again after ten seconds at most.

In Add a machine, an address that starts with `https://` is a door:
Banda reads the one line that door says of itself, its machine's name
and host key, and this window asks there to be let in. It shows a code,
which you allow on that machine (`banda devices allow <code>`) or on a
device it already lets in. A link that is an invitation, as `banda
call network.invitation` reads it there by the id `banda devices invite`
prints, lets this window in with no one asked,
and the door must prove the host key the link names. This machine's
engine then keeps it for this window (`network.hand`; ADR 0164,
decision 8), and the window reaches it at its door, with no row in this
file: live while its door answers, away while it does not. What only
ssh does is not offered for it, and its row says so: Test connection,
Start and Stop Banda, Install and its ports on this device. Its Address
row takes an ssh address, which adds them, in a row of this file by its
door. Its build shows once its own engine has said it. Removed, it is
let go of on this machine's engine too (`network.unhand`); a machine of
your network, which every window of yours shows while it is one, is
removed from the network.

The invitation flow here uses the existing relay (ADR 0214).
[Managed relay access](adr/0239-a-managed-relay-grant-only-carries-traffic.md)
will also require the visitor's Banda account.

An invitation of a machine whose `machine.toml` names a `relay` has a
link at that relay before those at its doors on the tailnet,
`https://relay.banda.so/#<host key>.<secret>` (ADR 0177, decision 5):
the Invite dialog shows it alone and says to paste it in Add a machine,
as a browser opens nothing there yet. Until it does (slice 5), its QR
carries the machine's door on the tailnet where it serves one, for a
phone there; with no such door, the relay's link. Where the relay lacks
the invitation's pass, as a member's, the door's link comes first and is
the one shown (#5168); with no door, the dialog warns that the link lets
no new device in, and names the switch that serves one (#5174). The relay's pasted there, this
machine's engine dials the key the link names at that relay
(`network.dial`), Banda reads the door's line through the port it
answers, and this window asks there as at any door: the relay carries
the asking, and its secret, inside the connection to that key, and
reads none of it. A door that says another key than the link's is
refused, and so is a link the relay refuses this device for, in the
relay's words, with this device's key in the hex the relay's list
takes, to copy: once it is on the list, a new invitation is asked for.
Banda's relay keeps no such list by hand: refused there, the window says
what to do and shows no key.
An invitation of a machine that is listed already renews its pairing in
its row, which keeps its name, its roads and its ssh settings, where the
machine is away or refuses this device; that of one live, or stopped
from here, is refused, and is not used (#5166).
The machine is then handed to this device on this machine's engine,
which keeps its pairing, and written with that `relay` alone, by the
name its door says, and reached through it. Once it is in, the engine
asks it for its door on the tailnet (`network.shown`) and keeps it in
its record, as it keeps an ssh host's: each go tries it before the
relay, and `hosts.toml` stays as it was. A window before 4c-2b of
#3045 kept pairings in `host-doors.json`; Banda moves them to the
engine once, as it starts, and writes that file no more.

With no `banda`, Banda looks there for this app's own, in this order,
written here as Banda Dev's (Banda's are `banda` and `Banda.app`):
`banda-dev` on the PATH ssh gives, which seldom has `~/.local/bin`; the
newest copy Banda keeps in its data folder there, as that machine's
`uname` says: `~/.local/share/banda-dev/engine/` on Linux
(`$XDG_DATA_HOME` moves it), `~/Library/Application Support/banda-dev/engine/`
on a Mac; `/Applications/Banda Dev.app` on a Mac.
With none, the host is refused until you set `banda`, the whole path or
one from `~/`. Another app's Banda there is never run in its place, as
each keeps its own engine and Projects: `window.log` names each that is
there and where ("Banda Dev is there: …"), to set as `banda` if that is
the one you mean. `ssh` takes letters, digits and `. _ @ : [ ] / -`.
A host Banda cannot take is left out, and `window.log` says why.

Banda applies the file as it changes, with no restart: a host added is
reached, one taken out has its ssh ended (its Projects stay there), and
one whose `ssh` or `banda` changed is reached again. A file that is not
TOML, as one saved half-written, leaves the hosts as they were.

The window changes the file through Banda's main process, never by
itself: `hostAdd` writes a `[[hosts]]` at its end, its `name` made from
the address when none is given, and `hostRemove` takes one out with the
comment just above it. A machine this machine's engine hands the device
is let go of there by the host key its row showed, whatever name it is
handed under now (#3020). Two machines that say one name are told
apart by a number, `arc` and `arc-2`; each keeps the one it was given,
by its host key, in `host-names.json` in Banda's state on this device
(#5219).
`hostSet` changes a host's `ssh` or `banda` in its own line, its comment
kept; an empty `banda` takes that line out.
`hostAdd` and `hostSet` refuse a machine the file reaches already, at that
address or another: `roma@arc` and `arc` are one machine. A file written
by hand is read the same way: the second such host is left out. Two
names of your ssh config for one machine Banda cannot tell apart before
both answer: both are reached, the window shows the first, and
`window.log` says so once.
Each keeps your other hosts and comments, writes the file whole, and
keeps a change you saved meanwhile. `hostTest` is Test connection, and
Add's Connect: it runs `uname`, `banda --version` and `banda status`
there, which starts nothing, reads the version on `--version`'s first
line and the status on the last line of all, and says the system there and the machine's
own name and icon. Where no Banda is found, it runs this build's
`install.sh` there with `--check`, which takes nothing, and says what
Install would put there. `hostInstall` is Install: `install.sh` there,
its lines told as they come (`hostInstalling`), until
`hostInstallCancel`. `hostStop` is Stop Banda: that machine's own `banda stop`; the
host then shows stopped, and Banda starts nothing there until you start
it, or Banda here starts again, even when the host was away as you
stopped it.
`sshSuggestions` lists the Hosts of `~/.ssh/config`, with no pattern and
none already in the file.

## A machine on a rented server

A machine reached through a relay looks for a direct way too. Both
machines tell each other the addresses they have, and each tries the
other's with small UDP packets, again every minute while the way they
have is slow. Some of those addresses are private: a home network's,
Docker's, a tailnet's. A server at a hosting company sends its tries at
them out of its public network card, where they reach nobody, and some
companies take them for a scan of their network and write to you.

Banda has no setting for this. The server's firewall can hold them back,
and the direct way still works. With nftables, where `eth0` is the card
with the public address:

```
table inet banda_private {
  chain output {
    type filter hook output priority 0; policy accept;
    oifname "eth0" ip daddr { 10.0.0.0/8, 100.64.0.0/10, 172.16.0.0/12, 192.168.0.0/16 } udp dport != { 53, 67, 123 } drop
    oifname "eth0" ip6 daddr fc00::/7 udp dport != { 53, 67, 123 } drop
  }
}
```

The three ports left open are for names, the server's own address and its
clock. Leave the rule out where the server reaches a private network of
yours through the same card, as at some cloud providers: it would cut the
UDP there. A tailnet has a card of its own and is not touched. Keep the
lines where your firewall keeps its rules, so they are there after a
restart.

## What that machine needs

- Banda, where Banda finds it or at the path `banda` names: best the
  same build as this one. An engine there that does not speak this
  window's protocol is refused. On a Linux or macOS machine with none,
  Add → Connect offers **Install Banda on <name>**, which does it: that
  machine downloads this window's version of the engine itself, checks
  it and puts it in its own data folder, no root asked, and from then on
  it updates itself (ADR 0119). By hand, it is the same script:
  `curl -fsSL https://github.com/0x1oceanlabs/banda/releases/download/v<version>/install.sh | sh -s -- <version>`.
- On Linux, its engine as a service that outlives your ssh session:
  `loginctl enable-linger $USER`, once. With "Start Banda at login" on
  there (`machine.toml`'s `start-at-login`, on by default), its unit is
  enabled, so with linger the engine starts as the machine boots, before
  anyone logs in: `systemctl --user is-enabled <folder>-engine` says
  `enabled` once Banda has run there. On a Mac, you logged in at its
  screen; locked is fine (see below).
- Claude Code, or your other Harnesses, signed in there: the Agents run
  there.
- An ssh that gets in with no question: a key, or Tailscale SSH.
- No `LocalForward`, `RemoteForward` or `DynamicForward` for that host in
  your ssh config. Banda refuses such a host, as it would have to drop its
  own forward with them.

## What keeps a machine awake

While an Agent's Turn runs on a machine, in any Project, and for 10
minutes after the last one ends, its engine keeps it from idle sleep, so
the message you send next, from another machine, finds it awake. A Turn
that waits on your Question still runs. That is `awake-while-working` in
the machine's own `machine.toml`, on by default. `awake-plugged-in`, off
by default, keeps it from idle sleep whenever it is on power, Agents or
none, so other machines reach it; a machine with no battery is always on
power (ADR 0097). `awake-until` is your own hand: `"turned-off"` keeps it
from idle sleep until you turn it off, and a time, as
`2026-12-17T18:00:00Z`, until then. Settings → Machines writes it as you
pick Keep awake.

Only idle sleep. The display still dims and sleeps, and your own Sleep,
a low battery and a closed lid still sleep the machine. A MacBook sleeps
as its lid closes, whatever any app holds, unless it runs closed with
power and a display. On Linux, logind's lid settings decide
(`HandleLidSwitch…`, and `LidSwitchIgnoreInhibited`, which is on by
default and passes over Banda's locks). Banda never changes the system's
power settings: it only reads `pmset -g batt`, sets nothing with
`pmset` and edits no `logind.conf`. A machine
that sleeps shows away on the others.

To see the hold: on a Mac, `pmset -g assertions` lists Banda's
`PreventUserIdleSystemSleep`, named "Banda: Agents work", "Banda: Kept
awake by hand" or "Banda: Plugged in"; on Linux, `systemd-inhibit --list` lists Banda's `idle` and
`sleep` locks, with the same why. An engine that lingers with nobody
logged in may be granted only `idle`, and its log says so once. Windows
holds none yet.

The engine also says its battery, and why it is kept awake now, in the
stream `machine.power`: the charge, whether it charges or is on power,
and the time left where the system knows it. It reads the battery each
minute while a window listens, and not at all while none does. A
machine with no battery says none, and Windows says no battery and no
why yet.

Another machine's window shows that battery while the machine is live,
in its row in Settings → Machines and in the card its label opens in
the sidebar, with why it is awake; a machine with no battery shows only
why, as Awake; away, it shows none. While Agents work there and it is on
battery at 20% or less, the window warns once with a toast, and again
only after it was on power: seen so, or back on battery over 25%,
charged while it was out of sight.

## How it connects

This machine's engine goes to a host for its window (ADR 0164, #3380).
The first time, it runs your system's ssh to ask how Banda runs there,
to start its engine when it does not run (on a Mac, while you are logged
in at its screen), and to pair this window. From then on it takes the
first road that answers: that machine's door on the tailnet, its relay,
or, last, an ssh that forwards a port of this machine's loopback to the
door there. No ssh forwards your agent or X11. A host ssh does not reach
is tried again, waiting longer each time, up to a minute. Quitting Banda
ends the road; the engine there runs on.

An engine stopped there as asked stays stopped while Banda runs here:
Banda starts it again when the window asks, or as Banda here starts
again. A refused host, as one with no Banda found or one of another
protocol, is tried again every ten minutes, and at once when the window
asks for it. Each line the other machine prints is
read up to 4 KiB.

With Tailscale SSH in check mode, ssh waits for you to sign in at the link
Tailscale gives (`https://login.tailscale.com/…`); `window.log` has it.
Banda waits up to ten minutes.

## arc sees the Mac

A Mac's engine is a launchd job (ADR 0086, step 7a): it starts as the
Person logs in at the Mac, unless "Start Banda at login" is off there,
and Banda there starts it when it does not run. Banda on another machine
starts it too, over ssh, while the Person is logged in at the Mac's
screen, locked or not (step 7c): the engine runs in that session, with
the Person's sign-ins, as if started there, and takes its PATH from the
login shell. It opens Banda.app there hidden, with no window, so the
Mac's menu bar shows Banda's icon (step 7e). So Banda on another
machine sees the Mac's Projects and Agents, Banda's window open there
or not. With nobody logged in at the Mac's screen, as after a logout,
or while the Mac sleeps, the host shows "away" (its tooltip says which),
and Banda tries again each minute. Quit Banda at the Mac stops its
engine, and the host shows stopped until you start it here, or Banda
here starts again.

Here arc is a Linux machine, and m1pro a Mac on the same tailnet, at
`100.79.149.28`. On the Mac:

1. Banda Dev in `/Applications/Banda Dev.app`, as new as arc's: what
   starts the engine over ssh is the Mac's Banda, not arc's. One from
   before step 7c starts none while Banda is closed there, and the host
   is away; one from before 2026-11-08 starts an engine of its own over
   ssh, which stops as the link drops. Opened once, so its copy of
   `banda` is in place, and Claude Code signed in: the Agents run there.
2. System Settings → General → Sharing → Remote Login: on. Its ⓘ:
   Allow access for only your user, and leave "Allow full disk access
   for remote users" off, as Banda reads only its own folder there.
3. arc's public key in the Mac's `~/.ssh/authorized_keys`. From arc,
   while the Mac still takes a password (`whoami` on the Mac says its
   user):

   ```sh
   ssh-copy-id <the Mac user>@100.79.149.28
   ssh -o BatchMode=yes <the Mac user>@100.79.149.28 true
   ```

   The second gets in with no question and says nothing: the key works.
   Turn passwords off only once it does: with no key that works, no one
   gets in over ssh.

4. Password login off, in a file of its own:

   ```sh
   printf 'PasswordAuthentication no\nKbdInteractiveAuthentication no\n' |
     sudo tee /etc/ssh/sshd_config.d/010-keys-only.conf
   sudo sshd -T | grep -Ei '^(passwordauthentication|kbdinteractiveauthentication) '
   ```

   Both say `no`. sshd takes the first value it reads, and reads that
   folder in name order, so `010-` comes before macOS's own `100-macos.conf`.
   It holds for the next connection. macOS's sshd listens on every
   network the Mac is on, the LAN and a café's Wi-Fi too, not only the
   tailnet: launchd holds port 22 for it, so `ListenAddress` changes
   nothing. With passwords off, only a key you put there gets in.

5. Optional: ssh to the Mac only over Tailscale. One more line in the
   same file:

   ```sh
   echo 'AllowUsers <the Mac user>@100.64.0.0/10' |
     sudo tee -a /etc/ssh/sshd_config.d/010-keys-only.conf
   sudo sshd -T | grep -i '^allowusers '
   ```

   `100.64.0.0/10` holds every tailnet address; arc's own
   (`tailscale ip -4` on arc) lets in arc alone. After it, only that
   user gets in, only from the tailnet: not from the LAN, key or not.
   Then the check of step 3 again, from arc.

On arc:

1. In `~/.ssh/config`:

   ```
   Host m1pro
     HostName 100.79.149.28
     User <the Mac user>
   ```

2. `ssh m1pro true` once by hand: it gets in with no question, and
   takes the Mac's host key if ssh has not seen it yet. Banda's ssh asks
   nothing, so it would refuse a host key it has not seen.
3. In `~/.config/banda-dev/hosts.toml`; Banda reaches it at once:

   ```toml
   [[hosts]]
   name = "m1pro"
   ssh = "m1pro"
   ```

No `banda` is needed: Banda finds the Mac's own, in its Application
Support or its app.
