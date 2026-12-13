/**
 * What main runs over ssh: the arguments of each ssh it starts (a
 * command there, a terminal, the forward), the commands it runs there
 * through `sh`, and how it reads what ssh prints, line by line. Plain
 * text and nothing run: `routes.ts` runs them.
 */

import { Stream } from "effect"
import { channel, CHANNELS } from "./channel"
import { ORIGIN } from "./key"
import type { Entry } from "./routes"

/** What every ssh is given: no terminal, no agent, no X11, no tunnel, no
 * command of the config's own, no connection shared with another ssh, no
 * question asked, the log level that shows Tailscale's sign-in link, and
 * a machine that does not answer in 10 s given up, so one asleep shows
 * away soon (#824). */
const PLAIN_SSH = [
  "-T",
  "-a",
  "-x",
  "-o",
  "BatchMode=yes",
  "-o",
  "RemoteCommand=none",
  "-o",
  "Tunnel=no",
  "-o",
  "LogLevel=INFO",
  "-o",
  "ForwardAgent=no",
  "-o",
  "ForwardX11=no",
  "-o",
  "ConnectTimeout=10",
  "-o",
  "ControlPath=none",
  "-o",
  "ControlMaster=no",
]

/** What an ssh that may wait for Tailscale's sign-in is given, the
 * one that asks or starts, Test's and Stop Banda's: it asks the machine every 15 s
 * whether it is there, which keeps the link open through a router, and
 * gives up after about 12 minutes of silence. Before it is in, ssh waits
 * that long for each answer too (OpenSSH), and Tailscale SSH says nothing
 * while the Person signs in, so it is longer than they are given
 * (`TIMES.signin`): the window's own waits say when it is late, and the
 * forward when a live link is gone. */
const PATIENT = ["-o", "ServerAliveInterval=15", "-o", "ServerAliveCountMax=48"]

/** What the forward is given: it asks every 5 s and gives up after 3
 * asks with no answer, so a machine asleep while live shows away in
 * about 20 s, not 45 (#824). Before it is in, it waits 15 s for each
 * answer, which is enough: it starts once ssh was in, past any
 * sign-in. */
const QUICK = ["-o", "ServerAliveInterval=5", "-o", "ServerAliveCountMax=3"]

/** What a shell exits with when it finds no program to run. */
export const NOT_FOUND = 127
/** What `banda` exits with when it could not do its part (engine/src/
 * main.rs): `banda start` where it could start no engine, as on a Mac
 * with nobody logged in at its screen. The window tries again as after
 * any end. */
export const BROKEN = 2

/** This build's names, which are looked for there: its program
 * on PATH and its data folder (`banda-dev`), and its app (`Banda Dev`). */
type Own = { readonly folder: string; readonly name: string }

/** The session's runtime folder, when ssh set none, so systemd's user
 * manager answers there. */
const RUNTIME = `env XDG_RUNTIME_DIR="\${XDG_RUNTIME_DIR:-/run/user/$(id -u)}"`

/** What runs `banda` there through `sh`, whatever the login shell is:
 * the lines `run` makes of the `banda` it is given. `banda` is plain
 * (`BANDA`), so it goes in as it is, and `~/` is home there. With no
 * `banda`, it runs the first of this build's own it finds: on PATH, the
 * newest copy the window there keeps in its data folder (program.ts,
 * channel.ts), as that machine's `uname` says where that is, or macOS's
 * app; with none, it says which other Banda is there (`others`) and
 * exits 127. `own`'s names are channel.ts's, in letters, digits, spaces
 * and -. */
const throughSh = (
  banda: string | undefined,
  own: Own,
  run: (banda: string) => string[]
) => {
  const lines =
    banda !== undefined
      ? run(banda)
      : [
          `case $(uname) in Darwin) d="$HOME/Library/Application Support" ;; *) d="\${XDG_DATA_HOME:-$HOME/.local/share}" ;; esac`,
          `b=$(command -v ${own.folder}) || b=$(ls -1d "$d"/${own.folder}/engine/*/banda 2>/dev/null | sort -V | tail -n 1)`,
          `[ -x "$b" ] || b="/Applications/${own.name}.app/Contents/Resources/banda"`,
          `[ -x "$b" ] || { echo "no ${own.name} here" >&2; ${others(own)}exit ${NOT_FOUND}; }`,
          ...run(`"$b"`),
        ]
  return `sh -c '${lines.join("; ")}'`
}

/** What says, where none of `own` was found there, each other Banda that
 * is: its name and where, for the Person to name in `banda` if that is
 * the one they mean. None is run in its place: each Banda keeps its own
 * engine and Projects (ADR 0141), so which one a host means is the
 * Person's to say. */
const others = (own: Own) =>
  Object.values(CHANNELS)
    .filter((other) => other.folder !== own.folder)
    .map(
      ({ folder, name }) =>
        `o=$(command -v ${folder}) || o=$(ls -1d "$d"/${folder}/engine/*/banda 2>/dev/null | sort -V | tail -n 1); [ -x "$o" ] && echo "${name} is there: $o" >&2; `
    )
    .join("")

/** What starts that machine's engine (`throughSh`): `banda start`, which
 * starts it as that machine's service when none answers, never as a
 * child of the link, and says how it runs, as `banda status` does. */
export const startCommand = (banda: string | undefined, own: Own = channel) =>
  throughSh(banda, own, (b) => [`exec ${RUNTIME} BANDA_OVER_SSH=1 ${b} start`])

/** What asks that machine how its engine runs (`throughSh`): `banda
 * status`, which starts nothing. */
export const statusCommand = (banda: string | undefined, own: Own = channel) =>
  throughSh(banda, own, (b) => [`exec ${RUNTIME} ${b} status`])

/** What pairs this device there (`throughSh`), by its ssh login, which
 * gives what the login already gives (ADR 0124, decision 6): `banda
 * devices add`, with this device's `key` and `name`, from the origin of
 * Banda's page. The same device each time. `name` goes in double quotes
 * inside `sh -c '…'`, so it keeps only what needs no escape there. */
export const pairCommand = (
  banda: string | undefined,
  key: string,
  name: string,
  own: Own = channel
) =>
  throughSh(banda, own, (b) => [
    `exec ${RUNTIME} ${b} devices add --key ${key} --name "${nameThere(name)}" --kind desktop --origin ${ORIGIN}`,
  ])

/** What asks a machine where its door is served (`throughSh`): `banda
 * devices list`, whose `doors` are its tailnet addresses, as `tailscale
 * serve` there says them. */
export const doorsCommand = (banda: string | undefined, own: Own = channel) =>
  throughSh(banda, own, (b) => [`exec ${RUNTIME} ${b} devices list`])

/** `name` as a command there carries it: letters, digits, spaces and
 * `.`, `_`, `-`; "This device" when nothing is left. */
const nameThere = (name: string) =>
  name
    .replace(/[^\p{L}\p{N} ._-]/gu, "")
    .trim()
    .slice(0, 64) || "This device"

/** What Test runs there (`throughSh`): what the machine is, its banda's
 * version, and `banda status`, which starts nothing. */
export const probeCommand = (banda: string | undefined, own: Own = channel) =>
  throughSh(banda, own, (b) => [
    "uname -s",
    `${b} --version && exec ${RUNTIME} ${b} status`,
  ])

/** What Install runs there: `install.sh`, this build's own copy, through
 * `sh` whatever the login shell is, with `args` (ADR 0119, decision 8).
 * The script goes in the command itself, in base64, which every shell
 * takes as it is, fish's quotes too; so ssh needs no stdin. `args` are a
 * version and flags: letters, digits and `.+_-`. */
export const installCommand = (script: string, args: readonly string[]) =>
  [
    `echo ${Buffer.from(script).toString("base64")}`,
    "base64 -d",
    ["sh -s --", ...args.map((arg) => arg.replace(/[^\w.+-]/g, ""))].join(" "),
  ].join(" | ")

/** Whose engine `install.sh` puts there, first of its arguments: this
 * app's own, so a Banda puts Banda's and never Banda Dev's, which is what
 * the script takes when none is said (scripts/install.sh). A checkout's
 * build has no engine of its own to install, and says Banda Dev's as
 * before. */
export const installFor = (own: Own = channel) => [
  "--channel",
  own.folder === CHANNELS.stable.folder ? "stable" : "dev",
]

/** What `install.sh` said, line by line, each line's first word what it
 * is (scripts/install.sh): the machine, and once it is in place, its
 * version and folder. */
export function installedIn(lines: readonly string[]): {
  machine?: { os: string; arch: string; system: string }
  installed?: { version: string; path: string }
} {
  const said: ReturnType<typeof installedIn> = {}
  for (const line of lines) {
    const [word, ...rest] = line.split(" ")
    if (word === "machine" && rest.length >= 2) {
      const [os, arch, ...system] = rest
      said.machine = { os: os!, arch: arch!, system: system.join(" ") }
    }
    if ((word === "installed" || word === "present") && rest.length >= 2)
      said.installed = { version: rest[0]!, path: rest.slice(1).join(" ") }
  }
  return said
}

/** Why `install.sh` failed, from its last `failed <why>` line. */
export const failedIn = (errors: readonly string[]) =>
  errors
    .findLast((line) => line.startsWith("failed "))
    ?.slice("failed ".length)
    .trim()

/** What Stop Banda runs there (`throughSh`): its own `banda stop`, which
 * refuses while Agents work, unless `force`. */
export const stopCommand = (
  banda: string | undefined,
  force: boolean,
  own: Own = channel
) =>
  throughSh(banda, own, (b) => [
    `exec ${RUNTIME} ${b} stop${force ? " --force" : ""}`,
  ])

/** The arguments of an ssh that runs `remote` on `host`, patient for a
 * sign-in (`PATIENT`): no forward of the config's either. */
export const commandArgs = (host: Entry, remote: string) => [
  ...PLAIN_SSH,
  ...PATIENT,
  "-o",
  "ClearAllForwardings=yes",
  "--",
  host.ssh,
  remote,
]

/** The arguments of the ssh that asks `host` how its engine runs, or
 * with `start` starts it. */
export const askArgs = (host: Entry, start = false) =>
  commandArgs(
    host,
    start ? startCommand(host.banda) : statusCommand(host.banda)
  )

/** A terminal's arguments: `remote` run at `ssh` on a terminal there,
 * with every option Banda's own ssh has but `-T` and BatchMode, so ssh
 * may ask what it needs, as a passphrase, and the program there has a
 * terminal: "Sign in to Claude on <name>" runs `claude` so (ADR 0119,
 * decision 8). */
export const terminalArgs = (ssh: string, remote: string) => [
  "-t",
  ...PLAIN_SSH.filter(
    (arg, at, all) =>
      arg !== "-T" && arg !== "BatchMode=yes" && all[at + 1] !== "BatchMode=yes"
  ),
  ...PATIENT,
  "-o",
  "ClearAllForwardings=yes",
  "--",
  ssh,
  remote,
]

/** The forward's arguments: this machine's loopback port `from` to port
 * `to` on that machine's loopback, and nothing else. It ends when it
 * cannot listen, and soon on a link gone silent (`QUICK`). */
export const forwardArgs = (host: Entry, from: number, to: number) => [
  "-N",
  ...PLAIN_SSH,
  ...QUICK,
  "-o",
  "ExitOnForwardFailure=yes",
  "-L",
  `127.0.0.1:${from}:127.0.0.1:${to}`,
  "--",
  host.ssh,
]

/** The forwards `ssh -G` says the config gives a host. Banda's own ssh drops
 * them (`ClearAllForwardings`), but that would drop the forward's own
 * too, so a host with any is refused. */
export const forwardsIn = (said: string) =>
  said
    .split("\n")
    .map((line) => line.trim().split(/\s+/)[0]?.toLowerCase() ?? "")
    .filter((key) =>
      ["localforward", "remoteforward", "dynamicforward"].includes(key)
    )

/** Why `host`, whose config `ssh -G` said, is refused for its forwards;
 * none when it has none. */
export const forwardsWhy = (host: Entry, said: string) => {
  const forwards = [...new Set(forwardsIn(said))]
  return forwards.length > 0
    ? `ssh's config forwards ports for ${host.ssh} (${forwards.join(", ")}), which Banda would have to drop with its own`
    : undefined
}

/** A line ssh printed as the forward could not listen on this machine's
 * port: another program holds it. */
export const NO_LISTEN =
  /^bind \[127\.0\.0\.1\]:\d+: |cannot listen to port: \d+$/

/** Tailscale's sign-in link in a line ssh printed, as Tailscale SSH's
 * check mode prints it and waits; no other link, nor one inside another. */
export function signInOf(line: string): string | undefined {
  const found =
    /(?<!\S)https:\/\/login\.tailscale\.com\/[A-Za-z0-9._~/?=&%+-]*/.exec(
      line
    )?.[0]
  if (!found || found.length > 300) return undefined
  const url = URL.parse(found)
  return url?.protocol === "https:" &&
    url.host === "login.tailscale.com" &&
    !url.username &&
    !url.password
    ? found
    : undefined
}

/** How many bytes of a line from ssh are read; the rest of a longer line
 * is dropped, so the other machine cannot make the window keep a line
 * with no end. */
const LINE_BYTES = 4096

/** `bytes` line by line, each cut at `most` bytes, as `Stream.splitLines`
 * would split them with no end to a line. */
export const linesOf = <E, R>(
  bytes: Stream.Stream<Uint8Array, E, R>,
  most = LINE_BYTES
) => {
  const decoder = new TextDecoder()
  const text = (parts: Uint8Array[]) =>
    decoder.decode(Buffer.concat(parts)).replace(/\r$/, "")
  return bytes.pipe(
    Stream.mapAccum(
      () => ({ parts: [] as Uint8Array[], size: 0 }),
      (line, chunk) => {
        const said: string[] = []
        let from = 0
        while (from <= chunk.length) {
          const end = chunk.indexOf(10, from)
          const piece = chunk.subarray(from, end < 0 ? chunk.length : end)
          const room = most - line.size
          if (room > 0 && piece.length > 0) {
            // A copy: a view keeps its whole chunk, so many short pieces
            // of long chunks would hold far more than `most` bytes.
            line.parts.push(new Uint8Array(piece.subarray(0, room)))
            line.size += Math.min(room, piece.length)
          }
          if (end < 0) break
          said.push(text(line.parts))
          line.parts = []
          line.size = 0
          from = end + 1
        }
        return [line, said] as const
      },
      { onHalt: (line) => (line.size > 0 ? [text(line.parts)] : []) }
    )
  )
}

/** A line from the other machine as the log takes it: no control
 * characters, cut short. */
export const plain = (line: string) =>
  line
    .replace(/[\p{Cc}\p{Cf}]/gu, " ")
    .trim()
    .slice(0, 300)
