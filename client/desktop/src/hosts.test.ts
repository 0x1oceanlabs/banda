import { spawnSync } from "node:child_process"
import { createHash } from "node:crypto"
import {
  type AddressInfo,
  createConnection,
  createServer,
  type Server,
} from "node:net"
import {
  existsSync,
  mkdirSync,
  mkdtempSync,
  readdirSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs"
import { hostname, tmpdir } from "node:os"
import { delimiter, dirname, join } from "node:path"
import { NodeServices } from "@effect/platform-node"
import { expect, it } from "@effect/vitest"
import { doorParts, doorSocket, type HostState } from "@banda/core"
import type { Held, Machine } from "@banda/contract/network"
import { Deferred, Effect, Fiber, Layer, Option, Queue, Stream } from "effect"
import { afterEach, beforeEach, vi } from "vitest"
import { Refused } from "@banda/desktop-kit"
import { nameFrom } from "./joined"
import { channel, CHANNELS } from "./channel"
import { doorHosts } from "./hosts"
import { OwnEngine } from "./engine"
import { doorAnswers, silent } from "./routes"
import {
  addedTo,
  addOf,
  diffOf,
  Hosts,
  hostsOf,
  onBack,
  removedFrom,
  rewrite,
  setIn,
  setOf,
  suggestionsOf,
} from "./hosts"
import { foundIn, ownOf, TIMES, type Times } from "./routes"
import {
  askArgs,
  failedIn,
  forwardArgs,
  forwardsIn,
  installCommand,
  installedIn,
  installFor,
  linesOf,
  pairCommand,
  probeCommand,
  signInOf,
  startCommand,
  statusCommand,
  stopCommand,
  terminalArgs,
} from "./ssh"
import { listenersIn } from "./listening"
import type { DeviceKey } from "./key"
import { Program } from "./program"
import { script } from "./testing"

const DEVBOX = {
  name: "devbox",
  ssh: "devbox",
  banda: "~/.local/bin/banda-dev",
}

it("hosts.toml keeps its good hosts and refuses the others, saying why", () => {
  const { hosts, refused } = hostsOf(
    `
[[hosts]]
name = "devbox"
ssh = "roma@devbox"
banda = "~/.local/bin/banda-dev"

[[hosts]]
name = "box-2"
ssh = "box2.tail1234.ts.net"

[[hosts]]
name = "Devbox"
ssh = "x"

[[hosts]]
name = "local"
ssh = "x"

[[hosts]]
name = "devbox"
ssh = "other"

[[hosts]]
name = "a"
ssh = "-oProxyCommand=touch /tmp/x"

[[hosts]]
name = "b"
ssh = "two words"

[[hosts]]
name = "c"
ssh = "line\\nbreak"

[[hosts]]
name = "d"
ssh = "d"
banda = "bin/banda"

[[hosts]]
name = "e"
ssh = "e"
banda = "~/bin/banda; rm -rf ~"

[[hosts]]
name = "f"
ssh = "f"
banda = "~/$(whoami)/banda"

[[hosts]]
name = "g"
ssh = "devbox;touch /tmp/x"

[[hosts]]
name = "box-3"
ssh = "ssh://roma@[fd7a:115c::1]:2222"

[[hosts]]
name = "devbox-again"
ssh = "devbox"
`
  )
  expect(hosts).toEqual([
    { name: "devbox", ssh: "roma@devbox", banda: "~/.local/bin/banda-dev" },
    // With no `banda`, this build's own, as the follower finds it there.
    { name: "box-2", ssh: "box2.tail1234.ts.net" },
    { name: "box-3", ssh: "ssh://roma@[fd7a:115c::1]:2222" },
  ])
  expect(hosts[1]!.banda).toBeUndefined()
  expect(refused).toHaveLength(11)
  // One machine by two addresses is one host: the first.
  expect(refused[10]).toBe(
    "host 14: devbox is in hosts.toml already; it is left out"
  )
  expect(refused[0]).toMatch(/^host 3: `name` is not lowercase/)
  expect(refused[1]).toMatch(/"local" is Banda's own/)
  expect(refused[2]).toMatch(/"devbox" is taken/)
  for (const at of [3, 4, 5, 9])
    expect(refused[at]).toMatch(/`ssh` is not letters/)
  for (const at of [6, 7, 8]) expect(refused[at]).toMatch(/`banda` is not/)
  expect(hostsOf(`name = "devbox"`).hosts).toEqual([])
  expect(hostsOf(`[[hosts]\nname=`).refused[0]).toMatch(/^it is not TOML/)
})

/** How long ssh with `args` waits for each answer before it is in, in
 * ms: ServerAliveInterval times ServerAliveCountMax (OpenSSH). */
const waitsBeforeIn = (args: string[]) => {
  const said = (key: string) =>
    Number(args.find((one) => one.startsWith(`${key}=`))?.split("=")[1])
  return said("ServerAliveInterval") * said("ServerAliveCountMax") * 1000
}

it("a door's address is read as the engine reads one, by the list both are held to", () => {
  // The engine's `door_parts` is tested against the same file
  // (platform/network/engine/src/lib.rs).
  const listed = JSON.parse(
    readFileSync(
      join(import.meta.dirname, "../../../platform/network/doors.json"),
      "utf8"
    )
  ) as { doors: [string, string, number][]; not: string[] }
  expect(listed.doors.length).toBeGreaterThan(0)
  for (const [door, name, port] of listed.doors)
    expect(doorParts(door), door).toMatchObject({ name, port, local: false })
  for (const no of listed.not) expect(doorParts(no), no).toBeUndefined()
})

it("the doors the page may reach are each door's host once, with its port, and no engine through this machine's loopback", () => {
  expect(
    doorHosts([
      "wss://arc.example.ts.net/ws",
      "wss://devbox.example.com:8443/ws",
      "wss://Arc.example.ts.net:443/ws",
      "ws://127.0.0.1:7777/ws",
      "https://other.example/ws",
      undefined,
    ])
  ).toEqual(["arc.example.ts.net", "devbox.example.com:8443"])
})

it("a terminal's ssh is Banda's own, but with a terminal and free to ask", () => {
  const args = terminalArgs("roma@devbox", "claude")
  expect(args.slice(-3)).toEqual(["--", "roma@devbox", "claude"])
  expect(args).toContain("-t")
  expect(args).not.toContain("-T")
  expect(args).not.toContain("BatchMode=yes")
  for (const option of askArgs(DEVBOX).slice(0, -3))
    if (option !== "-T" && option !== "BatchMode=yes" && option !== "-o")
      expect(args).toContain(option)
  for (let at = 0; at < args.length - 3; at++)
    if (args[at] === "-o") expect(args[at + 1]).toMatch(/^[A-Za-z0-9]+=/)
})

it("the ssh that asks takes no agent, no X11, no forward, no tunnel, no command of the config's and no shared connection, gives up soon on a machine that does not answer but waits out a sign-in, and runs banda through sh", () => {
  const args = askArgs(DEVBOX)
  for (const one of ["-T", "-a", "-x"]) expect(args).toContain(one)
  for (const option of [
    "BatchMode=yes",
    "RemoteCommand=none",
    "Tunnel=no",
    "LogLevel=INFO",
    "ForwardAgent=no",
    "ForwardX11=no",
    "ClearAllForwardings=yes",
    "ConnectTimeout=10",
    "ServerAliveInterval=15",
    "ServerAliveCountMax=48",
    "ControlPath=none",
    "ControlMaster=no",
  ])
    expect(args[args.indexOf(option) - 1]).toBe("-o")
  // ssh waits as long for each answer before it is in, while Tailscale
  // SSH says nothing as the Person signs in: longer than they are given.
  expect(waitsBeforeIn(args)).toBeGreaterThan(TIMES.signin)
  // The destination comes after `--`, and the remote command last.
  expect(args.slice(-3)).toEqual(["--", "devbox", statusCommand(DEVBOX.banda)])
  // Asking starts nothing; starting is that machine's own `banda start`,
  // which follows nothing and holds no link.
  expect(statusCommand(DEVBOX.banda)).toBe(
    `sh -c 'exec env XDG_RUNTIME_DIR="\${XDG_RUNTIME_DIR:-/run/user/$(id -u)}" ~/.local/bin/banda-dev status'`
  )
  expect(askArgs(DEVBOX, true).at(-1)).toBe(startCommand(DEVBOX.banda))
  expect(startCommand(DEVBOX.banda)).toBe(
    `sh -c 'exec env XDG_RUNTIME_DIR="\${XDG_RUNTIME_DIR:-/run/user/$(id -u)}" BANDA_OVER_SSH=1 ~/.local/bin/banda-dev start'`
  )
})

it("the engine's ssh and this one's are given the same, and run one command there (#3380)", () => {
  // The engine's own test reads it too (platform/network/engine/src/ssh.rs).
  const shared = JSON.parse(
    readFileSync(
      new URL(
        "../../../platform/network/engine/fixtures/ssh.json",
        import.meta.url
      ),
      "utf8"
    )
  ) as { options: string[]; named: string; found: string }
  const own = { folder: "banda-dev", name: "Banda Dev" }
  expect(startCommand("~/bin/banda-dev", own)).toBe(shared.named)
  expect(startCommand(undefined, own)).toBe(shared.found)
  // Besides them, this one waits out a sign-in by Tailscale.
  const options = (args: readonly string[]) =>
    args.filter((arg) => arg !== "-o" && !arg.startsWith("ServerAlive")).sort()
  expect(options(askArgs(DEVBOX).slice(0, -3))).toEqual(options(shared.options))
})

/** The folders a test made, removed after each test. */
const folders: string[] = []

/** A folder of the test's own, removed after it. */
function folder() {
  const dir = mkdtempSync(join(tmpdir(), "banda-hosts-"))
  folders.push(dir)
  return dir
}

/** A `banda` at `path` that says where it is and what it was given. */
function fakeBanda(path: string) {
  mkdirSync(dirname(path), { recursive: true })
  writeFileSync(path, `#!/bin/sh\necho "$0 $*"\n`, { mode: 0o755 })
}

/** A folder in `home` with a `uname` that says `system`, as that
 * machine's would, whatever this one's says. */
function fakeUname(home: string, system: string) {
  const dir = join(home, system)
  mkdirSync(dir)
  writeFileSync(join(dir, "uname"), `#!/bin/sh\necho ${system}\n`, {
    mode: 0o755,
  })
  return dir
}

/** A build's names that no machine here has. */
const FINDME = { folder: "banda-findme", name: "Banda Findme" }

/** The script that starts banda, with no banda named, as the login shell there takes
 * the command ssh gives it: in `home`, with `first` before the system's
 * folders on its PATH, and `env`. */
const findIn =
  (home: string, first: string) =>
  (env: Record<string, string> = {}) =>
    spawnSync("/bin/sh", ["-c", startCommand(undefined, FINDME)], {
      env: { HOME: home, PATH: `${first}:/usr/bin:/bin`, ...env },
      encoding: "utf8",
    })

it.skipIf(process.platform === "win32")(
  "with no banda in hosts.toml the window runs this build's own there: on PATH, else the newest copy in its data folder, else none, and exits 127",
  () => {
    const home = folder()
    const bin = join(home, "bin")
    const copies = join(home, ".local/share/banda-findme/engine")
    const there = findIn(home, `${fakeUname(home, "Linux")}:${bin}`)
    // None at all.
    const none = there()
    expect(none.status).toBe(127)
    expect(none.stdout).toBe("")
    expect(none.stderr).toMatch(/^no Banda Findme here\n/)
    // Another Banda there is named, with where it is, and not run: on
    // PATH, or the newest copy in its data folder.
    fakeBanda(join(bin, "banda-dev"))
    fakeBanda(join(home, ".local/share/banda/engine/0.3.0/banda"))
    const other = there()
    expect(other.status).toBe(127)
    expect(other.stdout).toBe("")
    expect(other.stderr.split("\n")).toEqual(
      expect.arrayContaining([
        "no Banda Findme here",
        `Banda Dev is there: ${bin}/banda-dev`,
      ])
    )
    if (!existsSync("/usr/bin/banda") && !existsSync("/bin/banda"))
      expect(other.stderr).toContain(
        `Banda is there: ${home}/.local/share/banda/engine/0.3.0/banda\n`
      )
    rmSync(join(bin, "banda-dev"))
    // The newest copy, as versions sort, not as text; not a half-written
    // one (program.ts's `.<version>-` folders).
    for (const version of ["0.1.0-dev.42", "0.1.0-dev.418", "0.1.0-dev.9"])
      fakeBanda(join(copies, version, "banda"))
    fakeBanda(join(copies, ".0.1.0-dev.500-x1", "banda"))
    expect(there().stdout).toBe(`${copies}/0.1.0-dev.418/banda start\n`)
    // XDG_DATA_HOME moves the data folder.
    const data = join(home, "data")
    fakeBanda(join(data, "banda-findme/engine/0.1.0-dev.1/banda"))
    expect(there({ XDG_DATA_HOME: data }).stdout).toBe(
      `${data}/banda-findme/engine/0.1.0-dev.1/banda start\n`
    )
    // A Mac's data folder is not this one's.
    fakeBanda(
      join(home, "Library/Application Support/banda-findme/engine/0.2.0/banda")
    )
    expect(there().stdout).toBe(`${copies}/0.1.0-dev.418/banda start\n`)
    // On PATH first.
    fakeBanda(join(bin, "banda-findme"))
    expect(there().stdout).toBe(`${bin}/banda-findme start\n`)
  }
)

it.skipIf(process.platform === "win32")(
  "on a Mac it looks in the data folder a Mac has: on PATH, else the newest copy in Application Support, else the app",
  () => {
    const home = folder()
    const bin = join(home, "bin")
    const copies = join(home, "Library/Application Support/banda-findme/engine")
    const there = findIn(home, `${fakeUname(home, "Darwin")}:${bin}`)
    // None: no copy, and no app, as none is in /Applications here.
    expect(there()).toMatchObject({
      status: 127,
      stdout: "",
      stderr: expect.stringMatching(/^no Banda Findme here\n/),
    })
    // A Linux's data folder, or XDG's, is not a Mac's.
    fakeBanda(join(home, ".local/share/banda-findme/engine/0.1.0/banda"))
    const data = join(home, "data")
    fakeBanda(join(data, "banda-findme/engine/0.1.0/banda"))
    expect(there({ XDG_DATA_HOME: data }).status).toBe(127)
    // The newest copy in Application Support, its space and all.
    for (const version of ["0.1.0-dev.42", "0.1.0-dev.418", "0.1.0-dev.9"])
      fakeBanda(join(copies, version, "banda"))
    expect(there().stdout).toBe(`${copies}/0.1.0-dev.418/banda start\n`)
    // On PATH first.
    fakeBanda(join(bin, "banda-findme"))
    expect(there().stdout).toBe(`${bin}/banda-findme start\n`)
    // The app comes after the copy, last.
    const said = startCommand(undefined, FINDME)
    const app = said.indexOf(
      "/Applications/Banda Findme.app/Contents/Resources/banda"
    )
    expect(said.indexOf("Library/Application Support")).toBeLessThan(app)
    expect(said.indexOf('BANDA_OVER_SSH=1 "$b" start')).toBeGreaterThan(app)
  }
)

it("the script takes each channel's names as they are, inside sh's quotes", () => {
  for (const own of Object.values(CHANNELS)) {
    expect(own.folder).toMatch(/^[a-z0-9-]+$/)
    expect(own.name).toMatch(/^[A-Za-z0-9 -]+$/)
    const said = startCommand(undefined, own)
    expect(said.startsWith("sh -c '") && said.endsWith("'")).toBe(true)
    // Nothing that ends the quotes, nor that fish reads as an escape.
    expect(said.slice(7, -1)).not.toMatch(/['\\]/)
    expect(said).toContain(
      `"/Applications/${own.name}.app/Contents/Resources/banda"`
    )
  }
})

it("a change of hosts.toml is read by name: the hosts that come, that go, and that changed their ssh or banda", () => {
  const before = [
    { name: "devbox", ssh: "devbox" },
    { name: "arc", ssh: "arc", banda: "~/bin/banda" },
    { name: "m1pro", ssh: "m1pro" },
  ]
  expect(diffOf(before, before)).toEqual({
    added: [],
    removed: [],
    changed: [],
  })
  expect(
    diffOf(before, [
      // Moved: no change.
      { name: "m1pro", ssh: "m1pro" },
      { name: "devbox", ssh: "roma@devbox" },
      { name: "arc", ssh: "arc" },
      { name: "pi5", ssh: "pi5" },
    ])
  ).toEqual({ added: ["pi5"], removed: [], changed: ["devbox", "arc"] })
  expect(diffOf(before, [before[1]!])).toEqual({
    added: [],
    removed: ["devbox", "m1pro"],
    changed: [],
  })
})

/** A hosts.toml the Person wrote, with comments of their own. */
const WRITTEN = `# The machines this Mac shows.

# arc, at home
[[hosts]]
name = "arc"   # the key
ssh = "roma@arc"

[[hosts]]
name = "devbox"
ssh = "devbox"
banda = "~/.local/bin/banda-dev"

# not a host
[other]
kept = true
`

it("a host added goes at the end of hosts.toml, every comment and other entry kept", () => {
  const added = addedTo(WRITTEN, { name: "pi5", ssh: "pi5" })
  expect(added).toEqual({
    text: `${WRITTEN}\n[[hosts]]\nname = "pi5"\nssh = "pi5"\n`,
  })
  const text = (added as { text: string }).text
  expect(hostsOf(text).hosts.map(({ name }) => name)).toEqual([
    "arc",
    "devbox",
    "pi5",
  ])
  // To a file with none, or that is not there, it is the file.
  expect(addedTo("", { name: "pi5", ssh: "pi5", banda: "/opt/banda" })).toEqual(
    {
      text: `[[hosts]]\nname = "pi5"\nssh = "pi5"\nbanda = "/opt/banda"\n`,
    }
  )
  // Hosts written as a list are not a file Banda changes.
  expect(addedTo(`hosts = []\n`, { name: "pi5", ssh: "pi5" })).toEqual({
    why: expect.stringMatching(/cannot change safely/),
  })
  expect(addedTo(`[[hosts]\n`, { name: "pi5", ssh: "pi5" })).toEqual({
    why: expect.stringMatching(/^hosts.toml: it is not TOML/),
  })
})

it("a host taken out of hosts.toml takes its own comment with it, and leaves every other one", () => {
  expect(removedFrom(WRITTEN, "arc")).toEqual({
    text: `# The machines this Mac shows.

[[hosts]]
name = "devbox"
ssh = "devbox"
banda = "~/.local/bin/banda-dev"

# not a host
[other]
kept = true
`,
  })
  expect(removedFrom(WRITTEN, "devbox")).toEqual({
    text: `# The machines this Mac shows.

# arc, at home
[[hosts]]
name = "arc"   # the key
ssh = "roma@arc"

# not a host
[other]
kept = true
`,
  })
  // The comment that starts the file is the file's.
  const last = `# mine\n[[hosts]]\nname = "pi5"\nssh = "pi5"\n`
  expect(removedFrom(last, "pi5")).toEqual({ text: "# mine\n" })
  expect(removedFrom(WRITTEN, "pi5")).toEqual({
    why: 'There is no host "pi5" in hosts.toml.',
  })
  // A file Banda would read otherwise after the change is left as it is.
  const tricky = `[[hosts]]\nname = "a"\nssh = "a"\nnote = """\n[[hosts]]\n"""\n\n[[hosts]]\nname = "b"\nssh = "b"\n`
  expect(removedFrom(tricky, "a")).toEqual({
    why: expect.stringMatching(/cannot change safely/),
  })
})

it("a host's ssh and banda are changed in place, its comments, other keys and every other host kept", () => {
  // The address in its own line, the comment after it kept; a banda the
  // host had not goes after its last key, before the next host's comment.
  const withNote = WRITTEN.replace(
    'ssh = "roma@arc"',
    'ssh = "roma@arc"   # tailnet\nnote = "mine"'
  )
  expect(
    setIn(withNote, "arc", { ssh: "roma@arc.ts.net", banda: "/opt/banda" })
  ).toEqual({
    text: withNote.replace(
      'ssh = "roma@arc"   # tailnet\nnote = "mine"',
      'ssh = "roma@arc.ts.net"   # tailnet\nnote = "mine"\nbanda = "/opt/banda"'
    ),
  })
  // An empty banda takes its line out; the rest stays as it was.
  expect(setIn(WRITTEN, "devbox", { banda: "" })).toEqual({
    text: WRITTEN.replace('banda = "~/.local/bin/banda-dev"\n', ""),
  })
  // What is as it was is not written again, nor an empty banda it has not.
  expect(setIn(WRITTEN, "arc", { ssh: "roma@arc", banda: "" })).toEqual({
    text: WRITTEN,
  })
  expect(setIn(WRITTEN, "pi5", { ssh: "pi5" })).toEqual({
    why: 'There is no host "pi5" in hosts.toml.',
  })
  // A value Banda cannot find in a line of its own is not changed.
  const split = `[[hosts]]\nname = "a"\nssh = """\na"""\n`
  expect(setIn(split, "a", { ssh: "b" })).toEqual({
    why: expect.stringMatching(/cannot change safely/),
  })
})

it("a change of a host is refused for one not there, an address Banda refuses, or a machine another host reaches", () => {
  expect(setOf(WRITTEN, "devbox", { ssh: "roma@devbox", banda: "" })).toEqual({
    text: WRITTEN.replace(
      'ssh = "devbox"\nbanda = "~/.local/bin/banda-dev"',
      'ssh = "roma@devbox"'
    ),
    value: { name: "devbox", ssh: "roma@devbox" },
  })
  expect(setOf(WRITTEN, "arc", { banda: "/opt/banda" })).toMatchObject({
    value: { name: "arc", ssh: "roma@arc", banda: "/opt/banda" },
  })
  for (const [name, change, why] of [
    ["pi5", { ssh: "pi5" }, 'There is no host "pi5" in hosts.toml.'],
    ["arc", { ssh: "" }, /`ssh` is not/],
    ["arc", { ssh: "-oProxyCommand=x" }, /`ssh` is not/],
    ["arc", { banda: "banda; rm" }, /`banda` is not/],
    ["arc", { ssh: "roma@devbox" }, "devbox is in hosts.toml already"],
  ] as const)
    expect(setOf(WRITTEN, name, change)).toEqual({
      why: expect.stringMatching(why),
    })
  // A machine the file has twice from before stays editable, as long as
  // its address stays on that machine.
  const twice = `${WRITTEN}\n[[hosts]]\nname = "root"\nssh = "root@arc"\n`
  expect(setOf(twice, "arc", { banda: "/opt/banda" })).toMatchObject({
    value: { name: "arc", ssh: "roma@arc", banda: "/opt/banda" },
  })
  expect(setOf(twice, "root", { ssh: "admin@arc" })).toMatchObject({
    value: { name: "root", ssh: "admin@arc" },
  })
})

it("a machine is added once, whatever its address: by its machine, not its words", () => {
  for (const ssh of ["arc", "ARC", "ssh://roma@arc:22", "other@arc"])
    expect(addOf(WRITTEN, { ssh })).toEqual({
      why: "arc is in hosts.toml already",
    })
  expect(addOf(WRITTEN, { ssh: "roma@pi5" })).toMatchObject({
    value: { name: "pi5", ssh: "roma@pi5" },
  })
  // A bare IPv6 address is its machine whole, not up to its first `:`.
  const six = (
    addOf(WRITTEN, { name: "one", ssh: "fd7a:115c:a1e0::1" }) as {
      text: string
    }
  ).text
  expect(addOf(six, { name: "two", ssh: "fd7a:115c:a1e0::2" })).toMatchObject({
    value: { name: "two", ssh: "fd7a:115c:a1e0::2" },
  })
  expect(setOf(six, "one", { ssh: "roma@fd7a:115c:a1e0::9" })).toMatchObject({
    value: { name: "one", ssh: "roma@fd7a:115c:a1e0::9" },
  })
  for (const ssh of ["roma@FD7A:115C:A1E0::1", "ssh://[fd7a:115c:a1e0::1]:22"])
    expect(addOf(six, { ssh })).toEqual({
      why: "one is in hosts.toml already",
    })
})

it("a change by hand as Banda writes hosts.toml is kept, and Banda refuses when it comes again", () => {
  const file = join(folder(), "hosts.toml")
  writeFileSync(file, WRITTEN)
  const hand = (text: string) => `${text}\n# by hand ${text.length}\n`
  // The Person saves the file after Banda read it: the change is made
  // again on what they saved.
  let edits = 0
  const once = rewrite(file, (text) => {
    if (edits++ === 0) writeFileSync(file, hand(text))
    return addOf(text, { ssh: "pi5" })
  })
  expect(once).toEqual({ value: { name: "pi5", ssh: "pi5" } })
  expect(edits).toBe(2)
  const kept = readFileSync(file, "utf8")
  expect(kept).toBe(
    (addedTo(hand(WRITTEN), { name: "pi5", ssh: "pi5" }) as { text: string })
      .text
  )
  // Saved again each time: nothing Banda wrote, and the Person's kept.
  const always = rewrite(file, (text) => {
    writeFileSync(file, hand(text))
    return setOf(text, "pi5", { banda: "/opt/banda" })
  })
  expect(always).toEqual({
    why: "hosts.toml changed while Banda wrote it; try again",
  })
  expect(readFileSync(file, "utf8")).toBe(hand(hand(kept)))
  expect(readFileSync(file, "utf8")).not.toContain("/opt/banda")
  // No file of Banda's left beside it.
  expect(readdirSync(dirname(file))).toEqual(["hosts.toml"])
})

it("a new host's name is made from its address, past the names taken", () => {
  const taken = [{ name: "devbox" }, { name: "box2" }]
  expect(nameFrom("arc", taken)).toBe("arc")
  expect(nameFrom("roma@Arc.tail1234.ts.net", taken)).toBe("arc")
  expect(nameFrom("devbox", taken)).toBe("devbox-2")
  expect(nameFrom("box2.lan", taken)).toBe("box2-2")
  expect(nameFrom("local", taken)).toBe("local-2")
  expect(nameFrom("roma@100.79.149.28", taken)).toBe("100-79-149-28")
  expect(nameFrom("ssh://roma@[fd7a:115c::1]:2222", taken)).toBe("fd7a-115c-1")
  expect(nameFrom("my_box", taken)).toBe("my-box")
  expect(nameFrom("___", taken)).toBe("machine")
})

it("the suggestions are the ssh config's Hosts: no pattern, no Match, none reached already", () => {
  const config = `
# mine
Host *
  ServerAliveInterval 30
Host devbox win11
  HostName 192.168.1.20
Host=pi5
Match host foo exec "true"
  User x
Host !bad *.corp
Host "quoted"
Host "my host" "half
Host arc  # at home
Host devbox
host -oProxyCommand=x
`
  expect(suggestionsOf(config, [{ name: "arc", ssh: "roma@arc" }])).toEqual([
    "devbox",
    "win11",
    "pi5",
    "quoted",
  ])
  expect(suggestionsOf("", [])).toEqual([])
})

it("Test reads what the machine is, its banda's build, and its engine while one runs, and nothing else", () => {
  const own = { build: "def456", version: "0.1.0-dev.1" }
  const version = "banda 0.1.0-dev.2 (build abc123)"
  expect(foundIn(["Linux", version, `{"running":false}`], 0, own)).toEqual({
    state: "found",
    system: "Linux",
    named: null,
    banda: { build: "abc123", version: "0.1.0-dev.2" },
    own,
    engine: null,
  })
  // A banda of ADR 0092's step 4 says its commit on that line, and will
  // say the contracts' numbers after it: status is the last line.
  expect(
    foundIn(
      [
        "Linux",
        "banda 0.1756.0 (a1b2c3d, 2026-12-01) (build abc123)",
        "protocol 1",
        "app api 1",
        "migrations agents 31",
        `{"running":false}`,
      ],
      0,
      own
    )
  ).toMatchObject({
    state: "found",
    banda: { build: "abc123", version: "0.1756.0" },
    engine: null,
  })
  expect(foundIn(["Linux", version], 0, own).state).toBe("refused")
  // The system and the machine's own name and icon, as banda status says
  // them over uname, cleaned as the page cleans a Welcome's.
  const said = (system: unknown, named: unknown) =>
    foundIn(
      ["Linux", version, JSON.stringify({ running: false, system, named })],
      0,
      own
    )
  expect(said("Arch Linux", { name: "arc", icon: "server" })).toMatchObject({
    system: "Arch Linux",
    named: { name: "arc", icon: "server" },
  })
  expect(
    said("macOS\u202e 26.1\n", {
      name: "\u200bRoma's\u0007 MacBook\u2028 Pro 14-inch",
      icon: "toaster",
    })
  ).toMatchObject({
    system: "macOS 26.1",
    named: { name: "Roma's MacBook P", icon: "desktop" },
  })
  for (const named of [null, "arc", { name: " \u200b ", icon: "vm" }, {}])
    expect(said(3, named)).toMatchObject({ system: "Linux", named: null })
  expect(said("x".repeat(100), null)).toMatchObject({
    system: "x".repeat(40),
  })
  const running = JSON.stringify({
    running: true,
    protocol: 1,
    build: "abc123",
    version: "0.1.0-dev.2",
    since: 1,
    unit: "banda-dev.service",
  })
  expect(foundIn(["Darwin", version, running], 0, own)).toMatchObject({
    system: "macOS",
    engine: { build: "abc123", version: "0.1.0-dev.2", speaks: true },
  })
  expect(
    foundIn(
      ["Plan 9", version, running.replace(`"protocol":1`, `"protocol":2`)],
      0,
      own
    )
  ).toMatchObject({ system: null, engine: { speaks: false } })
  // What is not banda's, its words or its build, is not shown.
  expect(foundIn(["Linux", "Welcome!"], 0, own)).toEqual({
    state: "away",
    why: "banda there said something unexpected",
  })
  expect(
    foundIn(["Linux", "banda 1.0 (build <b>)", `{"running":false}`], 0, own)
  ).toMatchObject({ banda: { build: null, version: "1.0" } })
  expect(foundIn(["Linux", version, "{}"], 2, own)).toEqual({
    state: "refused",
    why: "banda there could not say whether its engine runs (code 2)",
  })
})

it.skipIf(process.platform === "win32")(
  "Test runs uname, banda's --version and banda status there, through sh; Stop Banda runs banda stop",
  () => {
    const home = folder()
    const banda = join(home, "bin/banda")
    mkdirSync(dirname(banda), { recursive: true })
    writeFileSync(
      banda,
      `#!/bin/sh\ncase "$1" in --version) echo "banda 0.1.0 (build abc)" ;; status) echo '{"running":false}' ;; *) echo "$0 $*" ;; esac\n`,
      { mode: 0o755 }
    )
    const path = `${fakeUname(home, "Linux")}:/usr/bin:/bin`
    const there = (command: string) =>
      spawnSync("/bin/sh", ["-c", command], {
        env: { HOME: home, PATH: path },
        encoding: "utf8",
      })
    expect(there(probeCommand(banda)).stdout).toBe(
      `Linux\nbanda 0.1.0 (build abc)\n{"running":false}\n`
    )
    expect(there(probeCommand("~/bin/banda")).stdout).toBe(
      `Linux\nbanda 0.1.0 (build abc)\n{"running":false}\n`
    )
    expect(there(probeCommand("~/bin/none")).status).toBe(127)
    expect(there(probeCommand(undefined, FINDME))).toMatchObject({
      status: 127,
      stdout: "",
    })
    expect(there(stopCommand(banda, false)).stdout).toBe(`${banda} stop\n`)
    expect(there(stopCommand(banda, true)).stdout).toBe(
      `${banda} stop --force\n`
    )
    // Neither starts an engine.
    for (const command of [
      probeCommand(undefined),
      stopCommand(undefined, true),
    ])
      expect(command).not.toContain("start")
  }
)

it.effect(
  "each line from ssh is read up to 4 KiB, the rest of a longer one dropped",
  () =>
    Effect.gen(function* () {
      const bytes = (text: string) => new TextEncoder().encode(text)
      const said = yield* linesOf(
        Stream.make(
          bytes("one\r\ntw"),
          bytes("o\n\n"),
          bytes("x".repeat(3000)),
          bytes("y".repeat(3000) + "z\nafter\n"),
          bytes("é".repeat(3000)),
          bytes("\nlast")
        )
      ).pipe(Stream.runCollect)
      expect(said.slice(0, 3)).toEqual(["one", "two", ""])
      expect(said[3]).toBe("x".repeat(3000) + "y".repeat(1096))
      expect(said[4]).toBe("after")
      // 2 bytes each: 2048 of them.
      expect(said[5]).toBe("é".repeat(2048))
      expect(said[6]).toBe("last")
      expect(said).toHaveLength(7)
    })
)

it("the forward listens on this machine's loopback alone, to that machine's loopback, and ends when it cannot, and soon on a link gone silent", () => {
  const args = forwardArgs(DEVBOX, 40_001, 4321)
  expect(args[0]).toBe("-N")
  expect(args[args.indexOf("-L") + 1]).toBe("127.0.0.1:40001:127.0.0.1:4321")
  expect(args[args.indexOf("ExitOnForwardFailure=yes") - 1]).toBe("-o")
  for (const option of [
    "BatchMode=yes",
    "ForwardAgent=no",
    "ForwardX11=no",
    "ConnectTimeout=10",
    "ServerAliveInterval=5",
    "ServerAliveCountMax=3",
  ])
    expect(args[args.indexOf(option) - 1]).toBe("-o")
  expect(waitsBeforeIn(args)).toBe(15_000)
  for (const one of ["-T", "-a", "-x"]) expect(args).toContain(one)
  expect(args).not.toContain("ClearAllForwardings=yes")
  expect(args.slice(-2)).toEqual(["--", "devbox"])
})

it("ssh's config is read for forwards of its own", () => {
  expect(forwardsIn("hostname devbox\nport 22\nforwardagent no\n")).toEqual([])
  expect(
    forwardsIn(
      "hostname devbox\nlocalforward [127.0.0.1]:8080 [localhost]:80\nDynamicForward 1080\nremoteforward 9 x:9\n"
    )
  ).toEqual(["localforward", "dynamicforward", "remoteforward"])
})

it("only Tailscale's sign-in link is a sign-in", () => {
  expect(
    signInOf("# To authenticate, visit: https://login.tailscale.com/a/1a2b3c")
  ).toBe("https://login.tailscale.com/a/1a2b3c")
  for (const line of [
    "To authenticate, visit: http://login.tailscale.com/a/1a2b3c",
    "To authenticate, visit: https://login.tailscale.com.evil.example/a/1",
    "To authenticate, visit: https://login.tailscale.com@evil.example/a/1",
    "To authenticate, visit: https://evil.example/https://login.tailscale.com/",
    "To authenticate, visit: https://login.tailscale.co/a/1",
    "To authenticate, visit: javascript:alert(1)",
    "Welcome to devbox",
  ])
    expect(signInOf(line)).toBeUndefined()
})

it("netstat's listeners of a loopback port are read in any language", () => {
  const said = [
    "",
    "Active Connections",
    "",
    "  Proto  Local Address          Foreign Address        State           PID",
    "  TCP    0.0.0.0:41234          0.0.0.0:0              LISTENING       11",
    "  TCP    127.0.0.1:41234        0.0.0.0:0              ABHÖREN         22",
    "  TCP    127.0.0.1:41234        127.0.0.1:50000        ESTABLISHED     33",
    "  TCP    127.0.0.1:412345       0.0.0.0:0              LISTENING       44",
  ].join("\r\n")
  expect(listenersIn(said, 41_234)).toEqual([22])
  expect(listenersIn(said, 4123)).toEqual([])
})

it("this window's build is read from its banda's --version", () => {
  expect(ownOf("banda 0.1.0-dev.375 (build 1d72c32048b3)")).toEqual({
    version: "0.1.0-dev.375",
    build: "1d72c32048b3",
  })
  expect(
    ownOf(
      "banda 0.1756.0 (a1b2c3d, 2026-12-01) (build 1d72c32048b3)\nprotocol 1"
    )
  ).toEqual({ version: "0.1756.0", build: "1d72c32048b3" })
  expect(ownOf("banda 0.0.0-local\nprotocol 1 (build x)")).toEqual({
    version: "0.0.0-local",
    build: null,
  })
  // One that names its app first (ADR 0141, decision 4).
  for (const name of ["Banda", "Banda Dev", "Banda Local"])
    expect(ownOf(`${name} 0.1763.0 (build 1d72c32048b3)`)).toEqual({
      version: "0.1763.0",
      build: "1d72c32048b3",
    })
  expect(ownOf("something else")).toEqual({ version: null, build: null })
})

/** One step a fake ssh run takes: print a line on stdout or stderr, wait
 * for a file of the test's, listen on the forward's port, as the door
 * the forward carries or `mute`, which answers nothing, or exit. */
type Step = {
  out?: string
  err?: string
  until?: string
  listen?: true | "mute"
  exit?: number
}
/** What the fake ssh plays: what `-G` prints, and each run of an ssh that
 * asks how the engine runs or starts it (`engines`), of the forward, of
 * the pairing, of the ask where the door is served, and of any other
 * command there, as Test's and Stop Banda's; the last run plays again.
 * With none, the engine runs with a door that proves `hostKey`, or a
 * key of the machine's own, this device pairs as `device-1`, and the
 * door is served nowhere. */
type Play = {
  config?: string
  hostKey?: string
  engines?: Step[][]
  forwards?: Step[][]
  pairs?: Step[][]
  doors?: Step[][]
  commands?: Step[][]
}

/** The fake `ssh`: it notes each run's arguments, environment and pid, and
 * plays its part (`Play`). The forward listens on the port `-L` names, as
 * the door: a WebSocket whose first frame is the door's challenge. */
const FAKE = `
const fs = require("node:fs")
const net = require("node:net")
const path = require("node:path")
const crypto = require("node:crypto")
const at = (name) => path.join(__dirname, name)
const args = process.argv.slice(2)
fs.appendFileSync(at("calls"), JSON.stringify({ args, env: process.env, pid: process.pid }) + "\\n")
const play = JSON.parse(fs.readFileSync(at("play.json"), "utf8"))
if (args[0] === "-G") {
  process.stdout.write(play.config ?? "hostname devbox\\nport 22\\n")
  process.exit(0)
}
const last = args.at(-1)
// Each machine has a host key of its own: devbox's is all "h".
const there = args.includes("-N") ? last : args.at(-2)
const hostKey =
  play.hostKey ??
  ((there === "devbox" ? "" : there.replace(/[^A-Za-z0-9_-]/g, "")) + "${"h".repeat(43)}").slice(0, 43)
const kind = args.includes("-N")
  ? "forward"
  : / devices add /.test(last)
    ? "pair"
    : / devices list'$/.test(last)
      ? "door"
      : / (status|start)'$/.test(last) && !/uname -s/.test(last)
        ? "engine"
        : "command"
const usual = {
  forward: [{ listen: true }],
  pair: [{ out: JSON.stringify({ ok: { id: "device-1" } }), exit: 0 }],
  door: [{ out: JSON.stringify({ ok: { doors: [] } }), exit: 0 }],
  engine: [{ out: JSON.stringify({ running: true, protocol: 1, build: "abc123", version: "0.1.0-dev.2", door: 22633, host_key: hostKey }), exit: 0 }],
  command: [{ exit: 0 }],
}
const runs = play[kind + "s"] ?? [usual[kind]]
const run = fs.existsSync(at(kind)) ? Number(fs.readFileSync(at(kind), "utf8")) : 0
fs.writeFileSync(at(kind), String(run + 1))
const until = (name) =>
  new Promise((done) => {
    const look = setInterval(() => {
      if (fs.existsSync(at(name))) clearInterval(look), done()
    }, 20)
  })
const door = (socket) => {
  socket.on("error", () => {})
  socket.once("data", (asked) => {
    const key = /sec-websocket-key: (\\S+)/i.exec(String(asked))?.[1]
    const accept = crypto.createHash("sha1").update(key + "258EAFA5-E914-47DA-95CA-C5AB0DC85B11").digest("base64")
    const frame = Buffer.from(JSON.stringify({ type: "challenge", host_key: hostKey }))
    socket.write("HTTP/1.1 101 Switching Protocols\\r\\nupgrade: websocket\\r\\nconnection: Upgrade\\r\\nsec-websocket-accept: " + accept + "\\r\\n\\r\\n")
    socket.write(Buffer.concat([Buffer.from([0x81, frame.length]), frame]))
  })
}
;(async () => {
  for (const step of runs[Math.min(run, runs.length - 1)]) {
    if (step.out !== undefined) process.stdout.write(step.out + "\\n")
    if (step.err !== undefined) process.stderr.write(step.err + "\\n")
    if (step.until) await until(step.until)
    if (step.listen) {
      const port = Number(args[args.indexOf("-L") + 1].split(":")[1])
      // As ssh with ExitOnForwardFailure, it ends when the port is taken.
      await new Promise((done) =>
        net
          .createServer((socket) =>
            step.listen === "mute" || fs.existsSync(at("mute")) ? socket.destroy() : door(socket)
          )
          .once("error", () => {
            process.stderr.write("bind [127.0.0.1]:" + port + ": Address already in use\\n")
            process.exit(255)
          })
          .listen(port, "127.0.0.1", done)
      )
    }
    if (step.exit !== undefined) process.exit(step.exit)
  }
  setInterval(() => {}, 1 << 30)
})()
`

/** A fake ssh first on PATH, in a folder of its own, playing `play`. */
function fakeSsh(play: Play) {
  const dir = folder()
  writeFileSync(join(dir, "play.json"), JSON.stringify(play))
  writeFileSync(join(dir, "ssh"), `#!${process.execPath}\n${FAKE}`, {
    mode: 0o755,
  })
  // What follows the last line's end is a run still writing its own.
  const calls = () =>
    readFileSync(join(dir, "calls"), "utf8")
      .split("\n")
      .slice(0, -1)
      .map(
        (line) =>
          JSON.parse(line) as {
            args: string[]
            env: Record<string, string>
            pid: number
          }
      )
  return {
    dir,
    env: { PATH: `${dir}${delimiter}${process.env.PATH}` },
    /** Each run's arguments, and its environment. */
    calls,
    /** The runs of one kind, of every host or of the one at `ssh`. */
    runs: (
      kind: "-G" | "-N" | "engine" | "pair" | "door" | "command",
      ssh?: string
    ) =>
      calls().filter(({ args }) => {
        if (ssh !== undefined && !args.includes(ssh)) return false
        if (kind === "-G") return args[0] === "-G"
        if (args[0] === "-G") return false
        if (kind === "-N" || args.includes("-N")) return args.includes(kind)
        const last = args.at(-1)!
        const is = / devices add /.test(last)
          ? "pair"
          : / devices list'$/.test(last)
            ? "door"
            : / (status|start)'$/.test(last) && !/uname -s/.test(last)
              ? "engine"
              : "command"
        return is === kind
      }),
    /** The pids of the runs that go to `ssh`, ssh -G's too. */
    pidsOf: (ssh: string) =>
      calls()
        .filter(({ args }) => args.includes(ssh))
        .map(({ pid }) => pid),
    /** Lets a step that waits for `name` go on. */
    touch: (name: string) => writeFileSync(join(dir, name), ""),
  }
}

/** A device's key that signs as `signed:<message>`. */
const KEY: DeviceKey = {
  public: "K3Y",
  sign: (message) => `signed:${message}`,
  seed: "S33D",
}
/** A host key, as an engine says its own. */
const HOST_KEY = "h".repeat(43)

/** A host of hosts.toml alone is let go of nowhere. */
const handedNot = (hostKey: string) => Effect.die(`let go of ${hostKey}`)

/** What `banda status` prints there, and `banda start`: an engine that
 * runs, with its door, or as `over` says. */
const status = (over: Record<string, unknown> = {}) =>
  JSON.stringify({
    running: true,
    protocol: 1,
    build: "abc123",
    version: "0.1.0-dev.2",
    pid: 7,
    unit: "banda-dev.service",
    door: 22_633,
    host_key: HOST_KEY,
    ...over,
  })
/** One run of the ssh that asks: it says `over` and ends. */
const says = (over: Record<string, unknown> = {}): Step[] => [
  { out: status(over), exit: 0 },
]
/** A machine with no engine running, stopped as asked or not. */
const down = (stopped: boolean) =>
  says({
    running: false,
    stopped,
    door: undefined,
    host_key: undefined,
    protocol: undefined,
  })

const FAST: Times = {
  first: 50,
  longest: 200,
  refused: 60_000,
  answer: 5_000,
  signin: 10_000,
  test: 5_000,
  door: 300,
}

const DEVBOX_TOML = `[[hosts]]\nname = "devbox"\nssh = "devbox"\nbanda = "~/.local/bin/banda-dev"\n`
/** devbox's entry in DEVBOX_TOML, as its state carries it to the page. */
const DEVBOX_AT = { ssh: "devbox", banda: "~/.local/bin/banda-dev" }

/** The hosts of `toml`, their ssh `fake`, this window's banda of build
 * `def456`. */
function hostsOn(
  fake: ReturnType<typeof fakeSsh>,
  times: Partial<Times> = {},
  toml = DEVBOX_TOML,
  install?: string,
  /** This device's key; null for a window with none. */
  key: DeviceKey | null = KEY,
  proved?: string,
  /** What this machine's engine answers a dial by host key. */
  dial: OwnEngine["Service"]["dial"] = () => Effect.succeed(undefined),
  /** The roads this machine's engine holds each machine by. */
  roads: Roads = new Map()
) {
  const file = join(fake.dir, "hosts.toml")
  writeFileSync(file, toml)
  return Hosts.layer(file, {
    env: fake.env,
    times: { ...FAST, ...times },
    install,
    key: key ?? undefined,
    proved,
  }).pipe(
    Layer.provide(
      Program.layer({
        program: script(`echo "banda 0.1.0-dev.1 (build def456)"`),
      })
    ),
    Layer.provide(ownEngine(dial, roads)),
    Layer.provide(NodeServices.layer)
  )
}

/** The roads this machine's engine holds each machine by, by host key:
 * as it was handed it, or as a test says, for a machine of its network
 * or one it handed on; the roads that machine says itself, which its
 * hold goes by first and a hand leaves (`says`, #3045 PR 5); and the
 * device its hold goes as there, where a test says one (`as`). */
type Roads = Map<
  string,
  {
    door?: string
    relay?: string
    says?: { door?: string; relay?: string }
    as?: string
  }
>

/** This machine's engine, as the hosts use it: a dial by host key, and a
 * hold of a machine, faked as the engine holds (`fakeHold`), by the roads
 * it was handed or `roads` gives. */
const ownEngine = (
  dial: OwnEngine["Service"]["dial"],
  roads: Roads = new Map()
) => {
  const asked = new Map<string, Deferred.Deferred<void>>()
  /** Done as the Person asks again for the machine of `hostKey`. */
  const askedAgain = (hostKey: string) =>
    Effect.gen(function* () {
      const now = asked.get(hostKey) ?? (yield* Deferred.make<void>())
      asked.set(hostKey, now)
      return now
    })
  return Layer.succeed(OwnEngine)({
    dial,
    hand: (machine: Machine) =>
      Effect.sync(() => {
        const { door, relay } = machine
        roads.set(machine.host_key, {
          ...roads.get(machine.host_key),
          door,
          relay,
        })
      }),
    again: (hostKey: string) =>
      Effect.gen(function* () {
        const now = yield* askedAgain(hostKey)
        asked.delete(hostKey)
        yield* Deferred.succeed(now, undefined)
      }),
    hold: fakeHold(dial, roads, askedAgain),
  } as unknown as OwnEngine["Service"])
}

/** How often the fake engine asks a road whether it still answers, and
 * waits before it goes again. */
const EVERY = 100

/**
 * A hold as this machine's engine holds a machine (`network.hold`),
 * faked: its door on the tailnet asked first, then its relay by `dial`;
 * live while that answers, asked every `EVERY` ms, the road ended once
 * it answered nothing twice. Through its relay it moves to its door once
 * that answers; its door silent, it goes to its relay at once. Away, it
 * goes again after `EVERY` ms, or as asked again; refused, once asked
 * again. Each move says why.
 */
const fakeHold =
  (
    dial: OwnEngine["Service"]["dial"],
    roads: Roads,
    askedAgain: (hostKey: string) => Effect.Effect<Deferred.Deferred<void>>
  ) =>
  (hostKey: string) => {
    /** The road it goes by: as that machine says it, else as handed. */
    const roadOf = (key: string, road: "door" | "relay") => {
      const roadsOf = roads.get(key)
      return roadsOf?.says?.[road] ?? roadsOf?.[road]
    }
    return Stream.callback<Held>((queue) =>
      Effect.forkScoped(
        Effect.gen(function* () {
          const say = (held: Held) => Queue.offer(queue, held)
          const answers = (url: string) => doorAnswers(url, hostKey, EVERY)
          const tailnet = () => {
            const door = roadOf(hostKey, "door")
            return door === undefined ? undefined : doorSocket(door)
          }
          let why: string | undefined
          while (true) {
            yield* say({ reach: { state: "connecting" }, why })
            const relay = roadOf(hostKey, "relay")
            let road: "door" | "relay" | undefined
            let url = tailnet()
            if (url !== undefined && (yield* answers(url))) road = "door"
            else if (relay !== undefined) {
              const dialled = yield* dial(hostKey, relay)
              if (dialled !== undefined && "refused" in dialled) {
                const refused = { state: "refused", code: "forbidden" } as const
                yield* say({ reach: { ...refused, why: dialled.refused } })
                yield* Deferred.await(yield* askedAgain(hostKey))
                why = undefined
                continue
              }
              url =
                dialled === undefined
                  ? undefined
                  : `ws://127.0.0.1:${dialled.port}/ws`
              if (url !== undefined && (yield* answers(url))) road = "relay"
            }
            if (road === undefined || url === undefined) {
              const why = "no road there answers"
              yield* say({ reach: { state: "away", why } })
              yield* Effect.raceFirst(
                Effect.sleep(EVERY),
                Effect.flatMap(askedAgain(hostKey), (now) =>
                  Deferred.await(now)
                )
              )
              continue
            }
            const as = roads.get(hostKey)?.as
            yield* say({
              reach: { state: "live", road },
              address: url,
              why,
              ...(as !== undefined && { device: as }),
            })
            let at: string = url
            while (true) {
              const near: Effect.Effect<string> =
                road === "relay"
                  ? Effect.gen(function* () {
                      while (true) {
                        yield* Effect.sleep(EVERY)
                        const door = tailnet()
                        if (door !== undefined && (yield* answers(door)))
                          return door
                      }
                    })
                  : Effect.never
              const moved: string | undefined = yield* Effect.raceFirst(
                Effect.map(silent(answers(at), EVERY, ""), () => undefined),
                near
              )
              if (moved === undefined) break
              ;[road, at] = ["door", moved]
              const why = "its door on the tailnet answers again"
              yield* say({ reach: { state: "live", road }, address: at, why })
            }
            why =
              road === "door"
                ? "its door on the tailnet stopped answering"
                : "it stopped answering through its relay"
            // From its door, to its relay at once: it is away at no time.
            if (road === "door" && roadOf(hostKey, "relay") !== undefined)
              continue
            yield* say({ reach: { state: "away", why } })
            yield* Effect.sleep(EVERY)
          }
        })
      )
    )
  }

/** Waits for the first host to be as `check` says, and gives it. */
const reaches = (check: (host: HostState) => boolean) =>
  Hosts.use((hosts) =>
    hosts.changes.pipe(
      Stream.map((list) => list[0]!),
      Stream.filter(check),
      Stream.runHead,
      Effect.map(Option.getOrThrow)
    )
  )

/** Every state the first host takes from now, as it takes it. */
const watched = Effect.gen(function* () {
  const seen: HostState[] = []
  yield* Hosts.use((hosts) =>
    hosts.changes.pipe(
      Stream.runForEach((list) => Effect.sync(() => seen.push(list[0]!)))
    )
  ).pipe(Effect.forkScoped)
  return seen
})

/** The forward's port on this machine, as its `nth` run was given it. */
const portOf = (fake: ReturnType<typeof fakeSsh>, nth = 0) => {
  const args = fake.runs("-N")[nth]!.args
  return Number(args[args.indexOf("-L") + 1]!.split(":")[1])
}

/** Whether something listens on loopback port `port`. */
const listens = (port: number) =>
  Effect.callback<boolean>((resume) => {
    const socket = createConnection({ host: "127.0.0.1", port })
    socket.once(
      "connect",
      () => (socket.destroy(), resume(Effect.succeed(true)))
    )
    socket.once("error", () => resume(Effect.succeed(false)))
  })

/** Waits until `check` holds; one that throws does not, yet. */
const until = (check: () => boolean) =>
  Effect.gen(function* () {
    const holds = () => {
      try {
        return check()
      } catch {
        return false
      }
    }
    while (!holds()) yield* Effect.sleep(20)
  })

/** What main logged meanwhile. */
let logged: string[] = []
beforeEach(() => {
  logged = []
  for (const level of ["error", "info"] as const)
    vi.spyOn(console, level).mockImplementation((...said: unknown[]) => {
      logged.push(said.join(" "))
    })
})
afterEach(() => {
  vi.restoreAllMocks()
  for (const dir of folders.splice(0))
    rmSync(dir, { recursive: true, force: true })
})

/** The page's `hello` to the door that proves `hostKey`. */
const hello = (hostKey: string) =>
  ["banda-door/hello/1", "nonce", hostKey, "app://banda", "mine"].join("\n")

it.live(
  "a machine is reached at its door, as the device its ssh login pairs: its engine started once, by a command that ends, the forward goes to the door, the page gets no secret, and this device signs its hello to that door alone",
  () =>
    Effect.gen(function* () {
      const fake = fakeSsh({})
      yield* Effect.gen(function* () {
        const hosts = yield* Hosts
        const address = yield* hosts.address("devbox")
        const port = portOf(fake)
        expect(address).toEqual({
          url: `ws://127.0.0.1:${port}/ws`,
          door: { device: "device-1", hostKey: HOST_KEY },
        })
        // The first go of a run starts its engine, with `banda start`,
        // which says how it runs and ends: no ssh stays but the forward.
        expect(fake.runs("engine").map(({ args }) => args)).toEqual([
          askArgs(DEVBOX, true),
        ])
        expect(fake.runs("-N")[0]!.args).toEqual(
          forwardArgs(DEVBOX, port, 22_633)
        )
        const [pairs] = fake.runs("pair")
        expect(pairs!.args.at(-1)).toBe(
          pairCommand(DEVBOX.banda, "K3Y", hostname())
        )
        expect(pairs!.args.at(-1)).toContain("devices add --key K3Y --name ")
        expect(pairs!.args.at(-1)).toContain(
          "--kind desktop --origin app://banda"
        )
        expect(yield* hosts.signed(hello(HOST_KEY))).toBe(
          `signed:${hello(HOST_KEY)}`
        )
        expect(yield* hosts.signed(hello("o".repeat(43)))).toBeUndefined()
        expect(yield* hosts.signed("pay Bob")).toBeUndefined()
        expect((yield* hosts.current)[0]).toMatchObject({
          state: "live",
          route: "ssh",
          build: "abc123",
          version: "0.1.0-dev.2",
        })
      }).pipe(Effect.scoped, Effect.provide(hostsOn(fake)))
    }),
  20_000
)

it.live(
  "a machine that does not pair this device is away, and tried again; one from before the door is refused, and says to update it; a window with no key reaches none",
  () =>
    Effect.gen(function* () {
      const fake = fakeSsh({
        pairs: [[{ err: "banda: unknown command", exit: 2 }]],
      })
      yield* Effect.gen(function* () {
        const hosts = yield* Hosts
        const away = yield* reaches((host) => host.state === "away")
        expect(away).toMatchObject({ why: "it did not pair this device" })
        expect(yield* hosts.addressNow("devbox")).toBeUndefined()
        expect(fake.runs("-N")).toHaveLength(0)
        expect(logged).toContain("banda: devbox did not pair this device")
        yield* until(() => fake.runs("pair").length > 1)
      }).pipe(Effect.scoped, Effect.provide(hostsOn(fake)))
      const old = fakeSsh({
        engines: [says({ door: undefined, host_key: undefined })],
      })
      yield* Effect.gen(function* () {
        const refused = yield* reaches((host) => host.state === "refused")
        expect(refused).toMatchObject({
          why: `${channel.name} there is older than its door; update it there`,
        })
        expect(old.runs("pair")).toHaveLength(0)
        expect(old.runs("-N")).toHaveLength(0)
      }).pipe(Effect.scoped, Effect.provide(hostsOn(old)))
      const keyless = fakeSsh({})
      yield* Effect.gen(function* () {
        const refused = yield* reaches((host) => host.state === "refused")
        expect(refused).toMatchObject({
          why: "this device has no key to pair with",
        })
        expect(keyless.runs("pair")).toHaveLength(0)
      }).pipe(
        Effect.scoped,
        Effect.provide(hostsOn(keyless, {}, DEVBOX_TOML, undefined, null))
      )
    }),
  30_000
)

it.live(
  "a machine that says the host key another proved is not held to it: it is refused, and this device signs no hello for it",
  () =>
    Effect.gen(function* () {
      const key = "p".repeat(43)
      const fake = fakeSsh({ hostKey: key })
      const proved = join(fake.dir, "host-keys.json")
      // devbox proved the key in a run before; arc says it now.
      writeFileSync(proved, JSON.stringify({ [key]: "devbox" }))
      const toml = `${DEVBOX_TOML}[[hosts]]\nname = "arc"\nssh = "arc"\n`
      yield* Effect.gen(function* () {
        const hosts = yield* Hosts
        expect(yield* hosts.address("devbox")).toHaveProperty("door")
        const arc = yield* Hosts.use((all) =>
          all.changes.pipe(
            Stream.map((list) => list[1]!),
            Stream.filter((host) => host.state === "refused"),
            Stream.runHead,
            Effect.map(Option.getOrThrow)
          )
        )
        expect(arc).toMatchObject({
          why: "it says the host key that another machine proved",
        })
        expect(yield* hosts.addressNow("arc")).toBeUndefined()
        expect(fake.runs("pair", "arc")).toHaveLength(0)
        expect(logged).toContain(
          "banda: arc says the host key that devbox proved; it is not held to it, and is not reached"
        )
        expect(JSON.parse(readFileSync(proved, "utf8"))).toEqual({
          [key]: "devbox",
        })
      }).pipe(
        Effect.scoped,
        Effect.provide(hostsOn(fake, {}, toml, undefined, KEY, proved))
      )
      // devbox taken out of hosts.toml, arc may have the key.
      const alone = `[[hosts]]\nname = "arc"\nssh = "arc"\n`
      yield* Effect.gen(function* () {
        const hosts = yield* Hosts
        expect(yield* hosts.address("arc")).toHaveProperty("door")
        expect(JSON.parse(readFileSync(proved, "utf8"))).toEqual({
          [key]: "arc",
        })
      }).pipe(
        Effect.scoped,
        Effect.provide(hostsOn(fake, {}, alone, undefined, KEY, proved))
      )
    }),
  20_000
)

/** A machine's door as the tailnet serves it, here on loopback: a
 * WebSocket whose first frame is its challenge, for `hostKey`, until
 * closed. */
const doorOf = (hostKey: string) =>
  Effect.acquireRelease(
    Effect.callback<Server>((resume) => {
      const server = createServer((socket) => {
        socket.once("data", (asked) => {
          const key = /sec-websocket-key: (\S+)/i.exec(String(asked))?.[1]
          // Asked for no socket, it says its line, as a door does.
          if (key === undefined) {
            const line = `Banda on arc · ${hostKey}\n`
            return socket.end(
              `HTTP/1.1 200 OK\r\ncontent-type: text/plain\r\ncontent-length: ${Buffer.byteLength(line)}\r\nconnection: close\r\n\r\n${line}`
            )
          }
          const accept = createHash("sha1")
            .update(`${key}258EAFA5-E914-47DA-95CA-C5AB0DC85B11`)
            .digest("base64")
          const frame = Buffer.from(
            JSON.stringify({ type: "challenge", host_key: hostKey })
          )
          socket.write(
            `HTTP/1.1 101 Switching Protocols\r\nupgrade: websocket\r\nconnection: Upgrade\r\nsec-websocket-accept: ${accept}\r\n\r\n`
          )
          socket.write(
            Buffer.concat([Buffer.from([0x81, frame.length]), frame])
          )
        })
        socket.on("error", () => {})
      })
      server.listen(0, "127.0.0.1", () => resume(Effect.succeed(server)))
    }),
    (server) => Effect.sync(() => server.close())
  )

/** What `host-doors.json` keeps of devbox, whose door `at` serves. */
const keptDoor = (key: string, at: string) =>
  JSON.stringify({
    devbox: {
      hostKey: key,
      device: "device-0",
      build: "old",
      version: "0.1.0-dev.1",
      door: at,
    },
  })

it.live(
  "a machine whose door the tailnet serves is reached there with no forward; its door silent, it is asked again over ssh, and forwards",
  () =>
    Effect.gen(function* () {
      const key = "t".repeat(43)
      const door = yield* doorOf(key)
      const { port } = door.address() as AddressInfo
      const at = `http://127.0.0.1:${port}`
      const fake = fakeSsh({
        hostKey: key,
        doors: [[{ out: JSON.stringify({ ok: { doors: [at] } }), exit: 0 }]],
      })
      const proved = join(fake.dir, "host-keys.json")
      // Its door, as the go before asked where it is served.
      writeFileSync(join(fake.dir, "host-doors.json"), keptDoor(key, at))
      yield* Effect.gen(function* () {
        const hosts = yield* Hosts
        // Over ssh it says its build and pairs; the door answers, so no
        // forward runs.
        expect(yield* hosts.address("devbox")).toEqual({
          url: `ws://127.0.0.1:${port}/ws`,
          door: { device: "device-1", hostKey: key },
        })
        expect((yield* hosts.current)[0]).toMatchObject({
          state: "live",
          route: "tailnet",
          build: "abc123",
        })
        expect(fake.runs("-N")).toHaveLength(0)
        expect(fake.runs("engine")).toHaveLength(1)
        expect(yield* hosts.signed(hello(key))).toBe(`signed:${hello(key)}`)
        // Its door silent, it is away, then asked again over ssh.
        yield* Effect.sync(() => door.close())
        yield* reaches((host) => host.state === "away")
        const again = yield* reaches(
          (host) => host.state === "live" && host.route === "ssh"
        )
        expect(again).toMatchObject({ build: "abc123" })
        expect(fake.runs("engine")).toHaveLength(2)
        expect(fake.runs("-N")).toHaveLength(1)
      }).pipe(
        Effect.scoped,
        Effect.provide(
          hostsOn(
            fake,
            { first: 50, door: 200 },
            DEVBOX_TOML,
            undefined,
            KEY,
            proved
          )
        )
      )
    }).pipe(Effect.scoped),
  30_000
)

it.live(
  "a machine ssh is in at is reached by its forward, not its relay, where its door on the tailnet does not answer (#3045)",
  () =>
    Effect.gen(function* () {
      const key = "q".repeat(43)
      const relayed = yield* doorOf(key)
      const { port } = relayed.address() as AddressInfo
      const fake = fakeSsh({ hostKey: key })
      const proved = join(fake.dir, "host-keys.json")
      const dial = () => Effect.succeed({ port })
      const toml = `${DEVBOX_TOML}relay = "https://relay.example"\n`
      yield* Effect.gen(function* () {
        const live = yield* reaches((host) => host.state === "live")
        expect(live).toMatchObject({ route: "ssh" })
        expect(fake.runs("-N")).toHaveLength(1)
      }).pipe(
        Effect.scoped,
        Effect.provide(
          hostsOn(fake, { door: 200 }, toml, undefined, KEY, proved, dial)
        )
      )
    }).pipe(Effect.scoped),
  20_000
)

it.live(
  "a live machine is one whose door answers: through the forward too, it is away once its door says nothing, and the next go asks how its engine runs",
  () =>
    Effect.gen(function* () {
      const fake = fakeSsh({
        engines: [says(), down(true)],
      })
      yield* Effect.gen(function* () {
        const hosts = yield* Hosts
        yield* hosts.address("devbox")
        // The engine stops there as asked: the forward stays, its door
        // does not answer.
        fake.touch("mute")
        const seen = yield* watched
        yield* reaches((host) => host.state === "stopped")
        expect(seen.map((host) => host.state)).toContain("away")
        expect(seen.find((host) => host.state === "away")).toMatchObject({
          why: "its door stopped answering",
        })
        expect(yield* hosts.addressNow("devbox")).toBeUndefined()
        // It was asked, and not started.
        expect(fake.runs("engine").map(({ args }) => args)).toEqual([
          askArgs(DEVBOX, true),
          askArgs(DEVBOX),
        ])
      }).pipe(
        Effect.scoped,
        Effect.provide(hostsOn(fake, { first: 50, door: 100 }))
      )
    }),
  30_000
)

it.live(
  "this machine woke: a machine that is away is tried again at once, at its door on the tailnet first, with no ssh",
  () =>
    Effect.gen(function* () {
      const key = "t".repeat(43)
      const door = yield* doorOf(key)
      const { port } = door.address() as AddressInfo
      const at = `http://127.0.0.1:${port}`
      // ssh does not reach it, as just after a sleep.
      const fake = fakeSsh({ engines: [[{ exit: 255 }]] })
      const proved = join(fake.dir, "host-keys.json")
      writeFileSync(proved, JSON.stringify({ [key]: "devbox" }))
      writeFileSync(join(fake.dir, "host-doors.json"), keptDoor(key, at))
      yield* Effect.gen(function* () {
        const hosts = yield* Hosts
        // Away, and its next go a minute off.
        yield* reaches((host) => host.state === "away")
        yield* hosts.woke
        const live = yield* reaches((host) => host.state === "live")
        expect(live).toMatchObject({ route: "tailnet", build: "old" })
        expect(yield* hosts.address("devbox")).toEqual({
          url: `ws://127.0.0.1:${port}/ws`,
          door: { device: "device-0", hostKey: key },
        })
        expect(fake.runs("engine")).toHaveLength(1)
        // A live one stays as it is.
        yield* hosts.woke
        expect((yield* hosts.current)[0]).toMatchObject({ state: "live" })
        // Away again, its door silent and ssh gone: the Person's Try
        // again starts the next go at once, a minute early.
        yield* Effect.sync(() => door.close())
        yield* reaches((host) => host.state === "away")
        const before = fake.runs("engine").length
        yield* hosts.start("devbox")
        yield* reaches((host) => host.state === "connecting")
        yield* reaches((host) => host.state === "away")
        expect(fake.runs("engine").length).toBeGreaterThan(before)
      }).pipe(
        Effect.scoped,
        Effect.provide(
          hostsOn(
            fake,
            { first: 60_000, door: 200 },
            DEVBOX_TOML,
            undefined,
            KEY,
            proved
          )
        )
      )
    }).pipe(Effect.scoped),
  30_000
)

it("a device's name goes to the other machine with nothing a shell reads", () => {
  expect(pairCommand("banda", "K3Y", `Roma's "Mac"; rm -rf $HOME`)).toContain(
    `--name "Romas Mac rm -rf HOME" --kind`
  )
  expect(pairCommand("banda", "K3Y", "'$`")).toContain(`--name "This device"`)
})

it.live(
  "the page gets the forward's address only once the forward answers as the door",
  () =>
    Effect.gen(function* () {
      const fake = fakeSsh({
        engines: [[{ err: "Welcome", out: status(), exit: 0 }]],
        forwards: [[{ until: "go" }, { listen: true }]],
      })
      yield* Effect.gen(function* () {
        const hosts = yield* Hosts
        yield* until(() => fake.runs("-N").length === 1)
        yield* Effect.sleep(300)
        expect((yield* hosts.current)[0]).toEqual({
          name: "devbox",
          ...DEVBOX_AT,
          hostKey: HOST_KEY,
          state: "connecting",
        })
        expect(
          yield* Effect.timeoutOption(hosts.address("devbox"), 200)
        ).toEqual(Option.none())
        fake.touch("go")
        const address = yield* hosts.address("devbox")
        const port = portOf(fake)
        expect(address).toEqual({
          url: `ws://127.0.0.1:${port}/ws`,
          door: { device: "device-1", hostKey: HOST_KEY },
        })
        expect(yield* listens(port)).toBe(true)
        expect((yield* hosts.current)[0]).toEqual({
          name: "devbox",
          ...DEVBOX_AT,
          hostKey: HOST_KEY,
          state: "live",
          build: "abc123",
          version: "0.1.0-dev.2",
          own: { build: "def456", version: "0.1.0-dev.1" },
          route: "ssh",
        })
        // ssh -G first, then the ask, the pairing, and the forward to the
        // door the engine said.
        const calls = fake.calls().map(({ args }) => args)
        expect(calls.slice(0, 3)).toEqual([
          ["-G", "--", "devbox"],
          askArgs(DEVBOX, true),
          fake.runs("pair")[0]!.args,
        ])
        expect(calls).toContainEqual(forwardArgs(DEVBOX, port, 22_633))
        // What ssh said is in the log, and that the builds differ, once.
        expect(logged).toContain("banda: devbox: ssh said: Welcome")
        expect(logged).toContain(
          `banda: devbox is live, through loopback port ${port}`
        )
        expect(
          logged.filter((line) => line.includes("runs Banda 0.1.0-dev.2"))
        ).toHaveLength(1)
      }).pipe(Effect.scoped, Effect.provide(hostsOn(fake)))
    }),
  20_000
)

it.live(
  "a forward whose port answers, but not as the door, gives no address: the host is away, and tried again",
  () =>
    Effect.gen(function* () {
      const fake = fakeSsh({
        forwards: [[{ listen: "mute" }], [{ listen: true }]],
      })
      yield* Effect.gen(function* () {
        const hosts = yield* Hosts
        const seen = yield* watched
        yield* hosts.address("devbox")
        expect(seen.find((host) => host.state === "away")).toMatchObject({
          why: "its door did not answer through the forward",
        })
        expect(fake.runs("-N")).toHaveLength(2)
      }).pipe(Effect.scoped, Effect.provide(hostsOn(fake, { door: 5_000 })))
    }),
  20_000
)

it.live(
  "the address is forgotten the moment the forward ends, and the next go brings a new port",
  () =>
    Effect.gen(function* () {
      const fake = fakeSsh({
        forwards: [
          [{ listen: true }, { until: "drop" }, { exit: 255 }],
          [{ listen: true }],
        ],
      })
      yield* Effect.gen(function* () {
        const hosts = yield* Hosts
        const first = yield* hosts.address("devbox")
        const seen = yield* watched
        // The forward ends.
        fake.touch("drop")
        expect(yield* reaches((host) => host.state === "away")).toEqual({
          name: "devbox",
          ...DEVBOX_AT,
          hostKey: HOST_KEY,
          state: "away",
          why: "the forward to devbox ended (code 255)",
        })
        // Live, then away at once: never live with the old address.
        yield* Effect.sleep(50)
        expect(seen.map((host) => host.state)).toEqual(["live", "away"])
        expect(
          yield* Effect.timeoutOption(hosts.address("devbox"), 300)
        ).toEqual(Option.none())
        // It comes back with the second run's port.
        const second = yield* hosts.address("devbox")
        expect(second.url).toBe(`ws://127.0.0.1:${portOf(fake, 1)}/ws`)
        expect(second.url).not.toBe(first.url)
        expect(fake.runs("-N")[1]!.args).toContain(
          `127.0.0.1:${portOf(fake, 1)}:127.0.0.1:22633`
        )
      }).pipe(Effect.scoped, Effect.provide(hostsOn(fake, { first: 1_000 })))
    }),
  20_000
)

it.live(
  "an engine stopped there as asked leaves the host stopped and Banda running: asking for its address waits, and only starting it starts it",
  () =>
    Effect.gen(function* () {
      const fake = fakeSsh({
        // It runs; then it says it stopped as asked, each time it is
        // asked; started, it runs.
        engines: [says(), down(true), says()],
      })
      yield* Effect.gen(function* () {
        const hosts = yield* Hosts
        yield* hosts.address("devbox")
        fake.touch("mute")
        yield* reaches((host) => host.state === "stopped")
        // No timer starts the engine the Person stopped, nor does asking
        // where it listens.
        const asked = yield* Effect.forkScoped(hosts.address("devbox"))
        yield* Effect.sleep(500)
        expect((yield* hosts.current)[0]!.state).toBe("stopped")
        expect(fake.runs("engine")).toHaveLength(2)
        expect(asked.pollUnsafe()).toBeUndefined()
        expect(logged).toContain(
          "banda: devbox's engine stopped as asked; Banda starts it again when asked"
        )
        // Starting it does, with `banda start` there, and the one waiting
        // gets its address.
        rmSync(join(fake.dir, "mute"))
        yield* hosts.start("devbox")
        expect(yield* Fiber.join(asked)).toHaveProperty("door")
        expect(fake.runs("engine").map(({ args }) => args)).toEqual([
          askArgs(DEVBOX, true),
          askArgs(DEVBOX),
          askArgs(DEVBOX, true),
        ])
        // Starting a live host does nothing; one not in hosts.toml fails.
        yield* hosts.start("devbox")
        yield* Effect.sleep(200)
        expect(fake.runs("engine")).toHaveLength(3)
        const unknown = yield* Effect.flip(hosts.start("nowhere"))
        expect(unknown.message).toMatch(/no host "nowhere"/)
      }).pipe(Effect.scoped, Effect.provide(hostsOn(fake, { door: 100 })))
    }),
  20_000
)

it.live(
  "an engine that does not run there, and did not stop as asked, is started again; a Banda older than the word is left stopped",
  () =>
    Effect.gen(function* () {
      // Live, then it crashed, or the machine came up again: asked, then
      // started.
      const crashed = fakeSsh({ engines: [says(), down(false), says()] })
      yield* Effect.gen(function* () {
        const hosts = yield* Hosts
        yield* hosts.address("devbox")
        crashed.touch("mute")
        yield* reaches((host) => host.state === "away")
        rmSync(join(crashed.dir, "mute"))
        yield* reaches((host) => host.state === "live")
        expect(crashed.runs("engine").map(({ args }) => args)).toEqual([
          askArgs(DEVBOX, true),
          askArgs(DEVBOX),
          askArgs(DEVBOX, true),
        ])
      }).pipe(
        Effect.scoped,
        Effect.provide(hostsOn(crashed, { first: 300, door: 100 }))
      )
      // Live, then gone, and its Banda says only that none runs: it is
      // not started.
      const old = fakeSsh({
        engines: [says(), says({ running: false }), says()],
      })
      yield* Effect.gen(function* () {
        const hosts = yield* Hosts
        yield* hosts.address("devbox")
        old.touch("mute")
        yield* reaches((host) => host.state === "stopped")
        expect(old.runs("engine")).toHaveLength(2)
      }).pipe(Effect.scoped, Effect.provide(hostsOn(old, { door: 100 })))
    }),
  30_000
)

it.live(
  "with nobody logged in at a Mac the host is away, never stopped, and is tried again until its engine runs",
  () =>
    Effect.gen(function* () {
      const nobody: Step[] = [
        {
          err: "banda: Banda's engine is the window's child here (nobody is logged in at this Mac's screen)",
          exit: 2,
        },
      ]
      const fake = fakeSsh({
        engines: [
          says(),
          // The Person logged out there: launchd stopped its engine, and
          // none starts.
          down(false),
          nobody,
          down(false),
          nobody,
          // Logged in again: it runs.
          says(),
        ],
      })
      yield* Effect.gen(function* () {
        const hosts = yield* Hosts
        yield* hosts.address("devbox")
        const seen = yield* watched
        fake.touch("mute")
        yield* reaches(
          (host) => host.state === "away" && host.why.includes("logged in")
        )
        rmSync(join(fake.dir, "mute"))
        // No one asks: it comes back as the Person logs in there.
        yield* reaches((host) => host.state === "live")
        expect(fake.runs("engine")).toHaveLength(6)
        expect(seen.map((host) => host.state)).not.toContain("stopped")
        expect(logged).toContain(
          `banda: devbox is away (${channel.name} could not start there, or nobody is logged in there); Banda tries again in 100 ms`
        )
      }).pipe(Effect.scoped, Effect.provide(hostsOn(fake, { door: 100 })))
    }),
  20_000
)

it.live(
  "a refusal from banda there leaves the host refused: it is tried again at once when asked, else after a long wait",
  () =>
    Effect.gen(function* () {
      const play: Play = {
        engines: [
          [
            {
              out: JSON.stringify({
                error: {
                  code: "protocol",
                  message: "Banda's engine of another build runs",
                },
              }),
              exit: 1,
            },
          ],
        ],
      }
      const fake = fakeSsh(play)
      yield* Effect.gen(function* () {
        const hosts = yield* Hosts
        expect(yield* reaches((host) => host.state === "refused")).toEqual({
          name: "devbox",
          ...DEVBOX_AT,
          state: "refused",
          why: "Banda there is of another build, which does not speak this one's protocol",
        })
        yield* Effect.sleep(300)
        expect(fake.runs("engine")).toHaveLength(1)
        // A read of a file's bytes takes the refusal there is, and tries
        // nothing.
        const read = yield* Effect.flip(hosts.addressWhenBack("devbox"))
        expect(read.message).toMatch(/^devbox: Banda there is of another build/)
        yield* Effect.sleep(100)
        expect(fake.runs("engine")).toHaveLength(1)
        // Asking where it listens tries it again, and fails with the new
        // go's refusal, not the old one's.
        const asked = yield* Effect.flip(hosts.address("devbox"))
        expect(asked.message).toMatch(
          /^devbox: Banda there is of another build/
        )
        expect(fake.runs("engine")).toHaveLength(2)
        // So does starting it.
        yield* hosts.start("devbox")
        yield* until(() => fake.runs("engine").length === 3)
        const unknown = yield* Effect.flip(hosts.address("nowhere"))
        expect(unknown.message).toMatch(/no host "nowhere"/)
      }).pipe(Effect.scoped, Effect.provide(hostsOn(fake)))
      // With no one asking, after the long wait.
      const slow = fakeSsh(play)
      yield* Effect.gen(function* () {
        yield* until(() => slow.runs("engine").length === 2)
        expect(logged).toContainEqual(
          expect.stringMatching(
            /^banda: devbox is refused: .*; Banda tries again in 300 ms, or when asked$/
          )
        )
      }).pipe(Effect.scoped, Effect.provide(hostsOn(slow, { refused: 300 })))
    }),
  20_000
)

it.live(
  "with no Banda there the host is refused, saying how to set it, and not tried again soon",
  () =>
    Effect.gen(function* () {
      const fake = fakeSsh({
        engines: [[{ err: "no Banda Local here", exit: 127 }]],
      })
      yield* Effect.gen(function* () {
        const hosts = yield* Hosts
        expect(yield* reaches((host) => host.state === "refused")).toEqual({
          name: "devbox",
          ssh: "devbox",
          state: "refused",
          why: `no ${channel.name} found there; set banda in hosts.toml`,
        })
        // Past the wait after an ssh that ends: not tried again.
        yield* Effect.sleep(400)
        expect(fake.runs("engine")).toHaveLength(1)
        const asked = yield* Effect.flip(hosts.address("devbox"))
        expect(asked.message).toBe(
          `devbox: no ${channel.name} found there; set banda in hosts.toml`
        )
        // It was looked for, as no banda is set.
        expect(fake.runs("engine")[0]!.args.at(-1)).toBe(
          startCommand(undefined)
        )
      }).pipe(
        Effect.scoped,
        Effect.provide(
          hostsOn(fake, {}, `[[hosts]]\nname = "devbox"\nssh = "devbox"\n`)
        )
      )
      // A `banda` set in hosts.toml and not there says so.
      const set = fakeSsh({ engines: [[{ exit: 127 }]] })
      yield* reaches((host) => host.state === "refused").pipe(
        Effect.map((host) =>
          expect(host).toEqual({
            name: "devbox",
            ...DEVBOX_AT,
            state: "refused",
            why: "no ~/.local/bin/banda-dev there; check banda in hosts.toml",
          })
        ),
        Effect.scoped,
        Effect.provide(hostsOn(set))
      )
    }),
  20_000
)

it.live(
  "an engine there that speaks another protocol than the page leaves the host refused",
  () =>
    Effect.gen(function* () {
      const fake = fakeSsh({ engines: [says({ protocol: 2 })] })
      yield* Effect.gen(function* () {
        expect(yield* reaches((host) => host.state === "refused")).toEqual({
          name: "devbox",
          ...DEVBOX_AT,
          state: "refused",
          why: "the engine there speaks protocols 2 to 2, this window 1 to 1: update this window's Banda",
        })
        expect(fake.runs("-N")).toEqual([])
      }).pipe(Effect.scoped, Effect.provide(hostsOn(fake)))
    }),
  20_000
)

it.live(
  "a host whose ssh config forwards ports of its own is refused before ssh connects",
  () =>
    Effect.gen(function* () {
      const fake = fakeSsh({
        config: "hostname devbox\nlocalforward 8080 [localhost]:80\n",
      })
      yield* Effect.gen(function* () {
        const refused = yield* reaches((host) => host.state === "refused")
        expect(refused).toMatchObject({
          why: expect.stringMatching(/forwards ports.*localforward/),
        })
        expect(fake.calls().map(({ args }) => args)).toEqual([
          ["-G", "--", "devbox"],
        ])
      }).pipe(Effect.scoped, Effect.provide(hostsOn(fake)))
    }),
  20_000
)

it.live(
  "Tailscale's sign-in link waits for the Person, past the time to answer; no other link is a sign-in",
  () =>
    Effect.gen(function* () {
      const fake = fakeSsh({
        engines: [
          [
            { err: "visit: https://login.tailscale.com.evil.example/a/1" },
            { err: "visit: http://login.tailscale.com/a/2" },
            { err: "# Tailscale SSH requires an additional check." },
            {
              err: "# To authenticate, visit: https://login.tailscale.com/a/3c",
            },
            { until: "signed" },
            { out: status() },
            { until: "later" },
            {
              err: "# To authenticate, visit: https://login.tailscale.com/a/later",
              exit: 0,
            },
          ],
        ],
      })
      yield* Effect.gen(function* () {
        const hosts = yield* Hosts
        const seen = yield* watched
        expect(yield* reaches((host) => host.state === "signin")).toEqual({
          name: "devbox",
          ...DEVBOX_AT,
          state: "signin",
          url: "https://login.tailscale.com/a/3c",
        })
        // Longer than the host has to answer: the ssh is kept.
        yield* Effect.sleep(800)
        expect((yield* hosts.current)[0]!.state).toBe("signin")
        expect(fake.runs("engine")).toHaveLength(1)
        fake.touch("signed")
        // Once ssh is in, what it prints is the other machine's: a link
        // then is no sign-in.
        yield* Effect.sleep(300)
        fake.touch("later")
        yield* until(() =>
          logged.some((line) => line.includes("login.tailscale.com/a/later"))
        )
        yield* hosts.address("devbox")
        expect((yield* hosts.current)[0]!.state).toBe("live")
        expect(
          seen.filter((host) => host.state === "signin").map((host) => host)
        ).toEqual([
          {
            name: "devbox",
            ...DEVBOX_AT,
            state: "signin",
            url: "https://login.tailscale.com/a/3c",
          },
        ])
      }).pipe(Effect.scoped, Effect.provide(hostsOn(fake, { answer: 300 })))
    }),
  20_000
)

it.live(
  "an ssh that cannot connect, or a first line that is not Banda's, leaves the host away, and it is tried again",
  () =>
    Effect.gen(function* () {
      const fake = fakeSsh({
        engines: [
          [{ err: "ssh: connect to host devbox port 22: refused", exit: 255 }],
          [{ out: "Welcome to devbox!", exit: 0 }],
          says(),
        ],
      })
      yield* Effect.gen(function* () {
        const seen = yield* watched
        yield* reaches((host) => host.state === "live")
        expect(
          seen.flatMap((host) => (host.state === "away" ? [host.why] : []))
        ).toEqual([
          "ssh could not reach devbox",
          "banda there said something unexpected",
        ])
        expect(logged.join("\n")).not.toContain("Welcome to devbox!")
      }).pipe(Effect.scoped, Effect.provide(hostsOn(fake)))
    }),
  20_000
)

it.live(
  "a forward that cannot listen tries another port",
  () =>
    Effect.gen(function* () {
      const fake = fakeSsh({
        forwards: [
          [{ err: "bind [127.0.0.1]:1: Address already in use", exit: 255 }],
          [{ listen: true }],
        ],
      })
      yield* Effect.gen(function* () {
        const hosts = yield* Hosts
        const address = yield* hosts.address("devbox")
        expect(fake.runs("-N")).toHaveLength(2)
        expect(fake.runs("engine")).toHaveLength(1)
        expect(address.url).toBe(`ws://127.0.0.1:${portOf(fake, 1)}/ws`)
        expect(logged).toContain(
          "banda: the forward to devbox could not listen on its port; it tries another"
        )
      }).pipe(Effect.scoped, Effect.provide(hostsOn(fake)))
    }),
  20_000
)

it.live(
  "a forward that ends early for another reason waits as after any end, and the next go starts from ssh's config",
  () =>
    Effect.gen(function* () {
      const fake = fakeSsh({
        forwards: [
          [{ err: "ssh: connect to host devbox port 22: refused", exit: 255 }],
          [{ listen: true }],
        ],
      })
      yield* Effect.gen(function* () {
        const hosts = yield* Hosts
        const seen = yield* watched
        const address = yield* hosts.address("devbox")
        expect(
          seen.flatMap((host) => (host.state === "away" ? [host.why] : []))
        ).toEqual(["the forward to devbox ended before it answered (code 255)"])
        expect(fake.runs("-G")).toHaveLength(2)
        expect(fake.runs("engine")).toHaveLength(2)
        expect(fake.runs("-N")).toHaveLength(2)
        expect(address.url).toBe(`ws://127.0.0.1:${portOf(fake, 1)}/ws`)
        expect(logged.join("\n")).not.toContain("tries another")
      }).pipe(Effect.scoped, Effect.provide(hostsOn(fake)))
    }),
  20_000
)

it.live(
  "a program that took the forward's port first is not the forward: it gets no address, and the forward tries another port",
  () =>
    Effect.gen(function* () {
      const fake = fakeSsh({
        forwards: [[{ until: "taken" }, { listen: true }], [{ listen: true }]],
      })
      yield* Effect.gen(function* () {
        const hosts = yield* Hosts
        const seen = yield* watched
        yield* until(() => fake.runs("-N").length === 1)
        const taken = portOf(fake)
        // Another user's program listens there before ssh does.
        yield* Effect.acquireRelease(
          Effect.callback<Server>((resume) => {
            const server = createServer((socket) => socket.destroy())
            server.listen(taken, "127.0.0.1", () =>
              resume(Effect.succeed(server))
            )
          }),
          (server) => Effect.sync(() => server.close())
        )
        yield* Effect.sleep(500)
        expect(seen.map((host) => host.state)).not.toContain("live")
        expect(
          yield* Effect.timeoutOption(hosts.address("devbox"), 200)
        ).toEqual(Option.none())
        expect(logged).toContain(
          `banda: another program listens on port ${taken}, not the forward to devbox; Banda waits for the forward`
        )
        // ssh cannot listen, ends, and the next forward takes another port.
        fake.touch("taken")
        const address = yield* hosts.address("devbox")
        expect(portOf(fake, 1)).not.toBe(taken)
        expect(address.url).toBe(`ws://127.0.0.1:${portOf(fake, 1)}/ws`)
      }).pipe(Effect.scoped, Effect.provide(hostsOn(fake)))
    }),
  20_000
)

it.live(
  "quitting Banda ends its ssh, and a live machine held none but the forward",
  () =>
    Effect.gen(function* () {
      const fake = fakeSsh({})
      const held: number[] = []
      yield* Hosts.use((hosts) =>
        Effect.gen(function* () {
          yield* hosts.address("devbox")
          // The ask where the door is served ends beside the go.
          yield* until(() => fake.runs("door").length === 1)
          yield* Effect.sleep(200)
          for (const { pid } of fake.calls())
            try {
              process.kill(pid, 0)
              held.push(pid)
            } catch {
              // Ended.
            }
        })
      ).pipe(Effect.provide(hostsOn(fake)))
      expect(held).toEqual(fake.runs("-N").map(({ pid }) => pid))
      expect(held).toHaveLength(1)
      for (const pid of held) expect(() => process.kill(pid, 0)).toThrow()
    }),
  20_000
)

it.live(
  "what the other machine prints on stderr is logged plain, cut short, a few lines a minute",
  () =>
    Effect.gen(function* () {
      const fake = fakeSsh({
        engines: [
          [
            { err: "it was\u001b[31m red" },
            ...Array.from({ length: 40 }, (_, at) => ({ err: `line ${at}` })),
            { out: status(), exit: 0 },
          ],
        ],
      })
      yield* Effect.gen(function* () {
        yield* reaches((host) => host.state === "live")
        yield* Effect.sleep(300)
        const told = logged.filter((line) => line.startsWith("banda: devbox:"))
        expect(told[0]).toBe("banda: devbox: ssh said: it was [31m red")
        expect(told).toHaveLength(21)
        expect(told.at(-1)).toMatch(/ssh says more/)
      }).pipe(Effect.scoped, Effect.provide(hostsOn(fake)))
    }),
  20_000
)

it.live(
  "past 4 KiB, a line from either ssh is dropped: what comes after counts for nothing",
  () =>
    Effect.gen(function* () {
      const long = "x".repeat(5000)
      const fake = fakeSsh({
        engines: [
          [
            { err: `${long} https://login.tailscale.com/a/1` },
            // Whole, it is how the engine runs.
            { out: `${" ".repeat(5000)}${status()}`, exit: 0 },
          ],
          says(),
        ],
        forwards: [
          [{ err: `${long} cannot listen to port: 5`, exit: 255 }],
          [{ listen: true }],
        ],
      })
      yield* Effect.gen(function* () {
        const seen = yield* watched
        const live = yield* reaches((host) => host.state === "live")
        expect(live).toMatchObject({ state: "live" })
        expect(seen.map((host) => host.state)).not.toContain("signin")
        expect(
          seen.flatMap((host) => (host.state === "away" ? [host.why] : []))
        ).toEqual([
          "banda there said something unexpected",
          "the forward to devbox ended before it answered (code 255)",
        ])
        expect(
          yield* Hosts.use((hosts) => hosts.address("devbox"))
        ).toHaveProperty("door")
      }).pipe(Effect.scoped, Effect.provide(hostsOn(fake)))
    }),
  20_000
)

it.live(
  "a bad host in hosts.toml is logged and left out, and the good ones are reached",
  () =>
    Effect.gen(function* () {
      const fake = fakeSsh({})
      yield* Effect.gen(function* () {
        const hosts = yield* Hosts
        expect((yield* hosts.current).map((host) => host.name)).toEqual([
          "devbox",
        ])
        expect(logged.some((line) => /host 2: `ssh`/.test(line))).toBe(true)
        yield* hosts.address("devbox")
      }).pipe(
        Effect.scoped,
        Effect.provide(
          hostsOn(
            fake,
            {},
            `${DEVBOX_TOML}\n[[hosts]]\nname = "evil"\nssh = "-oProxyCommand=x"\n`
          )
        )
      )
    }),
  20_000
)

it.live("with no hosts.toml there are no hosts", () =>
  Effect.gen(function* () {
    const fake = fakeSsh({})
    const none = Hosts.layer(join(fake.dir, "missing.toml"), {
      env: fake.env,
    }).pipe(
      Layer.provide(Program.layer({ program: "banda" })),
      Layer.provide(ownEngine(() => Effect.succeed(undefined))),
      Layer.provide(NodeServices.layer)
    )
    expect(
      yield* Hosts.use((hosts) => hosts.current).pipe(Effect.provide(none))
    ).toEqual([])
    expect(logged).toEqual([])
  })
)

/** The hosts' names, as they are now. */
const names = Hosts.use((hosts) =>
  Effect.map(hosts.current, (list) => list.map(({ name }) => name))
)

/** Waits for the hosts to be `want`, by name, in their order. */
const named = (want: string[]) =>
  Hosts.use((hosts) =>
    hosts.changes.pipe(
      Stream.filter(
        (list) =>
          JSON.stringify(list.map(({ name }) => name)) === JSON.stringify(want)
      ),
      Stream.runHead
    )
  )

/** Whether process `pid` runs. */
const alive = (pid: number) => {
  try {
    process.kill(pid, 0)
    return true
  } catch {
    return false
  }
}

const BOX2 = `[[hosts]]\nname = "box-2"\nssh = "box2"\n`

it.live(
  "hosts.toml applies as it changes: a host that comes is reached, one whose ssh or banda changed is reached again, one that goes has its ssh ended",
  () =>
    Effect.gen(function* () {
      const fake = fakeSsh({})
      const file = join(fake.dir, "hosts.toml")
      yield* Effect.gen(function* () {
        const hosts = yield* Hosts
        yield* hosts.address("devbox")
        const first = fake.runs("engine", "devbox")
        expect(first).toHaveLength(1)
        // A host comes, written as an editor writes, in steps.
        writeFileSync(file, `${DEVBOX_TOML}\n`)
        writeFileSync(file, `${DEVBOX_TOML}\n${BOX2}`)
        yield* named(["devbox", "box-2"])
        yield* hosts.address("box-2")
        expect(fake.runs("engine", "devbox")).toHaveLength(1)
        expect(logged).toContain(
          `banda: ${file}: box-2 is added; Banda reaches it`
        )
        // devbox's banda changes: its ssh end, and it is reached anew, with
        // its new banda.
        const before = fake.pidsOf("devbox")
        writeFileSync(
          file,
          `[[hosts]]\nname = "devbox"\nssh = "devbox"\n\n${BOX2}`
        )
        yield* until(() => fake.runs("engine", "devbox").length === 2)
        expect(fake.runs("engine", "devbox")[1]!.args.at(-1)).toBe(
          startCommand(undefined)
        )
        yield* until(() => before.every((pid) => !alive(pid)))
        yield* Hosts.use((hosts) => hosts.address("devbox"))
        expect(fake.runs("engine", "box2")).toHaveLength(1)
        // devbox goes: its ssh end; box-2 is as it was.
        const devbox = fake.pidsOf("devbox")
        writeFileSync(file, BOX2)
        yield* named(["box-2"])
        yield* until(() => devbox.every((pid) => !alive(pid)))
        expect((yield* hosts.current)[0]!.state).toBe("live")
        expect(fake.runs("engine", "box2")).toHaveLength(1)
        const gone = yield* Effect.flip(hosts.address("devbox"))
        expect(gone.message).toBe('There is no host "devbox" in hosts.toml.')
        // A file saved half-written leaves the hosts as they were.
        writeFileSync(file, `[[hosts]\nname = `)
        yield* until(() =>
          logged.some((line) => line.includes("the hosts stay as they were"))
        )
        expect(yield* names).toEqual(["box-2"])
        expect(fake.runs("engine", "box2")).toHaveLength(1)
        // And no hosts.toml is no host.
        rmSync(file)
        yield* named([])
      }).pipe(Effect.scoped, Effect.provide(hostsOn(fake)))
    }),
  20_000
)

it.live(
  "a waiter for an address hears that its host went",
  () =>
    Effect.gen(function* () {
      const fake = fakeSsh({ engines: [[{ until: "never" }]] })
      yield* Effect.gen(function* () {
        const hosts = yield* Hosts
        const asked = yield* Effect.forkScoped(
          Effect.flip(hosts.address("devbox"))
        )
        yield* until(() => fake.runs("engine").length === 1)
        writeFileSync(join(fake.dir, "hosts.toml"), "")
        expect((yield* Fiber.join(asked)).message).toBe(
          'There is no host "devbox" in hosts.toml.'
        )
      }).pipe(Effect.scoped, Effect.provide(hostsOn(fake)))
    }),
  20_000
)

it.live(
  "addressNow says where a live host listens, and none at once while it connects, is away or is not there; addressWhenBack waits for it",
  () =>
    Effect.gen(function* () {
      const fake = fakeSsh({
        engines: [
          [{ until: "up" }, { out: status(), exit: 0 }],
          [{ err: "ssh: connect to host devbox port 22: refused", exit: 255 }],
        ],
        forwards: [[{ listen: true }, { until: "drop" }, { exit: 1 }]],
      })
      yield* Effect.gen(function* () {
        const hosts = yield* Hosts
        expect(yield* hosts.addressNow("devbox")).toBeUndefined()
        const waiting = yield* Effect.forkChild(hosts.addressWhenBack("devbox"))
        fake.touch("up")
        yield* reaches((host) => host.state === "live")
        expect(yield* Fiber.join(waiting)).toEqual(
          yield* hosts.address("devbox")
        )
        expect(
          (yield* Effect.flip(hosts.addressWhenBack("nowhere"))).message
        ).toMatch(/no host "nowhere"/)
        expect(yield* hosts.addressNow("devbox")).toEqual(
          yield* hosts.address("devbox")
        )
        fake.touch("drop")
        yield* reaches((host) => host.state === "away")
        expect(yield* hosts.addressNow("devbox")).toBeUndefined()
        expect(yield* hosts.addressNow("nowhere")).toBeUndefined()
      }).pipe(Effect.scoped, Effect.provide(hostsOn(fake)))
    }),
  20_000
)

it.live(
  "a host added over the bridge is written at the end of hosts.toml and reached at once; taken out, its ssh ends and the file is as it was",
  () =>
    Effect.gen(function* () {
      const fake = fakeSsh({})
      const file = join(fake.dir, "hosts.toml")
      const written = `# mine\n\n${DEVBOX_TOML}`
      yield* Effect.gen(function* () {
        const hosts = yield* Hosts
        const added = yield* hosts.add({
          ssh: "roma@box2.tail1234.ts.net",
          banda: "",
        })
        expect(added).toEqual({
          name: "box2",
          ssh: "roma@box2.tail1234.ts.net",
        })
        expect(readFileSync(file, "utf8")).toBe(
          `${written}\n[[hosts]]\nname = "box2"\nssh = "roma@box2.tail1234.ts.net"\n`
        )
        // Reached at once, not on the watch's word, each with its entry.
        expect(yield* names).toEqual(["devbox", "box2"])
        expect(
          (yield* hosts.current).map(({ name, ssh, banda }) => ({
            name,
            ssh,
            banda,
          }))
        ).toEqual([
          { name: "devbox", ...DEVBOX_AT },
          { name: "box2", ssh: "roma@box2.tail1234.ts.net", banda: undefined },
        ])
        yield* hosts.address("box2")
        // Refused: a machine there already, at this address or another; a
        // name taken; an option.
        for (const [machine, why] of [
          [{ ssh: "roma@box2.tail1234.ts.net" }, /^box2 is in hosts.toml/],
          [{ ssh: "box2.tail1234.ts.net" }, /^box2 is in hosts.toml/],
          [{ name: "devbox", ssh: "other" }, /"devbox" is taken/],
          [{ name: "this", ssh: "other" }, /is Banda's own/],
          [{ ssh: "-oProxyCommand=x" }, /`ssh` is not/],
          [{ ssh: "x", banda: "banda; rm" }, /`banda` is not/],
        ] as const)
          expect((yield* Effect.flip(hosts.add(machine))).message).toMatch(why)
        const pids = fake.pidsOf("roma@box2.tail1234.ts.net")
        yield* hosts.remove("box2", handedNot)
        expect(readFileSync(file, "utf8")).toBe(written)
        expect(yield* names).toEqual(["devbox"])
        yield* until(() => pids.every((pid) => !alive(pid)))
        expect(
          (yield* Effect.flip(hosts.remove("box2", handedNot))).message
        ).toBe('There is no host "box2" in hosts.toml.')
      }).pipe(Effect.scoped, Effect.provide(hostsOn(fake, {}, written)))
    }),
  20_000
)

it.live(
  "a host's address changed over the bridge is written in place and reached again at it; an empty banda is none",
  () =>
    Effect.gen(function* () {
      const fake = fakeSsh({})
      const file = join(fake.dir, "hosts.toml")
      const written = `# mine\n\n${DEVBOX_TOML.replace('ssh = "devbox"', 'ssh = "devbox"  # home')}`
      yield* Effect.gen(function* () {
        const hosts = yield* Hosts
        const first = yield* hosts.address("devbox")
        const pids = fake.pidsOf("devbox")
        expect(
          yield* hosts.set("devbox", { ssh: "roma@devbox", banda: "" })
        ).toEqual({ name: "devbox", ssh: "roma@devbox" })
        expect(readFileSync(file, "utf8")).toBe(
          `# mine\n\n[[hosts]]\nname = "devbox"\nssh = "roma@devbox"  # home\n`
        )
        // The page sees its new entry, the banda gone with the empty one.
        const changed = (yield* hosts.current)[0]!
        expect(changed).toMatchObject({ name: "devbox", ssh: "roma@devbox" })
        expect(changed).not.toHaveProperty("banda")
        // Reached again at once, at the new address, the old ssh ended.
        expect(yield* hosts.address("devbox")).not.toEqual(first)
        expect(fake.runs("engine", "roma@devbox")).toHaveLength(1)
        expect(fake.runs("engine").at(-1)!.args.at(-1)).toBe(
          startCommand(undefined)
        )
        yield* until(() => pids.every((pid) => !alive(pid)))
        expect(
          (yield* Effect.flip(hosts.set("nowhere", { ssh: "x" }))).message
        ).toBe('There is no host "nowhere" in hosts.toml.')
        expect(yield* names).toEqual(["devbox"])
      }).pipe(Effect.scoped, Effect.provide(hostsOn(fake, {}, written)))
    }),
  20_000
)

it.live(
  "Test asks banda status there and starts nothing: what the machine is, its banda's build, and whether its engine runs",
  () =>
    Effect.gen(function* () {
      const fake = fakeSsh({
        commands: [
          [
            { out: "Linux" },
            { out: "banda 0.1.0-dev.2 (build abc123)" },
            {
              out: JSON.stringify({
                running: false,
                system: "Arch Linux",
                named: { name: "pi5", icon: "router" },
              }),
            },
            { exit: 0 },
          ],
          [{ err: "ssh: connect to host pi5 port 22: refused", exit: 255 }],
          [{ err: "no Banda Local here", exit: 127 }],
          [
            {
              err: "# To authenticate, visit: https://login.tailscale.com/a/1",
            },
            { until: "never" },
          ],
        ],
      })
      yield* Effect.gen(function* () {
        const hosts = yield* Hosts
        expect(yield* hosts.test("roma@pi5", undefined)).toEqual({
          state: "found",
          system: "Arch Linux",
          named: { name: "pi5", icon: "router" },
          banda: { build: "abc123", version: "0.1.0-dev.2" },
          own: { build: "def456", version: "0.1.0-dev.1" },
          engine: null,
        })
        // ssh -G, then the probe alone: nothing started, no forward.
        expect(fake.calls().map(({ args }) => args)).toEqual([
          ["-G", "--", "roma@pi5"],
          [
            ...askArgs({ name: "pi5", ssh: "roma@pi5" }).slice(0, -1),
            probeCommand(undefined),
          ],
        ])
        expect(yield* hosts.test("pi5", "/opt/banda")).toEqual({
          state: "away",
          why: "ssh could not reach pi5",
        })
        expect(fake.runs("command").at(-1)!.args.at(-1)).toBe(
          probeCommand("/opt/banda")
        )
        expect(yield* hosts.test("pi5", undefined)).toEqual({
          state: "refused",
          why: `no ${channel.name} found there; set banda in hosts.toml`,
        })
        expect(yield* hosts.test("pi5", undefined)).toEqual({
          state: "signin",
          url: "https://login.tailscale.com/a/1",
        })
        expect(
          (yield* Effect.flip(hosts.test("-oProxyCommand=x", undefined)))
            .message
        ).toMatch(/`ssh` is not/)
        expect(yield* names).toEqual([])
      }).pipe(Effect.scoped, Effect.provide(hostsOn(fake, {}, "")))
    }),
  20_000
)

it.live(
  "Stop Banda runs banda stop there: while Agents work it stops nothing unless forced, and once stopped the host shows stopped",
  () =>
    Effect.gen(function* () {
      const fake = fakeSsh({
        commands: [
          [
            {
              out: JSON.stringify({
                error: {
                  code: "conflict",
                  message:
                    "An Agent works on this computer. Quitting Banda stops it too. Nothing was stopped: banda stop --force quits anyway.",
                },
              }),
              exit: 1,
            },
          ],
          [{ exit: 0 }],
        ],
      })
      yield* Effect.gen(function* () {
        const hosts = yield* Hosts
        yield* hosts.address("devbox")
        expect(yield* hosts.stop("devbox", false)).toBe("working")
        expect(fake.runs("command")[0]!.args.at(-1)).toBe(
          stopCommand(DEVBOX.banda, false)
        )
        expect(yield* hosts.stop("devbox", true)).toBe("stopped")
        expect(fake.runs("command")[1]!.args.at(-1)).toBe(
          stopCommand(DEVBOX.banda, true)
        )
        // Held stopped at once, before its door says nothing.
        expect((yield* hosts.current)[0]!.state).toBe("stopped")
        expect(yield* hosts.addressNow("devbox")).toBeUndefined()
        expect(
          (yield* Effect.flip(hosts.stop("nowhere", true))).message
        ).toMatch(/no host "nowhere"/)
      }).pipe(Effect.scoped, Effect.provide(hostsOn(fake)))
    }),
  20_000
)

it.live(
  "Stop Banda on a host that is away holds it stopped: no try starts its engine again until the page starts it",
  () =>
    Effect.gen(function* () {
      const fake = fakeSsh({
        // As with AllowTcpForwarding no there: the engine runs, the
        // forward fails each time.
        forwards: [[{ exit: 1 }]],
      })
      yield* Effect.gen(function* () {
        const hosts = yield* Hosts
        yield* reaches((host) => host.state === "away")
        expect(yield* hosts.stop("devbox", false)).toBe("stopped")
        expect((yield* hosts.current)[0]).toEqual({
          name: "devbox",
          ...DEVBOX_AT,
          hostKey: HOST_KEY,
          state: "stopped",
        })
        // Past several of the waits after an away go: no try.
        const tries = fake.runs("engine").length
        yield* Effect.sleep(700)
        expect(fake.runs("engine")).toHaveLength(tries)
        expect((yield* hosts.current)[0]!.state).toBe("stopped")
        expect(logged).toContain(
          "banda: devbox's engine stopped as asked; Banda starts it again when asked"
        )
        // Stopped again, it stays as it is.
        expect(yield* hosts.stop("devbox", false)).toBe("stopped")
        expect(fake.runs("engine")).toHaveLength(tries)
        // Starting it tries again at once.
        yield* hosts.start("devbox")
        yield* until(() => fake.runs("engine").length > tries)
        yield* reaches((host) => host.state === "away")
      }).pipe(Effect.scoped, Effect.provide(hostsOn(fake)))
    }),
  20_000
)

it.live("the suggestions leave out the machines hosts.toml reaches", () =>
  Effect.gen(function* () {
    const fake = fakeSsh({ engines: [[{ until: "never" }]] })
    const config = join(fake.dir, "ssh_config")
    writeFileSync(config, "Host devbox pi5 *\n")
    const layer = Hosts.layer(join(fake.dir, "hosts.toml"), {
      env: fake.env,
      times: FAST,
      sshConfig: config,
    }).pipe(
      Layer.provide(Program.layer({ program: "banda" })),
      Layer.provide(ownEngine(() => Effect.succeed(undefined))),
      Layer.provide(NodeServices.layer)
    )
    writeFileSync(join(fake.dir, "hosts.toml"), DEVBOX_TOML)
    expect(
      yield* Hosts.use((hosts) => hosts.suggestions).pipe(Effect.provide(layer))
    ).toEqual(["pi5"])
  })
)

it("Install's command runs the script through sh, quotes and backslashes kept, whatever the shell", () => {
  const script = `printf '%s|' "$@"; echo "it's \\\\ $(printf '\\101')"`
  const command = installCommand(script, ["--check", "0.1.0-dev.660", "o'k"])
  for (const shell of ["sh", "bash", "zsh", "fish"]) {
    const ran = spawnSync(shell, ["-c", command], { encoding: "utf8" })
    if (ran.error) continue // not on this machine
    expect(ran.stdout).toBe("--check|0.1.0-dev.660|ok|it's \\ A\n")
  }
})

it("Install says whose engine it puts there: this app's own", () => {
  expect(installFor(CHANNELS.stable)).toEqual(["--channel", "stable"])
  expect(installFor(CHANNELS.dev)).toEqual(["--channel", "dev"])
  expect(installFor(CHANNELS.local)).toEqual(["--channel", "dev"])
})

it("what install.sh says is read by its first words; its last failed line is why", () => {
  expect(
    installedIn([
      "machine linux x86_64 Ubuntu 24.04",
      "version 0.1.0-dev.660",
      "installed 0.1.0-dev.660 /home/r/.local/share/banda-dev/engine/0.1.0-dev.660",
    ])
  ).toEqual({
    machine: { os: "linux", arch: "x86_64", system: "Ubuntu 24.04" },
    installed: {
      version: "0.1.0-dev.660",
      path: "/home/r/.local/share/banda-dev/engine/0.1.0-dev.660",
    },
  })
  expect(installedIn(["noise"])).toEqual({})
  expect(failedIn(["Warning: x", "failed no Banda for riscv64"])).toBe(
    "no Banda for riscv64"
  )
  expect(failedIn(["Warning: x"])).toBeUndefined()
})

it.live(
  "with no Banda there, Test says what Install would put there, and Install runs install.sh there, saying each line",
  () =>
    Effect.gen(function* () {
      const fake = fakeSsh({
        commands: [
          [{ err: "no Banda Local here", exit: 127 }],
          [
            { out: "machine linux x86_64 Ubuntu 24.04" },
            { out: "version 0.1.0-dev.1" },
            {
              out: "would 0.1.0-dev.1 /home/r/.local/share/banda-dev/engine/0.1.0-dev.1",
            },
            { exit: 0 },
          ],
          [
            { out: "machine linux x86_64 Ubuntu 24.04" },
            { out: "version 0.1.0-dev.1" },
            {
              out: "downloading banda-dev-0.1.0-dev.1-engine-linux-x86_64.tar.gz 5",
            },
            { out: "checked banda-dev-0.1.0-dev.1-engine-linux-x86_64.tar.gz" },
            {
              out: "installed 0.1.0-dev.1 /home/r/.local/share/banda-dev/engine/0.1.0-dev.1",
            },
            { exit: 0 },
          ],
          [
            { out: "machine linux riscv64 Debian" },
            { err: "failed no Banda for riscv64" },
            { exit: 1 },
          ],
          [{ until: "never" }],
        ],
      })
      const install = join(fake.dir, "install.sh")
      writeFileSync(install, "echo installs\n")
      yield* Effect.gen(function* () {
        const hosts = yield* Hosts
        expect(yield* hosts.test("devbox", undefined)).toEqual({
          state: "missing",
          system: "Ubuntu 24.04",
          arch: "x86_64",
          version: "0.1.0-dev.1",
        })
        expect(fake.runs("command").at(-1)!.args.at(-1)).toBe(
          installCommand("echo installs\n", [
            "--channel",
            "dev",
            "--check",
            "0.1.0-dev.1",
          ])
        )
        const told: string[] = []
        expect(
          yield* hosts.install("devbox", (line) => told.push(line))
        ).toEqual({
          version: "0.1.0-dev.1",
          path: "/home/r/.local/share/banda-dev/engine/0.1.0-dev.1",
        })
        expect(told).toHaveLength(5)
        expect(fake.runs("command").at(-1)!.args.at(-1)).toBe(
          installCommand("echo installs\n", ["--channel", "dev", "0.1.0-dev.1"])
        )
        expect(
          (yield* Effect.flip(hosts.install("devbox", () => {}))).message
        ).toBe("no Banda for riscv64")
        // Cancel ends it, and its ssh.
        const running = yield* Effect.forkScoped(
          Effect.flip(hosts.install("devbox", () => {}))
        )
        yield* until(() => fake.runs("command").length === 5)
        expect(
          (yield* Effect.flip(hosts.install("devbox", () => {}))).message
        ).toMatch(/being installed on devbox already/)
        yield* hosts.cancelInstall("devbox")
        expect((yield* Fiber.join(running)).message).toBe(
          "Install was cancelled"
        )
        const pid = fake.runs("command").at(-1)!.pid
        yield* until(() => !alive(pid))
      }).pipe(Effect.scoped, Effect.provide(hostsOn(fake, {}, "", install)))
    }),
  20_000
)

it("the network back after it was gone is said once each time, and not while it stays", () => {
  vi.useFakeTimers()
  try {
    let online = true
    let backs = 0
    const stop = onBack(
      () => online,
      () => backs++,
      100
    )
    vi.advanceTimersByTime(500)
    expect(backs).toBe(0)
    online = false
    vi.advanceTimersByTime(300)
    online = true
    vi.advanceTimersByTime(300)
    expect(backs).toBe(1)
    online = false
    vi.advanceTimersByTime(100)
    online = true
    vi.advanceTimersByTime(100)
    expect(backs).toBe(2)
    stop()
    online = false
    vi.advanceTimersByTime(100)
    online = true
    vi.advanceTimersByTime(100)
    expect(backs).toBe(2)
  } finally {
    vi.useRealTimers()
  }
})

const HARBOR = "https://harbor.tail1234.ts.net"

it("a host of hosts.toml may have a door in place of ssh, under any name, and one with neither, or a door with a path, is refused (ADR 0152, decision 2)", () => {
  const { hosts, refused } = hostsOf(`
[[hosts]]
name = "harbor"
door = "${HARBOR}"

[[hosts]]
name = "arc"
ssh = "arc"
door = "https://arc.tail1234.ts.net:8443"

[[hosts]]
name = "again"
door = "${HARBOR}"

[[hosts]]
name = "elsewhere"
door = "https://banda.example.com"

[[hosts]]
name = "pathed"
door = "${HARBOR}/x"

[[hosts]]
name = "nothing"
`)
  expect(hosts).toEqual([
    { name: "harbor", door: HARBOR },
    { name: "arc", ssh: "arc", door: "https://arc.tail1234.ts.net:8443" },
    { name: "elsewhere", door: "https://banda.example.com" },
  ])
  expect(refused).toEqual([
    "host 3: harbor is in hosts.toml already; it is left out",
    "host 5: `door` is not an https address with no path; it is left out",
    "host 6: `ssh` is not letters, digits and . _ @ : [ ] / -, not starting with -; it is left out",
  ])
})

it("a machine joined at its door is written with its door and no ssh, named from the door's address; it gets an ssh address in place, its door kept; and a changed door is a host reached again", () => {
  const added = addOf("", { door: HARBOR })
  expect(added).toEqual({
    text: `[[hosts]]\nname = "harbor"\ndoor = "${HARBOR}"\n`,
    value: { name: "harbor", door: HARBOR },
  })
  if ("why" in added) throw new Error(added.why)
  // The same door is the same machine.
  expect(addOf(added.text, { door: HARBOR })).toEqual({
    why: "harbor is in hosts.toml already",
  })
  // "Add ssh…": the line goes after its last, and the door stays.
  expect(setOf(added.text, "harbor", { ssh: "roma@harbor" })).toEqual({
    text: `[[hosts]]\nname = "harbor"\ndoor = "${HARBOR}"\nssh = "roma@harbor"\n`,
    value: { name: "harbor", ssh: "roma@harbor", door: HARBOR },
  })
  // And loses it again, emptied: it keeps its door.
  const both = `[[hosts]]\nname = "harbor"\ndoor = "${HARBOR}"\nssh = "roma@harbor"\n`
  expect(setOf(both, "harbor", { ssh: "" })).toEqual({
    text: added.text,
    value: { name: "harbor", door: HARBOR },
  })
  // Not one that another host reaches.
  const beside = `${added.text}\n[[hosts]]\nname = "arc"\nssh = "arc"\n`
  expect(setOf(beside, "harbor", { ssh: "roma@arc" })).toEqual({
    why: "arc is in hosts.toml already",
  })
  const before = [{ name: "harbor", door: HARBOR }]
  expect(
    diffOf(before, [{ name: "harbor", door: `${HARBOR}:8443` }])
  ).toMatchObject({ changed: ["harbor"] })
})

/** Whether the fake ssh ran at all: it notes its first run in a file. */
const sshRan = (fake: ReturnType<typeof fakeSsh>) =>
  existsSync(join(fake.dir, "calls"))

/** What a door says of itself to a program that asks for no page, here
 * on loopback: `line`, until closed. */
const lineOf = (line: string) =>
  Effect.acquireRelease(
    Effect.callback<Server>((resume) => {
      const server = createServer((socket) => {
        socket.once("data", () =>
          socket.end(
            `HTTP/1.1 200 OK\r\ncontent-type: text/plain\r\ncontent-length: ${Buffer.byteLength(line)}\r\nconnection: close\r\n\r\n${line}`
          )
        )
        socket.on("error", () => {})
      })
      server.listen(0, "127.0.0.1", () => resume(Effect.succeed(server)))
    }),
    (server) => Effect.sync(() => server.close())
  )

/** An iroh relay on loopback, by its address: well at `/healthz`, as
 * relay.banda.so says, and nothing else. */
const relayOf = Effect.map(
  Effect.acquireRelease(
    Effect.callback<Server>((resume) => {
      const server = createServer((socket) => {
        socket.once("data", (asked) => {
          const well = String(asked).startsWith("GET /healthz ")
          const body = well ? `{"status":"ok"}` : ""
          socket.end(
            `HTTP/1.1 ${well ? "200 OK" : "404 Not Found"}\r\ncontent-type: application/json\r\ncontent-length: ${body.length}\r\nconnection: close\r\n\r\n${body}`
          )
        })
        socket.on("error", () => {})
      })
      server.listen(0, "127.0.0.1", () => resume(Effect.succeed(server)))
    }),
    (server) => Effect.sync(() => server.close())
  ),
  (server) => `http://127.0.0.1:${(server.address() as AddressInfo).port}`
)

/** The `ask` a window of this device signs at the door of `hostKey`. */
const asks = (hostKey: string, key = KEY.public, kind = "desktop") =>
  ["banda-door/ask/1", "nonce", hostKey, "app://banda", key, kind, "Mac"].join(
    "\n"
  )

it.live(
  "what answers at a door is read by its line, and this device signs only its own ask there (ADR 0152, decision 1)",
  () =>
    Effect.gen(function* () {
      const key = "d".repeat(43)
      // Its name is another machine's word: what does not draw as itself
      // is taken out of it.
      const banda = yield* lineOf(`Banda on har\u202Ebor · ${key}\n`)
      const other = yield* lineOf("<html>nginx</html>")
      const at = (server: Server) =>
        `http://127.0.0.1:${(server.address() as AddressInfo).port}`
      const fake = fakeSsh({})
      yield* Effect.gen(function* () {
        const hosts = yield* Hosts
        expect(yield* hosts.door(at(banda))).toEqual({
          name: "harbor",
          hostKey: key,
          key: KEY.public,
          device: hostname(),
        })
        for (const [door, why] of [
          [at(other), "is not the door of a Banda engine"],
          ["http://127.0.0.1:9", "Nothing answers at"],
          ["https://Arc.tail1234.ts.net", "an https address with no path"],
          ["https://arc.tail1234.ts.net:0", "an https address with no path"],
          ["roma@arc", "an https address with no path"],
        ] as const)
          expect((yield* Effect.flip(hosts.door(door))).message).toContain(why)
        // The page may reach none of them: the one found is this
        // machine's loopback, and the rest were refused.
        expect(yield* hosts.doors).toEqual([])
        // Its own ask, as a desktop, from Banda's origin; nothing else.
        expect(yield* hosts.asked(asks(key))).toBe(`signed:${asks(key)}`)
        for (const message of [
          asks(key, "another-key"),
          asks(key, KEY.public, "phone"),
          asks(key).replace("app://banda", "https://evil.example"),
          hello(key),
          `${asks(key)}\nmore`,
        ])
          expect(yield* hosts.asked(message)).toBeUndefined()
        expect(sshRan(fake)).toBe(false)
      }).pipe(Effect.scoped, Effect.provide(hostsOn(fake, {}, "")))
    }).pipe(Effect.scoped),
  20_000
)

it.live(
  "an invitation's link at a relay: this machine's engine dials the key it names there, the line at the port it answers is read, and a door of another key is refused and a relay's refusal is said with this device's key in hex (ADR 0177, decisions 5 and 6)",
  () =>
    Effect.gen(function* () {
      const key = "r".repeat(43)
      const other = "o".repeat(43)
      const server = yield* lineOf(`Banda on arc · ${key}\n`)
      const { port } = server.address() as AddressInfo
      const relay = yield* relayOf
      const refusing = yield* relayOf
      const dialled: string[] = []
      const dial = (hostKey: string, relay: string) =>
        Effect.sync(() => {
          dialled.push(`${hostKey}@${relay}`)
          return relay === refusing
            ? { refused: "refuses.example refuses this device" }
            : { port }
        })
      const fake = fakeSsh({})
      yield* Effect.gen(function* () {
        const hosts = yield* Hosts
        expect(yield* hosts.door(relay, key)).toEqual({
          name: "arc",
          hostKey: key,
          key: KEY.public,
          device: hostname(),
          at: `http://127.0.0.1:${port}`,
        })
        // The fragment, and its secret, go nowhere but the door.
        expect(dialled).toEqual([`${key}@${relay}`])
        const wrong = yield* Effect.flip(hosts.door(relay, other))
        expect(wrong.message).toContain(
          "not the machine that made this invitation"
        )
        // Its words, and this device's key in the hex the relay's
        // list takes: the same bytes as its base64url.
        const refused = yield* hosts.door(refusing, key)
        expect(refused).toEqual({
          refused: "refuses.example refuses this device",
          key: Buffer.from(KEY.public, "base64url").toString("hex"),
        })
        // With no invitation, a relay is no door; and an address where
        // neither a door nor a relay answers, as a door asleep, is
        // dialled as none.
        const bare = yield* Effect.flip(hosts.door(relay))
        expect(bare.message).toBe(`Nothing answers at ${relay}.`)
        const asleep = yield* Effect.flip(hosts.door("http://127.0.0.1:9", key))
        expect(asleep.message).toBe("Nothing answers at http://127.0.0.1:9.")
        expect(dialled.length).toBe(3)
        expect(sshRan(fake)).toBe(false)
      }).pipe(
        Effect.scoped,
        Effect.provide(hostsOn(fake, {}, "", undefined, KEY, undefined, dial))
      )
    }).pipe(Effect.scoped),
  20_000
)

it.live(
  "a machine joined through its relay is written with that relay alone, by its name, and reached there (ADR 0177, decision 5)",
  () =>
    Effect.gen(function* () {
      const key = "k".repeat(43)
      const door = yield* doorOf(key)
      const { port } = door.address() as AddressInfo
      const relay = yield* relayOf
      let dials = 0
      const dial = () => Effect.sync(() => (dials++, { port }))
      const roads: Roads = new Map()
      const fake = fakeSsh({})
      const proved = join(fake.dir, "host-keys.json")
      yield* Effect.gen(function* () {
        const hosts = yield* Hosts
        // Found a relay first, as the page asks.
        yield* hosts.door(relay, key)
        const entry = yield* hosts.join(
          {
            door: relay,
            hostKey: key,
            device: "device-9",
            name: "Arc",
          },
          Effect.die("a relay's is not handed")
        )
        expect(entry).toEqual({ name: "arc", relay })
        const live = yield* reaches((host) => host.state === "live")
        expect(live).toMatchObject({ name: "arc", route: "relay" })
        // Its invitation again is refused before a dial, which would
        // start its connection anew under the page.
        const dialled = dials
        const again = yield* Effect.flip(hosts.door(relay, key))
        expect(again.message).toContain("is added already")
        expect(dials).toBe(dialled)
        // The engine learns its door on the tailnet there, as its hold
        // hears that machine say it (#3045 PR 5), and the next go goes by
        // it first; hosts.toml stays as it was.
        const tailnet = yield* doorOf(key)
        const at = `http://127.0.0.1:${(tailnet.address() as AddressInfo).port}`
        roads.set(key, { ...roads.get(key), says: { door: at } })
        // The go live through its relay moves to it, with no new go.
        const near = yield* reaches(
          (host) => host.state === "live" && host.route === "tailnet"
        )
        expect(near).toMatchObject({
          name: "arc",
          relay,
        })
        expect(near.door).toBeUndefined()
        expect(sshRan(fake)).toBe(false)
        // Its tailnet silent, the go goes back to its relay, dialled anew,
        // and the machine is away at no time (#2774).
        const seen = yield* watched
        const before = dials
        tailnet.close()
        yield* reaches(
          (host) => host.state === "live" && host.route === "relay"
        )
        expect(dials).toBe(before + 1)
        expect(seen.map((host) => host.state)).not.toContain("away")
      }).pipe(
        Effect.scoped,
        Effect.provide(
          hostsOn(fake, {}, "", undefined, KEY, proved, dial, roads)
        )
      )
    }).pipe(Effect.scoped),
  20_000
)

it.live(
  "a machine joined through its relay is reached as the device the engine's hold went as there, the one the network knows this window by once that machine joined this network (#2804) or the one it paired where it never did (#3352); this device keeps its pairing, and its relay is handed to the engine that holds it (ADR 0164; #3045)",
  () =>
    Effect.gen(function* () {
      const key = "m".repeat(43)
      const door = yield* doorOf(key)
      const { port } = door.address() as AddressInfo
      const relay = yield* relayOf
      const dial = () => Effect.succeed({ port })
      // Of this machine's network, as an engine from before joined it:
      // it keeps no road there of its own, and is handed the relay main
      // keeps (#3045).
      // The fake hold says `as` as the device it went as (`Held.device`),
      // as the engine says the network's id once that machine joined.
      const roads: Roads = new Map([[key, { as: "device-here" }]])
      const fake = fakeSsh({})
      const proved = join(fake.dir, "host-keys.json")
      yield* Effect.gen(function* () {
        const hosts = yield* Hosts
        // Found a relay first, as the page asks.
        yield* hosts.door(relay, key)
        yield* hosts.join(
          {
            door: relay,
            hostKey: key,
            device: "device-9",
            name: "Arc",
          },
          Effect.die("a relay's is not handed")
        )
        yield* reaches((host) => host.state === "live")
        expect(yield* hosts.address("arc")).toMatchObject({
          door: { device: "device-here", hostKey: key },
        })
        const kept = JSON.parse(
          readFileSync(join(fake.dir, "host-doors.json"), "utf8")
        )
        // The pairing stays as that machine made it: the engine decides.
        expect(kept.arc.device).toBe("device-9")
        expect(roads.get(key)).toEqual({ relay, as: "device-here" })
      }).pipe(
        Effect.scoped,
        Effect.provide(
          hostsOn(fake, {}, "", undefined, KEY, proved, dial, roads)
        )
      )
    }).pipe(Effect.scoped),
  20_000
)

it.live(
  "a machine joined at its door is handed to this device by its own machine's engine and reached there with no ssh and no row of hosts.toml: live while its door answers, away once it does not; what only ssh does says so; its ssh settings are a row by its door; removed, it is let go of there too; and a machine another host is is not joined twice (ADR 0152, decision 2; ADR 0164, decision 8)",
  () =>
    Effect.gen(function* () {
      const key = "j".repeat(43)
      const door = yield* doorOf(key)
      const { port } = door.address() as AddressInfo
      const at = `http://127.0.0.1:${port}`
      // Its ssh, once it has an address, reaches nothing.
      const fake = fakeSsh({ engines: [[{ out: "", exit: 255 }]] })
      const proved = join(fake.dir, "host-keys.json")
      const roads: Roads = new Map([[key, { door: at }]])
      const file = join(fake.dir, "hosts.toml")
      yield* Effect.gen(function* () {
        const hosts = yield* Hosts
        expect(yield* hosts.current).toEqual([])
        // This machine's engine, which hands it on, as main asks it.
        const machine = { door: at, hostKey: key, device: "device-7" }
        const handed = hosts.hand([
          { name: "harbor", host_key: key, door: at, device: "device-7" },
        ])
        // Asked at first, as the page does; a join of a door not asked
        // at is refused.
        const unasked = yield* Effect.flip(
          hosts.join({ ...machine, name: "harbor" }, handed)
        )
        expect(unasked.message).toContain("where it asked first")
        yield* hosts.door(at)
        const entry = yield* hosts.join({ ...machine, name: "harbor" }, handed)
        expect(entry).toEqual({ name: "harbor", door: at })
        expect(readFileSync(file, "utf8")).toBe("")
        expect(existsSync(join(fake.dir, "host-doors.json"))).toBe(false)
        expect(yield* hosts.address(entry.name)).toEqual({
          url: `ws://127.0.0.1:${port}/ws`,
          door: { device: "device-7", hostKey: key },
        })
        const live = yield* reaches((host) => host.state === "live")
        expect(live).toMatchObject({
          door: at,
          route: "tailnet",
          build: null,
          handed: true,
        })
        expect(live.ssh).toBeUndefined()
        expect(yield* hosts.signed(hello(key))).toBe(`signed:${hello(key)}`)
        // Only ssh stops an engine there.
        expect(
          (yield* Effect.flip(hosts.stop(entry.name, false))).message
        ).toContain("add its ssh address")
        // The same machine, by another door, is that machine.
        const twice = yield* Effect.flip(
          hosts.join(
            {
              door: "http://127.0.0.1:9",
              hostKey: key,
              device: "device-8",
              name: "harbor",
            },
            Effect.die("handed twice")
          )
        )
        expect(twice.message).toContain("is added already: it is harbor")
        // Its engine kept it, but nothing answers: said so.
        const far = yield* doorOf("q".repeat(43))
        const farAt = `http://127.0.0.1:${(far.address() as AddressInfo).port}`
        yield* hosts.door(farAt)
        const late = yield* Effect.flip(
          hosts.join(
            {
              door: farAt,
              hostKey: "q".repeat(43),
              device: "d",
              name: "Far",
            },
            Effect.void
          )
        )
        expect(late.message).toContain("has not heard so yet")
        expect(sshRan(fake)).toBe(false)
        // Given an ssh address that reaches nothing, it keeps it in a row
        // by its door, and is still reached there by what it was handed.
        yield* hosts.set(entry.name, { ssh: "nowhere" })
        expect(readFileSync(file, "utf8")).toContain(`door = "${at}"`)
        const still = yield* reaches(
          (host) => host.ssh === "nowhere" && host.state === "live"
        )
        expect(still).toMatchObject({
          name: "harbor",
          route: "tailnet",
          handed: true,
        })
        yield* hosts.set(entry.name, { ssh: "" })
        yield* reaches(
          (host) => host.ssh === undefined && host.state === "live"
        )
        // Its door silent, it is away; back, it is live.
        yield* Effect.sync(() => door.close())
        const gone = yield* reaches((host) => host.state === "away")
        expect(gone).toMatchObject({
          why: expect.stringContaining("stopped answering"),
        })
        // Removed, its row goes and it is let go of on its own machine;
        // refused there, it stays, handed, and says why.
        const refused = yield* Effect.flip(
          hosts.remove(entry.name, () =>
            Effect.fail(new Refused({ message: "no such method" }))
          )
        )
        expect(refused.message).toBe("no such method")
        expect(readFileSync(file, "utf8")).toBe("")
        expect(yield* hosts.current).toMatchObject([
          { name: entry.name, handed: true },
        ])
        const let_go: string[] = []
        yield* hosts.remove(entry.name, (hostKey) =>
          Effect.andThen(
            Effect.sync(() => let_go.push(hostKey)),
            hosts.hand([])
          )
        )
        expect(let_go).toEqual([key])
        expect(yield* hosts.current).toEqual([])
      }).pipe(
        Effect.scoped,
        Effect.provide(
          hostsOn(
            fake,
            { first: 50, door: 200 },
            "",
            undefined,
            KEY,
            proved,
            undefined,
            roads
          )
        )
      )
    }).pipe(Effect.scoped),
  30_000
)

it.live(
  "the machines this device is handed are reached at their doors beside hosts.toml's, by their own names, and not written there; what Banda does not take is left out, and a machine handed twice is one; handed none, they go (ADR 0152, decision 6)",
  () =>
    Effect.gen(function* () {
      const key = "k".repeat(43)
      const door = yield* doorOf(key)
      const { port } = door.address() as AddressInfo
      const at = `http://127.0.0.1:${port}`
      const fake = fakeSsh({})
      const handed = { name: "harbor", host_key: key, door: at, device: "d-1" }
      yield* Effect.gen(function* () {
        const hosts = yield* Hosts
        yield* hosts.hand([
          handed,
          { ...handed, door: "https://banda.example.com" },
          { ...handed, door: "http://127.0.0.1:9", host_key: "short" },
          { ...handed, door: "http://127.0.0.1:9" },
        ])
        const live = yield* reaches((host) => host.state === "live")
        expect(live).toMatchObject({
          name: "harbor",
          door: at,
          route: "tailnet",
        })
        expect((yield* hosts.current).map((one) => one.door)).toEqual([at])
        expect(yield* hosts.address(live.name)).toEqual({
          url: `ws://127.0.0.1:${port}/ws`,
          door: { device: "d-1", hostKey: key },
        })
        yield* hosts.hand([handed])
        expect((yield* hosts.current).map((one) => one.name)).toEqual([
          live.name,
        ])
        expect(readFileSync(join(fake.dir, "hosts.toml"), "utf8")).toBe("")
        // Nor its door or key on disk: it is handed again each run.
        expect(existsSync(join(fake.dir, "host-doors.json"))).toBe(false)
        expect(existsSync(join(fake.dir, "host-keys.json"))).toBe(false)
        // Given ssh settings, it is a row of the file by its door, which
        // is that machine still.
        yield* hosts.set(live.name, { banda: "~/bin/banda" })
        const hosts_ = (yield* hosts.current).map(({ name, door, banda }) => ({
          name,
          door,
          banda,
        }))
        expect(hosts_).toEqual([
          { name: live.name, door: at, banda: "~/bin/banda" },
        ])
        yield* hosts.hand([])
        yield* hosts.remove(hosts_[0]!.name, handedNot)
        expect(yield* hosts.current).toEqual([])
        expect(sshRan(fake)).toBe(false)
      }).pipe(
        Effect.scoped,
        Effect.provide(
          hostsOn(
            fake,
            { first: 50, door: 200 },
            "",
            undefined,
            KEY,
            join(fake.dir, "host-keys.json"),
            undefined,
            new Map([[key, { door: at }]])
          )
        )
      )
    }).pipe(Effect.scoped),
  30_000
)

it.live(
  "a machine handed by its relay alone is reached there, and what its engine handed is never handed back to it; ssh settings are refused, with nothing written; and once it says a door it moves there, live all the while (#3045)",
  () =>
    Effect.gen(function* () {
      const key = "r".repeat(43)
      const door = yield* doorOf(key)
      const { port } = door.address() as AddressInfo
      const relay = "https://relay.example.net"
      const roads: Roads = new Map([[key, { relay }]])
      const fake = fakeSsh({})
      const file = join(fake.dir, "hosts.toml")
      const handed = { name: "away", host_key: key, relay, device: "d-1" }
      yield* Effect.gen(function* () {
        const hosts = yield* Hosts
        yield* hosts.hand([handed])
        const live = yield* reaches((host) => host.state === "live")
        expect(live).toMatchObject({
          name: "away",
          relay,
          route: "relay",
          handed: true,
          relayAlone: true,
        })
        expect(yield* hosts.address("away")).toMatchObject({
          door: { device: "d-1", hostKey: key },
        })
        const refused = yield* Effect.flip(hosts.set("away", { ssh: "away" }))
        expect(refused.message).toContain("through its relay alone")
        expect(readFileSync(file, "utf8")).toBe("")
        expect(existsSync(join(fake.dir, "host-doors.json"))).toBe(false)
        // It says a door: its hold moves there, live all the while.
        const seen = yield* watched
        const at = `http://127.0.0.1:${port}`
        const says = { door: at }
        roads.set(key, { relay, says })
        yield* hosts.hand([{ ...handed, door: at }])
        const moved = yield* reaches(
          (host) => host.state === "live" && host.route === "tailnet"
        )
        expect(moved).toMatchObject({ name: "away", door: at })
        expect(moved.relay).toBeUndefined()
        expect(moved.relayAlone).toBeUndefined()
        expect(new Set(seen.map(({ state }) => state))).toEqual(
          new Set(["live"])
        )
        // Its door stays its own word: none was handed.
        expect(roads.get(key)).toEqual({ relay, says })
        // Removed, it is let go of on its own machine too.
        const let_go: string[] = []
        yield* hosts.remove("away", (hostKey) =>
          Effect.andThen(
            Effect.sync(() => void let_go.push(hostKey)),
            hosts.hand([])
          )
        )
        expect(let_go).toEqual([key])
        expect(yield* hosts.current).toEqual([])
      }).pipe(
        Effect.scoped,
        Effect.provide(
          hostsOn(
            fake,
            { first: 50, door: 200 },
            "",
            undefined,
            KEY,
            join(fake.dir, "host-keys.json"),
            () => Effect.succeed({ port }),
            roads
          )
        )
      )
    }).pipe(Effect.scoped),
  30_000
)

it.live(
  "a handed machine hosts.toml names by its door is the file's, once",
  () =>
    Effect.gen(function* () {
      const fake = fakeSsh({})
      const at = "https://harbor.tail1234.ts.net"
      yield* Effect.gen(function* () {
        const hosts = yield* Hosts
        yield* hosts.hand([
          { name: "harbor", host_key: "h".repeat(43), door: at, device: "d" },
        ])
        expect(
          (yield* hosts.current).map(({ name, door }) => ({ name, door }))
        ).toEqual([{ name: "mine", door: at }])
        // The file's is handed: it would come back, so it is let go of
        // there first.
        expect(yield* hosts.current).toMatchObject([{ handed: true }])
        const let_go: string[] = []
        yield* hosts.remove("mine", (key) =>
          Effect.sync(() => void let_go.push(key))
        )
        expect(let_go).toEqual(["h".repeat(43)])
        // A handed one the file names otherwise is that one's own.
        yield* hosts.hand([
          {
            name: "mine",
            host_key: "j".repeat(43),
            door: "https://mine.tail1234.ts.net",
            device: "d",
          },
        ])
        const handedName = (yield* hosts.current).at(-1)!.name
        expect(handedName).toBe("mine")
      }).pipe(
        Effect.scoped,
        Effect.provide(
          hostsOn(
            fake,
            { first: 60_000 },
            `[[hosts]]\nname = "mine"\ndoor = "${at}"\n`
          )
        )
      )
    }).pipe(Effect.scoped),
  20_000
)

it.live(
  "a machine whose ssh reaches nothing is reached through its relay by its host key: this machine's engine dials it, and the page is given that port (ADR 0177, decision 4)",
  () =>
    Effect.gen(function* () {
      const key = "r".repeat(43)
      const door = yield* doorOf(key)
      const { port } = door.address() as AddressInfo
      const fake = fakeSsh({ engines: [[{ out: "", exit: 255 }]] })
      const proved = join(fake.dir, "host-keys.json")
      // Paired there before, by ssh, as the hand trial's Mac is at arc.
      writeFileSync(
        join(fake.dir, "host-doors.json"),
        JSON.stringify({
          arc: { hostKey: key, device: "device-9", build: "b", version: "v" },
        })
      )
      const asked: unknown[] = []
      const dial = (hostKey: string, relay: string) =>
        Effect.sync(() => {
          asked.push({ hostKey, relay })
          return { port }
        })
      const toml = `[[hosts]]\nname = "arc"\nssh = "arc"\nrelay = "https://relay.example"\n`
      yield* Effect.gen(function* () {
        const hosts = yield* Hosts
        const live = yield* reaches((host) => host.state === "live")
        expect(live).toMatchObject({ route: "relay", build: "b", version: "v" })
        expect(yield* hosts.address("arc")).toEqual({
          url: `ws://127.0.0.1:${port}/ws`,
          door: { device: "device-9", hostKey: key },
        })
        expect(asked[0]).toEqual({
          hostKey: key,
          relay: "https://relay.example",
        })
      }).pipe(
        Effect.scoped,
        Effect.provide(hostsOn(fake, {}, toml, undefined, KEY, proved, dial))
      )
    }).pipe(Effect.scoped),
  20_000
)

it.live(
  "a go whose ssh hangs is no longer held by it: its relay is asked again beside it, and the first road that answers is taken (#2767)",
  () =>
    Effect.gen(function* () {
      const key = "s".repeat(43)
      const door = yield* doorOf(key)
      const { port } = door.address() as AddressInfo
      // Out at once, then hanging as long as a go gives it.
      const fake = fakeSsh({
        engines: [[{ out: "", exit: 255 }], [{ until: "never" }]],
      })
      const proved = join(fake.dir, "host-keys.json")
      writeFileSync(
        join(fake.dir, "host-doors.json"),
        JSON.stringify({
          arc: { hostKey: key, device: "device-9", build: "b", version: "v" },
        })
      )
      // Its relay carries nothing for the first two dials.
      let dials = 0
      const dial = () => Effect.sync(() => (++dials > 2 ? { port } : undefined))
      const toml = `[[hosts]]\nname = "arc"\nssh = "arc"\nrelay = "https://relay.example"\n`
      yield* Effect.gen(function* () {
        const live = yield* reaches((host) => host.state === "live")
        expect(live).toMatchObject({ route: "relay" })
        expect(dials).toBe(3)
      }).pipe(
        Effect.scoped,
        Effect.provide(
          hostsOn(fake, { answer: 60_000 }, toml, undefined, KEY, proved, dial)
        )
      )
    }).pipe(Effect.scoped),
  20_000
)

it.live(
  "a relay that refuses this device, where ssh does not reach the machine either, leaves it refused, in the words the engine says",
  () =>
    Effect.gen(function* () {
      const key = "q".repeat(43)
      const fake = fakeSsh({ engines: [[{ out: "", exit: 255 }]] })
      const proved = join(fake.dir, "host-keys.json")
      writeFileSync(
        join(fake.dir, "host-doors.json"),
        JSON.stringify({
          arc: { hostKey: key, device: "device-9", build: "b", version: "v" },
        })
      )
      const words =
        "relay.example refuses this device: its key is not in the relay's list (not authorized)"
      const dial = () => Effect.succeed({ refused: words })
      const toml = `[[hosts]]\nname = "arc"\nssh = "arc"\nrelay = "https://relay.example"\n`
      yield* Effect.gen(function* () {
        const refused = yield* reaches((host) => host.state === "refused")
        expect(refused).toMatchObject({ state: "refused", why: words })
      }).pipe(
        Effect.scoped,
        Effect.provide(hostsOn(fake, {}, toml, undefined, KEY, proved, dial))
      )
    }).pipe(Effect.scoped),
  20_000
)

it.live(
  "a relay a machine joined at its door says, which refuses this device, leaves it refused, in the relay's words, as the engine says (#3045)",
  () =>
    Effect.gen(function* () {
      const key = "q".repeat(43)
      const fake = fakeSsh({ engines: [] })
      const proved = join(fake.dir, "host-keys.json")
      const words =
        "relay.example refuses this device: its key is not in the relay's list (not authorized)"
      const roads: Roads = new Map()
      const dial = () => Effect.succeed({ refused: words })
      yield* Effect.gen(function* () {
        const hosts = yield* Hosts
        // Its door on the tailnet answers nothing.
        yield* hosts.hand([
          {
            name: "harbor",
            host_key: key,
            door: "http://127.0.0.1:9",
            device: "device-7",
          },
        ])
        // Its hold hears it say its relay there.
        roads.set(key, {
          ...roads.get(key),
          says: { relay: "https://relay.example" },
        })
        const refused = yield* reaches((host) => host.state === "refused")
        expect(refused).toMatchObject({ why: words })
      }).pipe(
        Effect.scoped,
        Effect.provide(
          hostsOn(fake, {}, "", undefined, KEY, proved, dial, roads)
        )
      )
    }).pipe(Effect.scoped),
  20_000
)

it("a relay is an http or https address with no path", () => {
  const one = (relay: string) =>
    hostsOf(`[[hosts]]\nname = "arc"\nssh = "arc"\nrelay = "${relay}"\n`)
  expect(one("https://relay.banda.so").hosts[0]?.relay).toBe(
    "https://relay.banda.so"
  )
  expect(one("http://127.0.0.1:3340/").refused).toEqual([])
  for (const bad of ["relay.banda.so", "https://r.example/path", "ftp://r"])
    expect(one(bad).refused[0]).toContain("`relay`")
})
