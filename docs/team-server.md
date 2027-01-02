# Banda on a team's server

How a team puts Banda on a server of its own: a Linux machine with no
screen whose Agents work day and night, and that the team's members
reach from their own devices. It is a machine with members, each with a
role ([ADR 0179](adr/0179-a-machine-has-members-and-a-role-says-what-each-may-do.md)):
up to ten people, admins and members.

This guide covers a server the team administers without a Banda
account. [Organization access](adr/0240-an-organization-assigns-access-and-the-server-enforces-it.md)
is a separate design for later. The Harness accounts in step 6 are
for the Agents.

From a clean machine to a first member, in seven steps. Run every
command but the two `sudo` ones as the team's user.

## What it needs

- **Linux with systemd**, x86_64 or arm64. No desktop, display, D-Bus
  session or keyring: the engine runs without them, which `ci`'s server
  test proves on each change ([below](#what-is-proven-and-what-is-not)).
- **`curl` or `wget`, and `git`**, from the system's packages. Banda does
  not install Git without root.
- **A road for the members' devices**: Tailscale on the server, or a relay
  ([step 4](#4-a-road-for-the-members)).
- **A Claude or Codex account** for the Agents there
  ([step 6](#6-the-agents)).

## 1. A user of the team's own

The team's machine is nobody's Person: Banda runs as an OS user that is
the team's (ADR 0179, decision 6). That user is the machine's first
Person, its admin for good (decision 22).

```sh
sudo useradd -m team
```

From here on, work as that user in a shell that reaches its user
manager, which step 3 makes the service with. Any one of these does:

- ssh: `ssh team@server`;
- `sudo machinectl shell team@`, where `machinectl` is there: it comes
  in the package `systemd-container` on Debian, Ubuntu and Fedora, and
  Arch has it in `systemd`;
- with no package, once the user's manager runs (`sudo loginctl
  enable-linger team`, the first line of [step 3](#3-as-a-service)):

  ```sh
  sudo -H -u team env XDG_RUNTIME_DIR=/run/user/$(id -u team) DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/$(id -u team)/bus sh
  ```

A bare `sudo -u team` or `su` gives no user manager, so step 3 cannot
make a service from such a shell.

## 2. Install

```sh
curl -fsSL https://github.com/0x1oceanlabs/banda/releases/latest/download/install.sh | sh -s -- --channel stable
```

It takes the Stable that is out, checks its sha512, and puts the engine
in `~/.local/share/banda/engine/<version>/`, with no root. Its last line
says `installed <version> <path>`. From then on the engine updates
itself ([step 7](#7-updates)), and keeps the two newest copies, so a link
to one copy breaks at the second update. To have `banda` at hand, a
script that runs the newest copy:

```sh
mkdir -p ~/.local/bin && printf '%s\n' '#!/bin/sh' 'exec "$(ls -d ~/.local/share/banda/engine/*/ | sort -V | tail -n 1)banda" "$@"' > ~/.local/bin/banda && chmod +x ~/.local/bin/banda
```

Where `~/.local/bin` is not on `PATH`, call it by its path.

## 3. As a service

```sh
sudo loginctl enable-linger team
```

Then, as the team's user:

```sh
banda start
```

Banda's engine is then a systemd user unit, `banda-engine`, enabled while
"Start Banda at login" is on (`machine.toml`'s `start-at-login`, on by
default). With linger, it starts as the machine boots, before anyone logs
in, and again after a crash; after an update it starts the new copy.
`systemctl --user is-enabled banda-engine` says `enabled`, and
`banda status` says `"running":true`, its version and its host key.

## 4. A road for the members

Name the machine first: the members see it by this name.

```sh
banda settings set machine.toml name team-server
```

Then serve its door by one of two roads:

- **Tailscale**, with the server on the team's tailnet:
  `sudo tailscale set --operator=team` once, then
  `banda settings set machine.toml serve-door true`. Banda runs
  `tailscale serve` for it, on 443, and the door is
  `https://<server>.<tailnet>.ts.net`. The tailnet needs HTTPS on.
- **A relay**: `banda settings set machine.toml relay <address>`, and
  the machine is dialled by its host key. relay.banda.so lets in only the
  keys on its list ([hosts](hosts.md)). A team may run its own:
  [`infra/relay`](../infra/relay/README.md).

`engine.log` in `~/.local/state/banda/logs/` says
`the door is served by the host key` once the relay has it.

## 5. The first admin

At the server's console, an invitation for the first admin, by their name:

```sh
banda call network.invite '{"role":"admin","name":"Lena"}'
banda call network.invitation '{"id":"<the id it printed>"}'
```

The first prints the invitation's id, never its secret, as the command's
receipt keeps what it answers; the second prints a link for each road
the door is served on. Each link lets in
one device within five minutes. On their own device, in Banda: Settings
→ Machines → Add a machine, paste the link, Connect. The machine's row
says `live · you are admin`. From then on, admins invite the others from
their window: Settings → Machines, the machine's row opened, Invite a
member, with the role each gets; a member adds a device of their own by an invitation for
themselves (decision 15).

## 6. The Agents

```sh
banda harness setup claude
```

Or `codex`. It installs the Harness's CLI for the team's user, and its
last step prints the link to sign in with in a browser; the code it then
shows goes on the same terminal. This sets up the machine’s account.
A member can also connect their own account. For a new Task, Banda
tries the member’s enabled accounts first and can fall back to the
machine’s account. Check which account the Task uses before sending
work. Separate provider sign-ins still share the same OS user.
See [how account selection works](../platform/harnesses/README.md).

## 7. Updates

The engine looks at the Stable channel and takes each new Stable itself.
It restarts on it once no Agent works there and no key reached a
terminal for ten minutes; its terminals are handed over to the new
engine, their shells running on. `machine.toml`'s `updates` says how:
`when-idle` (the default), `ask` (it waits for `banda update --now`) or
`off`. `banda update --check` says what runs and what is newest.

## Backups

Banda does not back itself up yet: a backup that moves a machine whole is
[#2949](https://github.com/0x1oceanlabs/banda/issues/2949). Until then, back
up the team user's home with the engine stopped (`banda stop`), and the
Projects' folders that are outside it.

## What is proven, and what is not

- **On each change**, `ci`'s server test (`ci/server.sh`) starts
  `banda serve` in a plain Ubuntu container with no D-Bus, display,
  keyring or systemd, as a user with no login, and has the fake agent
  answer a Turn there ([ci](../ci/README.md#the-server-test)).
- **By hand, 2026-12-11**, steps 2, 4, 5 and 7 on a clean Arch container:
  the Stable that was out, 2680, served at a relay, and a window joined it
  as its first admin. Step 6 ran up to its sign-in.
- **Not tried**: step 3 on a real server. linger and the unit at boot
  need the system's D-Bus and a user manager, which a rootless container
  lacks. Banda's part of it is the unit every Linux machine of Banda runs.
