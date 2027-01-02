import { createHash } from "node:crypto"
import { type AddressInfo, createServer, type Server } from "node:net"
import {
  existsSync,
  mkdtempSync,
  readdirSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs"
import { hostname, tmpdir } from "node:os"
import { dirname, join } from "node:path"
import { NodeServices } from "@effect/platform-node"
import { stringify } from "smol-toml"
import { expect, it } from "@effect/vitest"
import { doorParts, doorSocket, type HostState } from "@banda/core"
import type { Held, Installing, Machine } from "@banda/contract/network"
import { Deferred, Effect, Fiber, Layer, Option, Queue, Stream } from "effect"
import { afterEach, beforeEach, vi } from "vitest"
import { Refused } from "@banda/desktop-kit"
import { diffOf, nameFrom } from "./joined"
import { doorHosts } from "./hosts"
import { type DialBy, OwnEngine } from "./engine"
import type { BySsh, ToBring } from "./by-ssh"
import { addOf, Hosts, onBack } from "./hosts"
import {
  addedTo,
  hostsOf,
  removedFrom,
  rewrite,
  setIn,
  setOf,
} from "./hosts-file"
import { provedAlong, provedBy, provedLast } from "./proved"
import {
  type Listed,
  NOT_FOUND_YET,
  ownOf,
  type Run,
  type Times,
} from "./routes"
import { terminalArgs } from "./ssh"
import { suggestionsOf } from "./ssh-config"
import type { DeviceKey } from "./key"
import { Program } from "./program"
import { script } from "./testing"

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

/** What the engine's own test of its ssh holds to as well. */
const heldToo = JSON.parse(
  readFileSync(
    new URL(
      "../../../platform/network/engine/fixtures/ssh.json",
      import.meta.url
    ),
    "utf8"
  )
) as {
  options: string[]
  addresses: { taken: string[]; refused: string[] }
  bandas: { taken: string[]; refused: string[] }
}

it("an address and a `banda` are taken as the engine takes them", () => {
  const { addresses, bandas } = heldToo
  const takes = (row: object) =>
    hostsOf(`[[hosts]]\nname = "pi"\n${stringify(row)}`).hosts.length === 1
  for (const ssh of addresses.taken) expect(takes({ ssh }), ssh).toBe(true)
  for (const ssh of addresses.refused) expect(takes({ ssh }), ssh).toBe(false)
  for (const banda of bandas.taken)
    expect(takes({ ssh: "pi", banda }), banda).toBe(true)
  for (const banda of bandas.refused)
    expect(takes({ ssh: "pi", banda }), banda).toBe(false)
})

it("a Terminal's ssh is the engine's own, but with a terminal and free to ask (#3380)", () => {
  // The engine's own test reads it too (platform/network/engine/src/ssh.rs).
  const { options } = heldToo
  const args = terminalArgs("roma@devbox", "claude")
  expect(args.slice(-3)).toEqual(["--", "roma@devbox", "claude"])
  for (let at = 0; at < args.length - 3; at++)
    if (args[at] === "-o") expect(args[at + 1]).toMatch(/^[A-Za-z0-9]+=/)
  // Besides them, this one waits out a sign-in by Tailscale.
  const named = (args: readonly string[]) =>
    args.filter((arg) => arg !== "-o" && !arg.startsWith("ServerAlive")).sort()
  expect(named(args.slice(0, -3))).toEqual(
    named([
      "-t",
      ...options.filter((one) => one !== "-T" && one !== "BatchMode=yes"),
    ])
  )
  const [every, most] = ["Interval", "CountMax"].map((key) =>
    Number(
      args.find((one) => one.startsWith(`ServerAlive${key}=`))!.split("=")[1]
    )
  )
  expect(every! * most!).toBeGreaterThan(10 * 60)
})

/** The folders a test made, removed after each test. */
const folders: string[] = []

/** A folder of the test's own, removed after it. */
function folder() {
  const dir = mkdtempSync(join(tmpdir(), "banda-hosts-"))
  folders.push(dir)
  return dir
}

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

it("a hold follows a new id at the same host key, by ssh too; a change of the key starts another (#5208)", () => {
  const name = "studio"
  const first = { hostKey: "a".repeat(43), device: "first" }
  const next = { ...first, device: "next" }
  const host = { name, handed: first }
  const change = (handed: typeof first, ssh?: string) =>
    diffOf([{ ...host, ssh }], [{ name, handed, ssh }]).changed
  expect(change(next)).toEqual([])
  expect(change({ ...first, hostKey: "b".repeat(43) })).toEqual([name])
  expect(change(next, "studio")).toEqual([])
  expect(diffOf([host], [{ name }]).changed).toEqual([name])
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

/** What this machine's engine says of each row it is asked to bring
 * (`fakeBrings`), and of what Settings asks by ssh (`fakeBySsh`). */
type Play = {
  brings?: Held[][]
  bySsh?: Partial<BySsh>
}

/** A folder for a hosts.toml, and this machine's engine playing `play`. */
function fakeHosts(play: Play = {}) {
  return {
    dir: folder(),
    engine: { ...fakeBrings(play.brings), bySsh: fakeBySsh(play.bySsh) },
  }
}

/** What this machine's engine does by ssh as Settings asks, faked: what it
 * was `asked`, in order, and answers as a test has it. */
function fakeBySsh(answers: Partial<BySsh> = {}) {
  const asked: [keyof BySsh, unknown][] = []
  const not = new Refused({ message: "not asked for here" })
  const notes =
    <A, B>(what: keyof BySsh, answer: (ask: A) => B) =>
    (ask: A) => {
      asked.push([what, ask])
      return answer(ask)
    }
  const bySsh: BySsh = {
    test: notes("test", answers.test ?? (() => Effect.fail(not))),
    install: notes("install", answers.install ?? (() => Stream.fail(not))),
    cancelInstall: notes(
      "cancelInstall",
      answers.cancelInstall ?? (() => Effect.void)
    ),
    stop: notes("stop", answers.stop ?? (() => Effect.succeed("stopped"))),
    open: notes("open", answers.open ?? (() => Stream.fail(not))),
  }
  return { asked, bySsh }
}

/** One ask of this machine's engine to bring a row, as main asked it,
 * whether it is heard still, and what the engine says of it since. */
type Asked = ToBring & {
  heard: boolean
  readonly say: (held: Held) => void
  readonly end: () => void
}

/** The port the engine's line to a row has, at its `nth` ask. */
const portAt = (nth: number) => 40_001 + nth

/** A row live by the engine's own ssh, at its `nth` ask. */
const broughtLive = (name: string, nth: number): Held => ({
  reach: { state: "live", road: "relay", ssh: true },
  address: `ws://127.0.0.1:${portAt(nth)}/ws`,
  // Each machine has a host key of its own: devbox's is all "h".
  host_key: `${name === "devbox" ? "" : name}${HOST_KEY}`.slice(0, 43),
  device: "device-1",
})

/** This machine's engine as it brings a row (`network.bring`), faked:
 * each ask says what `plays` has for that row's, the last again, or that
 * it is live. */
function fakeBrings(plays?: Held[][]) {
  const asks: Asked[] = []
  return {
    asks,
    of: (name: string) => asks.filter((one) => one.name === name),
    bring: (ask: ToBring) =>
      Stream.callback<Held>((queue) =>
        Effect.acquireRelease(
          Effect.sync(() => {
            const nth = asks.filter((one) => one.name === ask.name).length
            const asked: Asked = {
              ...ask,
              heard: true,
              say: (held) => Queue.offerUnsafe(queue, held),
              end: () => Queue.endUnsafe(queue),
            }
            const says = plays?.[Math.min(nth, plays.length - 1)] ?? [
              broughtLive(ask.name, asks.length),
            ]
            asks.push(asked)
            for (const held of says) asked.say(held)
            return asked
          }),
          (asked) => Effect.sync(() => (asked.heard = false))
        )
      ),
  }
}

/** Where the engine left a row ssh did not bring. */
const awayBy = (why: string): Held => ({ reach: { state: "away", why } })
const refusedBy = (why: string): Held => ({
  reach: { state: "refused", code: "forbidden", why },
})
/** What a row is refused with that says the host key another proved. */
const ANOTHERS = "it says the host key that another machine proved"
/** A row whose engine stopped there as asked. */
const STOPPED: Held = {
  ...awayBy("its Banda was stopped there"),
  stopped: true,
}

/** A device's key that signs as `signed:<message>`. */
const KEY: DeviceKey = {
  public: "K3Y",
  sign: (message) => `signed:${message}`,
  seed: "S33D",
}
/** A host key, as an engine says its own. */
const HOST_KEY = "h".repeat(43)
/** The invitation of a link, as the page reads it, to the machine of
 * `hostKey`. */
const SECRET = "s".repeat(43)
const invitedBy = (hostKey: string) => ({ hostKey, secret: SECRET })

/** A host of hosts.toml alone is let go of nowhere. */
const handedNot = (hostKey: string) => Effect.die(`let go of ${hostKey}`)

const FAST: Times = {
  first: 50,
  refused: 60_000,
  answer: 5_000,
}

const DEVBOX_TOML = `[[hosts]]\nname = "devbox"\nssh = "devbox"\nbanda = "~/.local/bin/banda-dev"\n`
/** devbox's entry in DEVBOX_TOML, as its state carries it to the page. */
const DEVBOX_AT = { ssh: "devbox", banda: "~/.local/bin/banda-dev" }

/** The hosts of `toml`, this machine's engine `fake`, this window's banda of build
 * `def456`. */
function hostsOn(
  fake: ReturnType<typeof fakeHosts>,
  times: Partial<Times> = {},
  toml = DEVBOX_TOML,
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
    times: { ...FAST, ...times },
    key: key ?? undefined,
    proved,
  }).pipe(
    Layer.provide(
      Program.layer({
        program: script(`echo "banda 0.1.0-dev.1 (build def456)"`),
      })
    ),
    Layer.provide(ownEngine(dial, roads, fake.engine)),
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
    handedDevice?: string
    /** A list that arrives while the engine is keeping a pairing. */
    whileHanding?: Effect.Effect<void>
    /** The engine proved a removal on this hold. */
    removed?: boolean
    /** The engine ends a hold once it said it is refused. */
    ends?: boolean
    /** How this machine's engine refuses to be handed it. */
    refuses?: "revoked" | "conflict" | "not_found"
  }
>

/** This machine's engine, as the hosts use it: a dial by host key, and a
 * hold of a machine, faked as the engine holds (`fakeHold`), by the roads
 * it was handed or `roads` gives. */
const ownEngine = (
  dial: OwnEngine["Service"]["dial"],
  roads: Roads = new Map(),
  brings = fakeHosts().engine
) => {
  const asked = new Map<string, Deferred.Deferred<void>>()
  /** Done as the Person asks again for the machine of `hostKey`. */
  const askedAgain = (hostKey: string) =>
    Effect.gen(function* () {
      const now = asked.get(hostKey) ?? (yield* Deferred.make<void>())
      asked.set(hostKey, now)
      return now
    })
  const hold = fakeHold(dial, roads, askedAgain)
  return Layer.succeed(OwnEngine)({
    dial,
    hand: (machine: Machine) => {
      const code = roads.get(machine.host_key)?.refuses
      return code
        ? Effect.fail(new Refused({ message: `refused: ${code}`, code }))
        : Effect.sync(() => {
            const { door, relay } = machine
            roads.set(machine.host_key, {
              ...roads.get(machine.host_key),
              handedDevice: machine.device,
              door,
              relay,
            })
          }).pipe(
            Effect.andThen(
              roads.get(machine.host_key)?.whileHanding ?? Effect.void
            )
          )
    },
    again: (hostKey: string) =>
      Effect.gen(function* () {
        const now = yield* askedAgain(hostKey)
        asked.delete(hostKey)
        yield* Deferred.succeed(now, undefined)
      }),
    hold,
    // One this device was let in at before is held by its roads first.
    bring: (ask: ToBring) => {
      const at = ask.was?.host_key
      return at !== undefined && roads.has(at)
        ? Stream.map(hold(at), (held) => ({ ...held, host_key: at }))
        : brings.bring(ask)
    },
    bySsh: brings.bySsh.bySsh,
  } as unknown as OwnEngine["Service"])
}

/** Whether the door at `url` answers as a WebSocket whose first frame is
 * the challenge of `hostKey`, as the engine asks it. */
const doorAnswers = (url: string, hostKey: string) =>
  Effect.callback<boolean>((resume) => {
    const socket = new WebSocket(url)
    const say = (answers: boolean) => {
      clearTimeout(late)
      socket.close()
      resume(Effect.succeed(answers))
    }
    const late = setTimeout(() => say(false), EVERY)
    socket.onerror = socket.onclose = () => say(false)
    socket.onmessage = ({ data }) => {
      const frame = JSON.parse(String(data)) as Record<string, unknown>
      say(frame.type === "challenge" && frame.host_key === hostKey)
    }
    return Effect.sync(() => say(false))
  })

/** Ends once `answers` said no twice in a row. */
const silent = (answers: Effect.Effect<boolean>) =>
  Effect.gen(function* () {
    for (let missed = 0; missed < 2;) {
      yield* Effect.sleep(EVERY)
      missed = (yield* answers) ? 0 : missed + 1
    }
  })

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
          const answers = (url: string) => doorAnswers(url, hostKey)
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
                const code = roads.get(hostKey)?.removed
                  ? "revoked"
                  : "forbidden"
                yield* say({
                  reach: { state: "refused", code, why: dialled.refused },
                })
                if (roads.get(hostKey)?.ends) return yield* Queue.end(queue)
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
                Effect.as(silent(answers(at)), undefined),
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

/** What `asking` was refused with: the machine is listed already. */
const addedAlready = <A>(asking: Effect.Effect<A, { message: string }>) =>
  Effect.map(Effect.flip(asking), ({ message }) =>
    expect(message).toContain("added already: it is arc")
  )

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
  "a machine with an ssh address is reached as this machine's engine brings it: the page gets where and as which device, this device signs its hello to that door alone, and the window starts no ssh (#3380)",
  () =>
    Effect.gen(function* () {
      const fake = fakeHosts()
      yield* Effect.gen(function* () {
        const hosts = yield* Hosts
        expect(yield* hosts.address("devbox")).toEqual({
          url: `ws://127.0.0.1:${portAt(0)}/ws`,
          door: { device: "device-1", hostKey: HOST_KEY },
        })
        // The first go of a run starts its engine, stopped as asked or not.
        expect(fake.engine.asks).toMatchObject([
          { name: "devbox", start: true, was: undefined },
        ])
        expect(yield* hosts.signed(hello(HOST_KEY))).toBe(
          `signed:${hello(HOST_KEY)}`
        )
        expect(yield* hosts.signed(hello("o".repeat(43)))).toBeUndefined()
        expect(yield* hosts.signed("pay Bob")).toBeUndefined()
        expect((yield* hosts.current)[0]).toEqual({
          name: "devbox",
          ...DEVBOX_AT,
          hostKey: HOST_KEY,
          state: "live",
          build: null,
          version: null,
          own: { build: "def456", version: "0.1.0-dev.1" },
          route: "ssh",
        })
        yield* until(() => logged.includes("banda: devbox is live, by ssh"))
      }).pipe(Effect.scoped, Effect.provide(hostsOn(fake)))
      // Quitting Banda, it is heard no more.
      expect(fake.engine.asks.map(({ heard }) => heard)).toEqual([false])
    }),
  20_000
)

it.live(
  "what the engine says of a machine it brought is the engine's to keep: main keeps the host key it proved with its row and no pairing, and asks it by what the engine handed this device there, which an engine from before would be asked by (#3045, 4c-2b)",
  () =>
    Effect.gen(function* () {
      const fake = fakeHosts()
      const proved = join(fake.dir, "host-keys.json")
      const asked = () => fake.engine.asks.at(-1)!
      const on = () => hostsOn(fake, {}, DEVBOX_TOML, KEY, proved)
      yield* Effect.gen(function* () {
        const hosts = yield* Hosts
        yield* hosts.address("devbox")
        expect(asked().was).toBeUndefined()
        expect(JSON.parse(readFileSync(proved, "utf8"))).toEqual({
          [HOST_KEY]: "devbox",
        })
        expect(existsSync(join(fake.dir, "host-doors.json"))).toBe(false)
      }).pipe(Effect.scoped, Effect.provide(on()))
      yield* Effect.gen(function* () {
        const hosts = yield* Hosts
        // The engine hands what it brought: that row, asked anew by it.
        const handed = {
          name: "devbox",
          host_key: HOST_KEY,
          door: "http://127.0.0.1:9",
          device: "device-1",
        }
        yield* hosts.hand([handed])
        yield* until(() => asked().was !== undefined)
        expect(asked().was).toEqual({ host_key: HOST_KEY, device: "device-1" })
        // An engine that starts again is asked by the ID handed since, on
        // the hold there is (#5208).
        yield* hosts.hand([{ ...handed, device: "device-2" }])
        expect(asked()).toMatchObject({
          heard: true,
          was: { device: "device-1" },
        })
        asked().end()
        yield* until(() => asked().was?.device === "device-2")
        expect((yield* hosts.current).map(({ name }) => name)).toEqual([
          "devbox",
        ])
      }).pipe(Effect.scoped, Effect.provide(on()))
    }),
  20_000
)

it.live(
  "what main kept of each machine before goes to this machine's engine once, with its row's roads, and its host key with its row: a row with a door and no ssh leaves hosts.toml once the engine handed it, one with ssh or a relay alone stays, away until handed, and host-doors.json stays as it was, so a Stable gone back to finds each (#3045, 4c-2b)",
  () =>
    Effect.gen(function* () {
      const fake = fakeHosts()
      const proved = join(fake.dir, "host-keys.json")
      const doors = join(fake.dir, "host-doors.json")
      const marker = join(fake.dir, "host-doors.moved")
      const file = join(fake.dir, "hosts.toml")
      const harbor = "https://harbor.tail1234.ts.net"
      const relay = "https://relay.example"
      const [h, d, f] = ["a", "b", "c"].map((one) => one.repeat(43))
      const kept = JSON.stringify({
        [harbor]: { hostKey: h, device: "dev-h" },
        devbox: {
          hostKey: d,
          device: "dev-d",
          door: "https://devbox.x.ts.net",
        },
        far: { hostKey: f, device: "dev-f" },
      })
      writeFileSync(doors, kept)
      const toml = [
        DEVBOX_TOML,
        `[[hosts]]\nname = "harbor"\ndoor = "${harbor}"\n`,
        `[[hosts]]\nname = "far"\nrelay = "${relay}"\n`,
      ].join("\n")
      const roads: Roads = new Map()
      const on = (text: string, times: Partial<Times> = {}) =>
        hostsOn(fake, times, text, KEY, proved, undefined, roads)
      /** The pairing a window before 4c-2b finds of `row` (`doorKept` at
       * Stable 0.3159), from what is on disk now. */
      const before = (row: Listed) => {
        const was = JSON.parse(readFileSync(doors, "utf8")) as Record<
          string,
          { hostKey: string }
        >
        return (
          was[row.ssh ?? row.door ?? row.name] ??
          (row.door === undefined ? undefined : was[row.door]) ??
          (row.relay === undefined ? undefined : was[row.name])
        )
      }
      // Not handed back in time: harbor's row stays, and so does the move.
      yield* Effect.gen(function* () {
        yield* Hosts
        yield* until(() => roads.has(h) && roads.has(f))
        yield* Effect.sleep(400)
        expect(readFileSync(file, "utf8")).toContain("harbor")
        expect(existsSync(marker)).toBe(false)
      }).pipe(Effect.scoped, Effect.provide(on(toml, { answer: 100 })))
      yield* Effect.gen(function* () {
        const hosts = yield* Hosts
        // Its key kept, one not handed yet is away until it is.
        const far = yield* hosts.changes.pipe(
          Stream.map((now) => now.find((one) => one.name === "far")),
          Stream.filter((one) => one?.state === "away"),
          Stream.runHead,
          Effect.map(Option.getOrThrow)
        )
        expect(far).toMatchObject({
          why: NOT_FOUND_YET,
        })
        yield* until(() => roads.has(h))
        yield* hosts.hand([
          { name: "harbor", host_key: h, door: harbor, device: "dev-h" },
          { name: "far", host_key: f, relay, device: "dev-f" },
        ])
        yield* until(() => existsSync(marker))
        expect(readFileSync(file, "utf8")).not.toContain("harbor")
        expect(roads.get(h)).toMatchObject({ door: harbor })
        expect(roads.get(d)).toMatchObject({ door: "https://devbox.x.ts.net" })
        expect(roads.get(f)).toMatchObject({ relay })
        expect(JSON.parse(readFileSync(proved, "utf8"))).toMatchObject({
          [h]: harbor,
          [d]: "devbox",
          [f]: "far",
        })
        // Written no more, and read as a Stable from before reads it: the
        // rows it reaches by still find their pairings.
        expect(readFileSync(doors, "utf8")).toBe(kept)
        const rows = hostsOf(readFileSync(file, "utf8")).hosts
        expect(rows.map(({ name }) => name)).toEqual(["devbox", "far"])
        for (const row of rows) expect(before(row)).toBeDefined()
        // The door's machine is the engine's handed one from then on.
        expect((yield* hosts.current).map(({ name }) => name)).toEqual([
          "devbox",
          "far",
          "harbor",
        ])
      }).pipe(Effect.scoped, Effect.provide(on(readFileSync(file, "utf8"))))
      // Done once: a third start hands nothing.
      roads.clear()
      yield* Effect.gen(function* () {
        yield* Hosts
        yield* Effect.sleep(200)
        expect(roads.size).toBe(0)
      }).pipe(Effect.scoped, Effect.provide(on(readFileSync(file, "utf8"))))
    }),
  20_000
)

it.live(
  "the move counts a row refused for good as done, which stays as it is, and tries one the engine did not take again at the next start (#3045, 4c-2b)",
  () =>
    Effect.gen(function* () {
      const fake = fakeHosts()
      const proved = join(fake.dir, "host-keys.json")
      const marker = join(fake.dir, "host-doors.moved")
      const file = join(fake.dir, "hosts.toml")
      const [g, o] = ["g", "o"].map((one) => one.repeat(43))
      const [gone, old] = ["https://gone.x.ts.net", "https://old.x.ts.net"]
      writeFileSync(
        join(fake.dir, "host-doors.json"),
        JSON.stringify({
          [gone]: { hostKey: g, device: "dev-g" },
          [old]: { hostKey: o, device: "dev-o" },
        })
      )
      const toml = [
        `[[hosts]]\nname = "gone"\ndoor = "${gone}"\n`,
        `[[hosts]]\nname = "old"\ndoor = "${old}"\n`,
      ].join("\n")
      const roads: Roads = new Map([
        [g, { refuses: "conflict" }],
        [o, { refuses: "not_found" }],
      ])
      const on = () => hostsOn(fake, {}, toml, KEY, proved, undefined, roads)
      yield* Effect.gen(function* () {
        yield* Hosts
        yield* until(() =>
          logged.some((one) => one.includes("did not take old"))
        )
        yield* Effect.sleep(200)
        expect(existsSync(marker)).toBe(false)
      }).pipe(Effect.scoped, Effect.provide(on()))
      // The engine takes it now: done, and the one refused stays.
      roads.set(o, {})
      yield* Effect.gen(function* () {
        const hosts = yield* Hosts
        yield* until(() => roads.get(o)?.door === old)
        yield* hosts.hand([
          { name: "old", host_key: o, door: old, device: "dev-o" },
        ])
        yield* until(() => existsSync(marker))
        expect(
          hostsOf(readFileSync(file, "utf8")).hosts.map(({ name }) => name)
        ).toEqual(["gone"])
      }).pipe(Effect.scoped, Effect.provide(on()))
    }),
  20_000
)

it.live(
  "an ssh host's pairing kept before is what the engine brings it as, read only, until the move is done; a host-doors.json Banda did not write is none, said once (#3045, 4c-2b)",
  () =>
    Effect.gen(function* () {
      const fake = fakeHosts()
      const proved = join(fake.dir, "host-keys.json")
      const doors = join(fake.dir, "host-doors.json")
      const marker = join(fake.dir, "host-doors.moved")
      const kept = JSON.stringify({
        devbox: { hostKey: HOST_KEY, device: "device-1" },
      })
      writeFileSync(doors, kept)
      const on = () => hostsOn(fake, {}, DEVBOX_TOML, KEY, proved)
      const asked = () => fake.engine.asks.at(-1)!
      yield* Effect.gen(function* () {
        const hosts = yield* Hosts
        yield* hosts.address("devbox")
        expect(fake.engine.asks[0]!.was).toEqual({
          host_key: HOST_KEY,
          device: "device-1",
        })
        yield* until(() => existsSync(marker))
        expect(readFileSync(doors, "utf8")).toBe(kept)
      }).pipe(Effect.scoped, Effect.provide(on()))
      yield* Effect.gen(function* () {
        const hosts = yield* Hosts
        yield* hosts.address("devbox")
        expect(asked().was).toBeUndefined()
      }).pipe(Effect.scoped, Effect.provide(on()))
      // Not as Banda wrote it: none, and no pairing is read.
      const other = fakeHosts()
      writeFileSync(
        join(other.dir, "host-doors.json"),
        JSON.stringify({ devbox: { hostKey: "short" } })
      )
      yield* Effect.gen(function* () {
        const hosts = yield* Hosts
        yield* hosts.address("devbox")
        expect(other.engine.asks.at(-1)!.was).toBeUndefined()
        expect(
          logged.filter((one) => one.includes("is not as Banda wrote it"))
        ).toHaveLength(1)
      }).pipe(
        Effect.scoped,
        Effect.provide(
          hostsOn(
            other,
            {},
            DEVBOX_TOML,
            KEY,
            join(other.dir, "host-keys.json")
          )
        )
      )
    }),
  20_000
)

it.live(
  "a machine brought that says the host key another row proved here is refused, though this machine's engine does not know that row yet, and nothing of it is kept",
  () =>
    Effect.gen(function* () {
      const door = "https://arc.example"
      // Kept by its door too, as before it was given that ssh address.
      const relayed = DEVBOX_TOML.replace(
        `ssh = "devbox"`,
        `ssh = "box"\nrelay = "https://relay.example.net"`
      )
      for (const [by, row, says] of [
        ["arc", `ssh = "arc"`, DEVBOX_TOML],
        [door, `ssh = "nowhere"\ndoor = "${door}"`, DEVBOX_TOML],
        // By its address, which is the name of the one that says it.
        ["devbox", `ssh = "devbox"`, relayed],
      ] as const) {
        const fake = fakeHosts()
        const proved = join(fake.dir, "host-keys.json")
        const doors = join(fake.dir, "host-doors.json")
        writeFileSync(proved, JSON.stringify({ [HOST_KEY]: by }))
        const rows = `${says}\n[[hosts]]\nname = "arc"\n${row}\n`
        yield* Effect.gen(function* () {
          const hosts = yield* Hosts
          yield* until(() =>
            fake.engine.asks.some((one) => one.name === "devbox")
          )
          yield* reaches((host) => host.state === "refused")
          const [devbox] = yield* hosts.current
          expect(devbox).toMatchObject({
            name: "devbox",
            state: "refused",
            why: ANOTHERS,
          })
          expect(yield* hosts.addressNow("devbox")).toBeUndefined()
          expect(
            existsSync(doors) && readFileSync(doors, "utf8")
          ).not.toContain("devbox")
          // Let go of meanwhile, and asked again, as the other row may go.
          const asks = () =>
            fake.engine.asks.filter((one) => one.name === "devbox").length
          yield* until(() => asks() > 1)
        }).pipe(
          Effect.scoped,
          Effect.provide(hostsOn(fake, { refused: 50 }, rows, KEY, proved))
        )
      }
    }),
  20_000
)

it.live(
  "a machine this machine's engine refused for the key another row proved is the engine's to ask again: it is heard on, and live once the engine says so",
  () =>
    Effect.gen(function* () {
      const fake = fakeHosts({ brings: [[refusedBy(ANOTHERS)]] })
      yield* Effect.gen(function* () {
        const hosts = yield* Hosts
        yield* reaches((host) => host.state === "refused")
        expect((yield* hosts.current)[0]).toMatchObject({ why: ANOTHERS })
        fake.engine.asks[0]!.say(broughtLive("devbox", 0))
        yield* reaches((host) => host.state === "live")
        expect(fake.engine.asks).toHaveLength(1)
      }).pipe(Effect.scoped, Effect.provide(hostsOn(fake)))
    }),
  20_000
)

it.live(
  "a machine's host key is its row's as soon as the engine says it, before it is live: the same machine handed meanwhile is that row, not a second one",
  () =>
    Effect.gen(function* () {
      const said: Held = {
        reach: { state: "connecting" },
        host_key: HOST_KEY,
      }
      const fake = fakeHosts({ brings: [[said]] })
      const proved = join(fake.dir, "host-keys.json")
      yield* Effect.gen(function* () {
        const hosts = yield* Hosts
        yield* until(() => existsSync(proved))
        expect(JSON.parse(readFileSync(proved, "utf8"))).toEqual({
          [HOST_KEY]: "devbox",
        })
        yield* hosts.hand([
          {
            name: "harbor",
            host_key: HOST_KEY,
            door: "https://harbor.tail1.ts.net",
            device: "d-1",
          },
        ])
        expect((yield* hosts.current).map(({ name }) => name)).toEqual([
          "devbox",
        ])
      }).pipe(
        Effect.scoped,
        Effect.provide(hostsOn(fake, {}, undefined, KEY, proved))
      )
    }),
  20_000
)

/** A machine's door as the tailnet serves it, here on loopback: a
 * WebSocket whose first frame is its challenge, for `hostKey`, until
 * closed. Another machine answers there once its `now` is another's. */
const doorOf = (hostKey: string | { now: string }) => {
  const key = typeof hostKey === "string" ? { now: hostKey } : hostKey
  return Effect.acquireRelease(
    Effect.callback<Server>((resume) => {
      const server = createServer((socket) => {
        socket.once("data", (asked) => {
          const nonce = /sec-websocket-key: (\S+)/i.exec(String(asked))?.[1]
          // Asked for no socket, it says its line, as a door does.
          if (nonce === undefined) {
            const line = `Banda on arc · ${key.now}\n`
            return socket.end(
              `HTTP/1.1 200 OK\r\ncontent-type: text/plain\r\ncontent-length: ${Buffer.byteLength(line)}\r\nconnection: close\r\n\r\n${line}`
            )
          }
          const accept = createHash("sha1")
            .update(`${nonce}258EAFA5-E914-47DA-95CA-C5AB0DC85B11`)
            .digest("base64")
          const frame = Buffer.from(
            JSON.stringify({ type: "challenge", host_key: key.now })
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
}

it.live(
  "this machine woke: a machine that is away is asked for again at once, and no engine stopped there is started; so is one the Person tries again; a live one stays as it is",
  () =>
    Effect.gen(function* () {
      const gone = awayBy("ssh could not reach devbox")
      const fake = fakeHosts({
        brings: [[gone], [gone], [broughtLive("devbox", 2)]],
      })
      const starts = () => fake.engine.asks.map(({ start }) => start)
      yield* Effect.gen(function* () {
        const hosts = yield* Hosts
        expect(yield* reaches((host) => host.state === "away")).toMatchObject({
          why: "ssh could not reach devbox",
        })
        yield* hosts.woke
        yield* until(() => fake.engine.asks.length === 2)
        yield* reaches((host) => host.state === "away")
        yield* hosts.start("devbox")
        yield* reaches((host) => host.state === "live")
        expect(starts()).toEqual([true, false, false])
        expect(fake.engine.asks.map(({ heard }) => heard)).toEqual([
          false,
          false,
          true,
        ])
        yield* hosts.woke
        yield* hosts.start("devbox")
        yield* Effect.sleep(100)
        expect(fake.engine.asks).toHaveLength(3)
      }).pipe(Effect.scoped, Effect.provide(hostsOn(fake)))
    }),
  20_000
)

it.live(
  "the address is forgotten the moment the engine says the machine is away, and comes back with the one it says next; its hold ended, it is asked for again",
  () =>
    Effect.gen(function* () {
      const fake = fakeHosts()
      yield* Effect.gen(function* () {
        const hosts = yield* Hosts
        yield* hosts.address("devbox")
        const seen = yield* watched
        yield* until(() => seen.length === 1)
        const [asked] = fake.engine.asks
        asked!.say({ ...awayBy("its line ended"), host_key: HOST_KEY })
        expect(yield* reaches((host) => host.state === "away")).toEqual({
          name: "devbox",
          ...DEVBOX_AT,
          hostKey: HOST_KEY,
          state: "away",
          why: "its line ended",
        })
        expect(yield* hosts.addressNow("devbox")).toBeUndefined()
        // Live, then away at once: never live with the old address.
        yield* Effect.sleep(50)
        expect(seen.map((host) => host.state)).toEqual(["live", "away"])
        asked!.say(broughtLive("devbox", 7))
        expect((yield* hosts.address("devbox")).url).toBe(
          `ws://127.0.0.1:${portAt(7)}/ws`
        )
        expect(fake.engine.asks).toHaveLength(1)
        // This machine's engine stopped: away, and asked for again.
        asked!.end()
        expect(yield* reaches((host) => host.state === "away")).toMatchObject({
          why: "this machine's engine holds it no more",
        })
        yield* reaches((host) => host.state === "live")
        // It was live in this run: one stopped since is the Person's stop.
        expect(fake.engine.asks.map(({ start }) => start)).toEqual([
          true,
          false,
        ])
      }).pipe(Effect.scoped, Effect.provide(hostsOn(fake)))
    }),
  20_000
)

it.live(
  "an engine stopped there as asked leaves the host stopped and Banda running: asking for its address waits, and only starting it starts it",
  () =>
    Effect.gen(function* () {
      const fake = fakeHosts()
      yield* Effect.gen(function* () {
        const hosts = yield* Hosts
        yield* hosts.address("devbox")
        fake.engine.asks[0]!.say(STOPPED)
        yield* reaches((host) => host.state === "stopped")
        // Nothing starts the engine the Person stopped, nor does asking
        // where it listens, nor this machine waking.
        const asked = yield* Effect.forkScoped(hosts.address("devbox"))
        yield* hosts.woke
        yield* Effect.sleep(200)
        expect((yield* hosts.current)[0]!.state).toBe("stopped")
        expect(fake.engine.asks).toHaveLength(1)
        expect(asked.pollUnsafe()).toBeUndefined()
        expect(logged).toContain(
          "banda: devbox's engine stopped as asked; Banda starts it again when asked"
        )
        // Starting it does, and the one waiting gets its address.
        yield* hosts.start("devbox")
        expect(yield* Fiber.join(asked)).toHaveProperty("door")
        expect(fake.engine.asks.map(({ start }) => start)).toEqual([true, true])
        // Starting a live host does nothing; one not in hosts.toml fails.
        yield* hosts.start("devbox")
        yield* Effect.sleep(100)
        expect(fake.engine.asks).toHaveLength(2)
        const unknown = yield* Effect.flip(hosts.start("nowhere"))
        expect(unknown.message).toMatch(/no host "nowhere"/)
      }).pipe(Effect.scoped, Effect.provide(hostsOn(fake)))
    }),
  20_000
)

it.live(
  "a refused host is asked for again at once when asked: a read of a file's bytes takes the refusal there is, asking where it listens fails with the new one, and starting it goes past it",
  () =>
    Effect.gen(function* () {
      const fake = fakeHosts({ brings: [[refusedBy("no Banda found there")]] })
      yield* Effect.gen(function* () {
        const hosts = yield* Hosts
        expect(yield* reaches((host) => host.state === "refused")).toEqual({
          name: "devbox",
          ...DEVBOX_AT,
          state: "refused",
          why: "no Banda found there",
        })
        const read = yield* Effect.flip(hosts.addressWhenBack("devbox"))
        expect(read.message).toBe("devbox: no Banda found there")
        expect(fake.engine.asks).toHaveLength(1)
        const asked = yield* Effect.flip(hosts.address("devbox"))
        expect(asked.message).toBe("devbox: no Banda found there")
        expect(fake.engine.asks).toHaveLength(2)
        yield* hosts.start("devbox")
        yield* until(() => fake.engine.asks.length === 3)
        expect(fake.engine.asks.filter(({ heard }) => heard)).toHaveLength(1)
        const unknown = yield* Effect.flip(hosts.address("nowhere"))
        expect(unknown.message).toMatch(/no host "nowhere"/)
      }).pipe(Effect.scoped, Effect.provide(hostsOn(fake)))
    }),
  20_000
)

it.live(
  "Tailscale's sign-in link, as the engine says it, waits for the Person, and goes once ssh is in",
  () =>
    Effect.gen(function* () {
      const url = "https://login.tailscale.com/a/3c"
      const connecting = { reach: { state: "connecting" } } as const
      const fake = fakeHosts({ brings: [[{ ...connecting, sign_in: url }]] })
      yield* Effect.gen(function* () {
        expect(yield* reaches((host) => host.state === "signin")).toEqual({
          name: "devbox",
          ...DEVBOX_AT,
          state: "signin",
          url,
        })
        fake.engine.asks[0]!.say(connecting)
        const then = yield* reaches((host) => host.state !== "signin")
        expect(then.state).toBe("connecting")
        expect(fake.engine.asks).toHaveLength(1)
      }).pipe(Effect.scoped, Effect.provide(hostsOn(fake)))
    }),
  20_000
)

it.live(
  "a bad host in hosts.toml is logged and left out, and the good ones are reached",
  () =>
    Effect.gen(function* () {
      const fake = fakeHosts()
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
    const fake = fakeHosts()
    const none = Hosts.layer(join(fake.dir, "missing.toml"), {}).pipe(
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

it.live(
  "two machines handed under one name keep theirs as main starts again, handed in another order then (#5219)",
  () =>
    Effect.gen(function* () {
      const fake = fakeHosts()
      const arc = (letter: string) => ({
        name: "arc",
        host_key: letter.repeat(43),
        device: "01a26a4b-74ef-7520-9d2e-9398a04c3468",
        relay: "https://relay.example.net",
      })
      /** Main from its start, handed `list`: the hosts' names, in order. */
      const started = (list: ReturnType<typeof arc>[]) =>
        Hosts.use((hosts) =>
          Effect.andThen(hosts.hand([]), hosts.hand(list))
        ).pipe(
          Effect.andThen(names),
          Effect.scoped,
          Effect.provide(
            hostsOn(fake, {}, "", KEY, join(fake.dir, "host-keys.json"))
          )
        )
      expect(yield* started([arc("a"), arc("b")])).toEqual(["arc", "arc-2"])
      expect(yield* started([arc("b"), arc("a")])).toEqual(["arc-2", "arc"])
    })
)

const BOX2 = `[[hosts]]\nname = "box-2"\nssh = "box2"\n`

it.live(
  "hosts.toml applies as it changes: a host that comes is reached, one whose ssh or banda changed is reached again, one that goes is let go of",
  () =>
    Effect.gen(function* () {
      const fake = fakeHosts()
      const file = join(fake.dir, "hosts.toml")
      yield* Effect.gen(function* () {
        const hosts = yield* Hosts
        yield* hosts.address("devbox")
        const { of } = fake.engine
        const [first] = of("devbox")
        // A host comes, written as an editor writes, in steps.
        writeFileSync(file, `${DEVBOX_TOML}\n`)
        writeFileSync(file, `${DEVBOX_TOML}\n${BOX2}`)
        yield* named(["devbox", "box-2"])
        yield* hosts.address("box-2")
        expect(of("devbox")).toEqual([first])
        expect(logged).toContain(
          `banda: ${file}: box-2 is added; Banda reaches it`
        )
        // devbox's banda changes: the engine is asked for it anew, with the
        // row it has then.
        writeFileSync(
          file,
          `[[hosts]]\nname = "devbox"\nssh = "devbox"\n\n${BOX2}`
        )
        yield* until(() => of("devbox").length === 2)
        expect(first!.heard).toBe(false)
        yield* Hosts.use((hosts) => hosts.address("devbox"))
        expect(of("box-2")).toHaveLength(1)
        // devbox goes, and is heard no more; box-2 is as it was.
        writeFileSync(file, BOX2)
        yield* named(["box-2"])
        yield* until(() => !of("devbox")[1]!.heard)
        expect((yield* hosts.current)[0]!.state).toBe("live")
        expect(of("box-2")).toHaveLength(1)
        const gone = yield* Effect.flip(hosts.address("devbox"))
        expect(gone.message).toBe('There is no host "devbox" in hosts.toml.')
        // A file saved half-written leaves the hosts as they were.
        writeFileSync(file, `[[hosts]\nname = `)
        yield* until(() =>
          logged.some((line) => line.includes("the hosts stay as they were"))
        )
        expect(yield* names).toEqual(["box-2"])
        expect(of("box-2")).toHaveLength(1)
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
      const fake = fakeHosts({ brings: [[]] })
      yield* Effect.gen(function* () {
        const hosts = yield* Hosts
        const asked = yield* Effect.forkScoped(
          Effect.flip(hosts.address("devbox"))
        )
        yield* until(() => fake.engine.asks.length === 1)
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
      const fake = fakeHosts({ brings: [[]] })
      yield* Effect.gen(function* () {
        const hosts = yield* Hosts
        expect(yield* hosts.addressNow("devbox")).toBeUndefined()
        const waiting = yield* Effect.forkChild(hosts.addressWhenBack("devbox"))
        yield* until(() => fake.engine.asks.length === 1)
        fake.engine.asks[0]!.say(broughtLive("devbox", 0))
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
        fake.engine.asks[0]!.say(awayBy("its line ended"))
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
      const fake = fakeHosts()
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
        const [asked] = fake.engine.of("box2")
        yield* hosts.remove("box2", handedNot)
        expect(readFileSync(file, "utf8")).toBe(written)
        expect(yield* names).toEqual(["devbox"])
        expect(asked!.heard).toBe(false)
        expect(
          (yield* Effect.flip(hosts.remove("box2", handedNot))).message
        ).toBe("This machine is not in your list any more.")
      }).pipe(Effect.scoped, Effect.provide(hostsOn(fake, {}, written)))
    }),
  20_000
)

it.live(
  "a host's address changed over the bridge is written in place and reached again at it; an empty banda is none",
  () =>
    Effect.gen(function* () {
      const fake = fakeHosts()
      const file = join(fake.dir, "hosts.toml")
      const written = `# mine\n\n${DEVBOX_TOML.replace('ssh = "devbox"', 'ssh = "devbox"  # home')}`
      yield* Effect.gen(function* () {
        const hosts = yield* Hosts
        const first = yield* hosts.address("devbox")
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
        // Reached again at once, as the row is now.
        expect(yield* hosts.address("devbox")).not.toEqual(first)
        expect(fake.engine.asks.map(({ heard }) => heard)).toEqual([
          false,
          true,
        ])
        expect(
          (yield* Effect.flip(hosts.set("nowhere", { ssh: "x" }))).message
        ).toBe('There is no host "nowhere" in hosts.toml.')
        expect(yield* names).toEqual(["devbox"])
      }).pipe(Effect.scoped, Effect.provide(hostsOn(fake, {}, written)))
    }),
  20_000
)

it.live(
  "Test is this machine's engine's, with this window's own build beside the one found; an address Banda refuses is asked of no ssh",
  () =>
    Effect.gen(function* () {
      const found = {
        state: "found",
        system: "Arch Linux",
        named: { name: "pi5", icon: "router" },
        banda: { build: "abc123", version: "0.1.0-dev.2" },
        engine: null,
      } as const
      const away = { state: "away", why: "ssh could not reach pi5" } as const
      const fake = fakeHosts({
        bySsh: {
          test: ({ banda }) =>
            Effect.succeed(banda === undefined ? found : away),
        },
      })
      const { asked } = fake.engine.bySsh
      yield* Effect.gen(function* () {
        const hosts = yield* Hosts
        expect(yield* hosts.test("roma@pi5", undefined)).toEqual({
          ...found,
          own: { build: "def456", version: "0.1.0-dev.1" },
        })
        expect(yield* hosts.test("pi5", "/opt/banda")).toEqual(away)
        expect(asked).toEqual([
          ["test", { ssh: "roma@pi5" }],
          ["test", { ssh: "pi5", banda: "/opt/banda" }],
        ])
        const refused: Effect.Effect<unknown, Refused>[] = [
          hosts.test("-oProxyCommand=x", undefined),
          hosts.test("pi5 -v", undefined),
          hosts.install("-oProxyCommand=x", () => {}),
        ]
        for (const one of refused)
          expect((yield* Effect.flip(one)).message).toMatch(/`ssh` is not/)
        expect(asked).toHaveLength(2)
        expect(yield* names).toEqual([])
      }).pipe(Effect.scoped, Effect.provide(hostsOn(fake, {}, "")))
    }),
  20_000
)

it.live(
  "Stop Banda is this machine's engine's, by the row's name: while Agents work it stops nothing unless forced, and once stopped the host shows stopped",
  () =>
    Effect.gen(function* () {
      const fake = fakeHosts({
        bySsh: {
          stop: ({ force }) => Effect.succeed(force ? "stopped" : "working"),
        },
      })
      yield* Effect.gen(function* () {
        const hosts = yield* Hosts
        yield* hosts.address("devbox")
        expect(yield* hosts.stop("devbox", false)).toBe("working")
        expect((yield* hosts.current)[0]!.state).toBe("live")
        expect(yield* hosts.stop("devbox", true)).toBe("stopped")
        expect(fake.engine.bySsh.asked).toEqual([
          ["stop", { name: "devbox", force: false }],
          ["stop", { name: "devbox", force: true }],
        ])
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
      const gone = awayBy("the forward to devbox ended before it answered")
      const fake = fakeHosts({ brings: [[{ ...gone, host_key: HOST_KEY }]] })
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
        const tries = fake.engine.asks.length
        yield* Effect.sleep(700)
        expect(fake.engine.asks).toHaveLength(tries)
        expect((yield* hosts.current)[0]!.state).toBe("stopped")
        expect(logged).toContain(
          "banda: devbox's engine stopped as asked; Banda starts it again when asked"
        )
        // Stopped again, it stays as it is.
        expect(yield* hosts.stop("devbox", false)).toBe("stopped")
        expect(fake.engine.asks).toHaveLength(tries)
        // Starting it tries again at once.
        yield* hosts.start("devbox")
        yield* until(() => fake.engine.asks.length > tries)
        yield* reaches((host) => host.state === "away")
      }).pipe(Effect.scoped, Effect.provide(hostsOn(fake)))
    }),
  20_000
)

it.live("the suggestions leave out the machines hosts.toml reaches", () =>
  Effect.gen(function* () {
    const fake = fakeHosts({ brings: [[]] })
    const config = join(fake.dir, "ssh_config")
    writeFileSync(config, "Host devbox pi5 *\n")
    const layer = Hosts.layer(join(fake.dir, "hosts.toml"), {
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

it.live(
  "Install says each line its engine hears once, then the version in place, or why none is",
  () =>
    Effect.gen(function* () {
      const path = "/home/r/.local/share/banda-dev/engine/0.1.0-dev.1"
      const ended = {
        state: "installed",
        version: "0.1.0-dev.1",
        path,
      } as const
      const says: Record<string, Installing[]> = {
        devbox: [
          { lines: [] },
          { lines: ["machine linux x86_64 Ubuntu"] },
          // Two at once, as a quick machine's come.
          { lines: ["machine linux x86_64 Ubuntu", "version 1", "checked x"] },
          {
            lines: ["machine linux x86_64 Ubuntu", "version 1", "checked x"],
            ended,
          },
        ],
        riscv: [
          {
            lines: [],
            ended: { state: "failed", why: "no Banda for riscv64" },
          },
        ],
      }
      const fake = fakeHosts({
        // Heard on, as the engine's own is, past its end.
        bySsh: {
          install: (ssh) =>
            Stream.concat(
              Stream.fromIterable(says[ssh] ?? []),
              says[ssh] ? Stream.never : Stream.empty
            ),
        },
      })
      yield* Effect.gen(function* () {
        const hosts = yield* Hosts
        const told: string[] = []
        expect(
          yield* hosts.install("devbox", (line) => told.push(line))
        ).toEqual({ version: "0.1.0-dev.1", path })
        expect(told).toEqual([
          "machine linux x86_64 Ubuntu",
          "version 1",
          "checked x",
        ])
        const why = (ssh: string) =>
          Effect.map(
            Effect.flip(hosts.install(ssh, () => {})),
            ({ message }) => message
          )
        expect(yield* why("riscv")).toBe("no Banda for riscv64")
        expect(yield* why("gone")).toBe(
          "Banda on this machine restarted meanwhile. Try again."
        )
        yield* hosts.cancelInstall("devbox")
        expect(fake.engine.bySsh.asked.at(-1)).toEqual([
          "cancelInstall",
          "devbox",
        ])
      }).pipe(Effect.scoped, Effect.provide(hostsOn(fake, {}, "")))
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
      const fake = fakeHosts()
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
      }).pipe(Effect.scoped, Effect.provide(hostsOn(fake, {}, "")))
    }).pipe(Effect.scoped),
  20_000
)

it.live(
  "an invitation's link at a relay: this machine's engine dials the key it names there, the line at the port it answers is read, and a door of another key is refused and a relay's refusal is said with this device's key in hex, but no key where it is the invitation it does not know (ADR 0177, decisions 5 and 6; #5168)",
  () =>
    Effect.gen(function* () {
      const key = "r".repeat(43)
      const other = "o".repeat(43)
      const server = yield* lineOf(`Banda on arc · ${key}\n`)
      const { port } = server.address() as AddressInfo
      const relay = yield* relayOf
      const refusing = yield* relayOf
      const unknowing = yield* relayOf
      const dialled: string[] = []
      const dial = (hostKey: string, relay: string, by?: DialBy) =>
        Effect.sync(() => {
          dialled.push(`${hostKey}@${relay}#${by?.pass}`)
          if (relay === unknowing)
            return { refused: "It takes no such invitation.", invitation: true }
          return relay === refusing
            ? { refused: "refuses.example refuses this device" }
            : { port }
        })
      const fake = fakeHosts()
      yield* Effect.gen(function* () {
        const hosts = yield* Hosts
        expect(yield* hosts.door(relay, invitedBy(key))).toEqual({
          name: "arc",
          hostKey: key,
          key: KEY.public,
          device: hostname(),
          at: `http://127.0.0.1:${port}`,
        })
        // Its secret goes to this machine's engine's dial alone, which
        // dials by the pass it makes (#4960).
        expect(dialled).toEqual([`${key}@${relay}#${SECRET}`])
        const wrong = yield* Effect.flip(hosts.door(relay, invitedBy(other)))
        expect(wrong.message).toContain(
          "not the machine that made this invitation"
        )
        // Its words, and this device's key in the hex the relay's
        // list takes: the same bytes as its base64url.
        const refused = yield* hosts.door(refusing, invitedBy(key))
        expect(refused).toEqual({
          refused: "refuses.example refuses this device",
          key: Buffer.from(KEY.public, "base64url").toString("hex"),
        })
        const unknown = yield* Effect.flip(
          hosts.door(unknowing, invitedBy(key))
        )
        expect(unknown.message).toBe("It takes no such invitation.")
        // With no invitation, a relay is no door; and an address where
        // neither a door nor a relay answers, as a door asleep, is
        // dialled as none.
        const bare = yield* Effect.flip(hosts.door(relay))
        expect(bare.message).toBe(`Nothing answers at ${relay}.`)
        const asleep = yield* Effect.flip(
          hosts.door("http://127.0.0.1:9", invitedBy(key))
        )
        expect(asleep.message).toBe("Nothing answers at http://127.0.0.1:9.")
        expect(dialled.length).toBe(4)
      }).pipe(
        Effect.scoped,
        Effect.provide(hostsOn(fake, {}, "", KEY, undefined, dial))
      )
    }).pipe(Effect.scoped),
  20_000
)

it.live(
  "a second invitation pairs a window again in the same row, whether its machine's door revoked it or only the relay refused it",
  () =>
    Effect.gen(function* () {
      const door = yield* doorOf(HOST_KEY)
      const { port } = door.address() as AddressInfo
      const direct = `http://127.0.0.1:${port}`
      const relay = yield* relayOf
      for (const [at, removed, early, as, during] of [
        [relay, false],
        [relay, true],
        [relay, true, true],
        [relay, true, false, "from-hold"],
        [direct, true],
        [relay, true, false, undefined, "first"],
        [relay, true, false, undefined, "third"],
      ] as const) {
        const fake = fakeHosts()
        const proved = join(fake.dir, "host-keys.json")
        writeFileSync(proved, JSON.stringify({ [HOST_KEY]: "arc" }))
        const file = join(fake.dir, "hosts.toml")
        const toml = `[[hosts]]
name = "arc"
relay = "${relay}"
`
        const roads: Roads = new Map([[HOST_KEY, { relay, removed, as }]])
        const answer = yield* Deferred.make<void>()
        let pending = false
        const dial = (_key: string, _relay: string, by?: DialBy) =>
          Effect.gen(function* () {
            if (pending) yield* Deferred.await(answer)
            return roads.get(HOST_KEY)?.handedDevice === "second" || by?.pass
              ? { port }
              : { refused: "the same words" }
          })
        yield* Effect.gen(function* () {
          const hosts = yield* Hosts
          yield* hosts.hand([
            { name: "arc", host_key: HOST_KEY, device: "first", relay },
          ])
          yield* reaches((host) => host.state === "refused")
          const link = invitedBy(HOST_KEY)
          // A bare address renews no row whose machine did not prove that
          // it removed this device.
          if (!removed) {
            yield* addedAlready(hosts.door(direct))
          }
          const others = yield* Effect.flip(
            hosts.door(relay, invitedBy("b".repeat(43)))
          )
          expect(others.message).not.toContain("added already")
          yield* hosts.door(at, link)
          const machine = {
            name: "New name",
            hostKey: HOST_KEY,
            device: "second",
            door: at,
          }
          const wrong = yield* Effect.flip(
            hosts.join(
              { ...machine, hostKey: "b".repeat(43) },
              Effect.die("another machine")
            )
          )
          expect(wrong.message).toContain("ask")
          if (early) {
            // The engine has the pairing before the page returns it.
            // A new go already started, but has not yet answered.
            pending = true
            yield* hosts.hand([
              { name: "arc", host_key: HOST_KEY, device: "second", relay },
            ])
            yield* hosts.start("arc")
            yield* reaches((host) => host.state === "connecting")
            yield* addedAlready(
              hosts.join({ ...machine, device: "stale" }, Effect.die("stale"))
            )
          }
          if (during) {
            // A new list while network.hand is pending can refresh
            // this same pairing or already carry a still newer one.
            roads.get(HOST_KEY)!.whileHanding = hosts.hand([
              { name: "arc", host_key: HOST_KEY, device: during, relay },
              {
                name: "other",
                host_key: "c".repeat(43),
                device: "more",
                relay,
              },
            ])
          }
          const row = yield* hosts.join(machine, Effect.die("a new row"))
          expect(row).toMatchObject({ name: "arc", renewed: true })
          expect(roads.get(HOST_KEY)?.handedDevice).toBe("second")
          yield* Deferred.succeed(answer, undefined)
          yield* reaches((host) => host.state === "live")
          expect(yield* hosts.addressNow("arc")).toMatchObject({
            door: {
              device: as ?? (during === "third" ? "third" : "second"),
              hostKey: HOST_KEY,
            },
          })
          expect(readFileSync(file, "utf8")).toEqual(toml)
          expect(roads.get(HOST_KEY)?.relay).toBe(relay)
          yield* addedAlready(hosts.door(at, link))
        }).pipe(
          Effect.scoped,
          Effect.provide(hostsOn(fake, {}, toml, KEY, proved, dial, roads))
        )
      }
    }).pipe(Effect.scoped),
  20000
)

it.live(
  "an invitation of a machine that is away renews its row, and is not wasted where the row comes back live or is first handed meanwhile; a row another machine's door took the address of is not that machine's (#5166)",
  () =>
    Effect.gen(function* () {
      const door = yield* doorOf(HOST_KEY)
      const direct = `http://127.0.0.1:${(door.address() as AddressInfo).port}`
      const relay = yield* relayOf
      const roads: Roads = new Map([[HOST_KEY, { relay }]])
      let there = false
      const dial = (_key: string, _relay: string, by?: DialBy) =>
        Effect.succeed(
          there || by?.pass
            ? { port: Number(new URL(direct).port) }
            : { refused: "away" }
        )
      const fake = fakeHosts()
      const proved = join(fake.dir, "host-keys.json")
      writeFileSync(proved, JSON.stringify({ [HOST_KEY]: "arc" }))
      const toml = `[[hosts]]
name = "arc"
relay = "${relay}"
`
      yield* Effect.gen(function* () {
        const hosts = yield* Hosts
        const said = [
          { name: "arc", host_key: HOST_KEY, device: "first", relay },
        ]
        yield* hosts.hand(said)
        yield* reaches((host) => host.state === "refused")
        yield* hosts.door(relay, invitedBy(HOST_KEY))
        there = true
        yield* hosts.start("arc")
        yield* reaches((host) => host.state === "live")
        // The machine had this device still, and says the ID it has.
        const row = yield* hosts.join(
          { name: "arc", hostKey: HOST_KEY, device: "first", door: relay },
          Effect.die("a new row")
        )
        expect(row.name).toBe("arc")
        expect(roads.get(HOST_KEY)?.handedDevice).toBe("first")
      }).pipe(
        Effect.scoped,
        Effect.provide(hostsOn(fake, {}, toml, KEY, proved, dial, roads))
      )
      // Pasted as Banda starts, before its engine said what it was handed.
      there = false
      const early = fakeHosts()
      const known = join(early.dir, "host-keys.json")
      writeFileSync(known, JSON.stringify({ [HOST_KEY]: "arc" }))
      yield* Effect.gen(function* () {
        const hosts = yield* Hosts
        yield* hosts.door(relay, invitedBy(HOST_KEY))
        yield* hosts.hand([
          { name: "arc", host_key: HOST_KEY, device: "first", relay },
        ])
        const row = yield* hosts.join(
          { name: "arc", hostKey: HOST_KEY, device: "second", door: relay },
          Effect.die("a new row")
        )
        expect(row.name).toBe("arc")
        expect(roads.get(HOST_KEY)?.handedDevice).toBe("second")
        // And the reverse: its engine starts again as the page asks there.
        yield* hosts.hand([])
        yield* hosts.hand([
          { name: "arc", host_key: HOST_KEY, device: "second", relay },
        ])
        yield* reaches((host) => host.state !== "live")
        yield* hosts.door(relay, invitedBy(HOST_KEY))
        yield* hosts.hand([])
        yield* hosts.join(
          { name: "arc", hostKey: HOST_KEY, device: "third", door: relay },
          Effect.die("a new row")
        )
        expect(roads.get(HOST_KEY)?.handedDevice).toBe("third")
      }).pipe(
        Effect.scoped,
        Effect.provide(hostsOn(early, {}, toml, KEY, known, dial, roads))
      )
      // The row at this address is of a machine that proved another key.
      const other = fakeHosts()
      const keys = join(other.dir, "host-keys.json")
      // Nor is it where its address was this machine's before the other's.
      for (const before of [{}, { [HOST_KEY]: direct }]) {
        writeFileSync(
          keys,
          JSON.stringify({ ...before, ["b".repeat(43)]: direct })
        )
        yield* Effect.gen(function* () {
          const hosts = yield* Hosts
          const no = yield* Effect.flip(hosts.door(direct, invitedBy(HOST_KEY)))
          expect(no.message).toContain("added already")
        }).pipe(
          Effect.scoped,
          Effect.provide(
            hostsOn(
              other,
              {},
              `[[hosts]]\nname = "old"\ndoor = "${direct}"\n`,
              KEY,
              keys
            )
          )
        )
      }
    }).pipe(Effect.scoped),
  20000
)

it.live(
  "a row reached through its relay that is given an ssh address stays that machine's one row, and is renewed there (#5194, #5166)",
  () =>
    Effect.gen(function* () {
      const relay = yield* relayOf
      const door = yield* doorOf(HOST_KEY)
      const { port } = door.address() as AddressInfo
      let there = true
      const dial = (_key: string, _relay: string, by?: DialBy) =>
        Effect.sync(() =>
          there || by?.pass ? { port } : { refused: "not let in" }
        )
      const roads: Roads = new Map([[HOST_KEY, { relay }]])
      const fake = fakeHosts({ brings: [[awayBy("ssh could not reach it")]] })
      const file = join(fake.dir, "hosts.toml")
      const proved = join(fake.dir, "host-keys.json")
      // Another machine was at that address before.
      const before = { [HOST_KEY]: "arc", ["b".repeat(43)]: "nowhere" }
      writeFileSync(proved, JSON.stringify(before))
      const toml = `[[hosts]]\nname = "arc"\nrelay = "${relay}"\n`
      const handed = { name: "Arc", host_key: HOST_KEY, relay, device: "first" }
      yield* Effect.gen(function* () {
        const hosts = yield* Hosts
        yield* hosts.hand([handed])
        yield* reaches((host) => host.state === "live")
        there = false
        yield* hosts.set("arc", { ssh: "nowhere" })
        const row = yield* reaches((host) => host.state === "refused")
        const its = { name: "arc", ssh: "nowhere", hostKey: HOST_KEY }
        expect(row).toMatchObject({ ...its, handed: true })
        expect((yield* hosts.current).map(({ name }) => name)).toEqual(["arc"])
        // That address proved nothing yet.
        const kept: unknown = JSON.parse(readFileSync(proved, "utf8"))
        expect(kept).toEqual({ [HOST_KEY]: "arc" })
        const text = readFileSync(file, "utf8")
        yield* hosts.door(relay, invitedBy(HOST_KEY))
        const join = { name: "Arc", hostKey: HOST_KEY, device: "second" }
        const entry = yield* hosts.join(
          { ...join, door: relay },
          Effect.die("a new row")
        )
        expect(entry).toEqual({
          name: "arc",
          ssh: "nowhere",
          relay,
          renewed: true,
        })
        expect(roads.get(HOST_KEY)?.handedDevice).toBe("second")
        yield* hosts.hand([{ ...handed, device: "second" }])
        expect(yield* hosts.current).toMatchObject([its])
        // Live, its hold goes on by a new ID: no other is begun (#5208).
        there = true
        yield* hosts.start("arc")
        yield* reaches((host) => host.state === "live")
        const seen = yield* watched
        yield* until(() => seen.length > 0)
        yield* hosts.hand([{ ...handed, device: "third" }])
        yield* Effect.sleep(EVERY)
        expect(new Set(seen.map(({ state }) => state))).toEqual(
          new Set(["live"])
        )
        expect(readFileSync(file, "utf8")).toBe(text)
      }).pipe(
        Effect.scoped,
        Effect.provide(hostsOn(fake, {}, toml, KEY, proved, dial, roads))
      )
    }).pipe(Effect.scoped),
  20000
)

it.live(
  "a row whose ssh reaches another machine now is that one's to renew, and not the one's still handed there (#5166)",
  () =>
    Effect.gen(function* () {
      const NOW = "b".repeat(43)
      const relay = yield* relayOf
      const ports = new Map<string, number>()
      for (const key of [HOST_KEY, NOW])
        ports.set(key, ((yield* doorOf(key)).address() as AddressInfo).port)
      const dials: string[] = []
      const dial = (key: string, _relay: string, by?: DialBy) =>
        Effect.sync(() => {
          if (by?.pass) dials.push(key)
          return by?.pass ? { port: ports.get(key)! } : { refused: "away" }
        })
      const roads: Roads = new Map([[NOW, {}]])
      const fake = fakeHosts({ brings: [[awayBy("ssh could not reach it")]] })
      const proved = join(fake.dir, "host-keys.json")
      writeFileSync(
        proved,
        JSON.stringify({ [HOST_KEY]: "devbox", [NOW]: "devbox" })
      )
      const door = "https://before.example"
      const toml = `${DEVBOX_TOML}door = "${door}"\n`
      yield* Effect.gen(function* () {
        const hosts = yield* Hosts
        const other = {
          name: "devbox",
          host_key: HOST_KEY,
          device: "first",
          door,
        }
        yield* hosts.hand([other])
        yield* reaches((host) => host.state !== "live")
        const no = yield* Effect.flip(hosts.door(relay, invitedBy(HOST_KEY)))
        expect(no.message).toContain("added already")
        expect(dials).toEqual([])
        yield* hosts.door(relay, invitedBy(NOW))
        const joining = yield* Effect.forkScoped(
          hosts.join(
            { name: "Devbox", hostKey: NOW, device: "second", door: relay },
            Effect.die("a new row")
          )
        )
        yield* until(() => roads.get(NOW)?.handedDevice === "second")
        const now = { name: "devbox", host_key: NOW, device: "second", relay }
        yield* hosts.hand([now, other])
        expect(yield* Fiber.join(joining)).toMatchObject({
          name: "devbox",
          ssh: "devbox",
        })
        // By its own roads, none of the other's, though the row has one.
        expect(roads.get(NOW)).toMatchObject({ handedDevice: "second", relay })
        expect(roads.get(NOW)?.door).toBeUndefined()
        // The row shown is the one removed, whichever it was handed as.
        yield* hosts.hand([other])
        const [shown] = yield* hosts.current
        yield* hosts.remove("devbox", () => Effect.void, shown!.hostKey)
        const text = readFileSync(join(fake.dir, "hosts.toml"), "utf8")
        expect(text).not.toContain("devbox")
      }).pipe(
        Effect.scoped,
        Effect.provide(hostsOn(fake, {}, toml, KEY, proved, dial, roads))
      )
    }).pipe(Effect.scoped),
  20000
)

it.live(
  "a row whose ssh address is taken off takes the key proved there along, but where its door is another machine's (#5194)",
  () =>
    Effect.gen(function* () {
      const NOW = "b".repeat(43)
      const door = "https://devbox.example"
      const toml = `[[hosts]]\nname = "devbox"\nssh = "ssh"\ndoor = "${door}"\n`
      const other = {
        name: "Devbox",
        host_key: HOST_KEY,
        device: "first",
        door,
      }
      for (const [handed, before, after] of [
        [[], { [NOW]: "ssh" }, { [NOW]: door }],
        [[{ ...other, host_key: NOW }], { [NOW]: "ssh" }, { [NOW]: door }],
        // Its door is another machine's: the ssh address was a mistake.
        [[other], { [NOW]: "ssh" }, { [NOW]: "ssh" }],
        [
          [],
          { [HOST_KEY]: door, [NOW]: "ssh" },
          { [HOST_KEY]: door, [NOW]: "ssh" },
        ],
      ] as const) {
        const fake = fakeHosts({ brings: [[awayBy("ssh is away")]] })
        const proved = join(fake.dir, "host-keys.json")
        writeFileSync(proved, JSON.stringify(before))
        yield* Effect.gen(function* () {
          const hosts = yield* Hosts
          yield* hosts.hand([...handed])
          yield* hosts.set("devbox", { ssh: "" })
          const kept: unknown = JSON.parse(readFileSync(proved, "utf8"))
          expect(kept).toEqual(after)
        }).pipe(
          Effect.scoped,
          Effect.provide(hostsOn(fake, {}, toml, KEY, proved))
        )
      }
    }).pipe(Effect.scoped),
  20000
)

it.live(
  "a row written by hand stays its machine's one row where an invitation renews it at another door (#5166)",
  () =>
    Effect.gen(function* () {
      const answers = yield* doorOf(HOST_KEY)
      const door = `http://127.0.0.1:${(answers.address() as AddressInfo).port}`
      const before = "https://before.example"
      const toml = `[[hosts]]\nname = "arc"\ndoor = "${before}"\n`
      const at = { name: "Arc", host_key: HOST_KEY }
      const fake = fakeHosts()
      const proved = join(fake.dir, "host-keys.json")
      yield* Effect.gen(function* () {
        const hosts = yield* Hosts
        yield* hosts.hand([{ ...at, door: before, device: "first" }])
        yield* hosts.door(door, invitedBy(HOST_KEY))
        const entry = yield* hosts.join(
          { name: "Arc", hostKey: HOST_KEY, device: "second", door },
          Effect.die("a new row")
        )
        expect(entry.name).toBe("arc")
        yield* hosts.hand([{ ...at, door, device: "second" }])
        const rows = (yield* hosts.current).map(({ name, handed }) => ({
          name,
          handed,
        }))
        expect(rows).toEqual([{ name: "arc", handed: true }])
      }).pipe(
        Effect.scoped,
        Effect.provide(hostsOn(fake, {}, toml, KEY, proved))
      )
    }).pipe(Effect.scoped),
  20000
)

it.effect(
  "an address is of the machine that proved its key there last, one that came back too (#5166)",
  () =>
    Effect.gen(function* () {
      const row = { name: "devbox", ssh: "devbox" }
      const run = {
        provedHere: {},
        reached: Effect.succeed([row]),
        claimed: () => Effect.void,
      } as unknown as Run
      for (const key of ["first", "second", "first"]) {
        expect(yield* provedBy(row, key, run)).toBe(true)
        expect(provedLast(run.provedHere)["devbox"]).toBe(key)
      }
      // One this device was handed too.
      const handed = { hostKey: "second", device: "here" }
      expect(yield* provedBy({ ...row, handed }, "second", run)).toBe(true)
      expect(provedLast(run.provedHere)["devbox"]).toBe("second")
      const third = { ...handed, hostKey: "third" }
      const as = { ...row, handed: third }
      expect(yield* provedBy(as, "third", run)).toBe(true)
      expect(provedLast(run.provedHere)["devbox"]).toBe("third")
    })
)

it.effect(
  "a key kept by a row's name is free once that row's ssh address proved another (#5194)",
  () =>
    Effect.gen(function* () {
      const relay = "https://relay.example.net"
      const arc = { name: "arc", ssh: "box", relay }
      const real = { name: "arc-2", ssh: "real" }
      const run = {
        provedHere: { first: "arc" },
        reached: Effect.succeed([arc, real]),
        claimed: () => Effect.void,
      } as unknown as Run
      expect(yield* provedBy(real, "first", run)).toBe(false)
      expect(yield* provedBy(arc, "second", run)).toBe(true)
      expect(yield* provedBy(real, "first", run)).toBe(true)
      expect(provedLast(run.provedHere)).toEqual({
        box: "second",
        real: "first",
      })
    })
)

it.effect(
  "an address given to a row forgets what was proved there, but not the key of a row by that name (#5194)",
  () =>
    Effect.gen(function* () {
      const relay = "https://relay.example.net"
      const arc = { name: "arc", relay }
      const far = { name: "far", ssh: "far" }
      for (const [was, ssh, after] of [
        [arc, "box", { own: "arc", fars: "far" }],
        // The usual alias: the row's own name.
        [arc, "arc", { old: "box", own: "arc", fars: "far" }],
        [far, "arc", { old: "box", own: "arc", fars: "far" }],
      ] as const) {
        const run = {
          provedHere: { old: "box", own: "arc", fars: "far" },
          reached: Effect.succeed([arc, far]),
        } as unknown as Run
        yield* provedAlong(was, { ...was, ssh }, [], run)
        expect(run.provedHere).toEqual(after)
      }
    })
)

/** How the window has arc: a row of hosts.toml, by ssh too or not, or only
 * handed. */
type Kind = {
  row?: "relay" | "ssh" | "handed"
  removed?: boolean
  ends?: boolean
}
/** What arc's relay answers a dial, until this device's second pairing
 * there: refused, unless a test says otherwise. */
type Relayed = { now: Effect.Effect<{ port: number } | { refused: string }> }
/** arc, whose door proved it removed this device, for `used`. */
const removedArc = (
  used: (arc: {
    hosts: Hosts["Service"]
    /** Its door, which `key` answers at. */
    direct: string
    key: { now: string }
    roads: Roads
    relayed: Relayed
    /** The port it is reached at. */
    port: number
    /** The page returns a second device's pairing. */
    pairs: (
      over?: Partial<Parameters<Hosts["Service"]["join"]>[0]>
    ) => ReturnType<Hosts["Service"]["join"]>
    unchanged: Effect.Effect<void>
  }) => Effect.Effect<void, unknown, Hosts>,
  { row = "relay", removed = true, ends }: Kind = {}
) =>
  Effect.gen(function* () {
    const key = { now: HOST_KEY }
    const door = yield* doorOf(key)
    const { port } = door.address() as AddressInfo
    const direct = `http://127.0.0.1:${port}`
    const relay = yield* relayOf
    const fake = fakeHosts()
    const file = join(fake.dir, "hosts.toml")
    const proved = join(fake.dir, "host-keys.json")
    const filed = row !== "handed"
    if (filed) writeFileSync(proved, JSON.stringify({ [HOST_KEY]: "arc" }))
    const toml = filed
      ? `[[hosts]]\nname = "arc"\n${row === "ssh" ? `ssh = "arc"\n` : ""}relay = "${relay}"\n`
      : ""
    const roads: Roads = new Map([[HOST_KEY, { relay, removed, ends }]])
    const refused = "This device was removed from this machine."
    const relayed: Relayed = {
      now: Effect.succeed({ refused }),
    }
    const dial = () =>
      Effect.suspend(() =>
        roads.get(HOST_KEY)?.handedDevice === "second"
          ? Effect.succeed({ port })
          : relayed.now
      )
    yield* Effect.gen(function* () {
      const hosts = yield* Hosts
      yield* hosts.hand([
        {
          name: "arc",
          host_key: HOST_KEY,
          device: "first",
          door: direct,
          relay,
        },
      ])
      yield* reaches((host) => host.state === "refused")
      const before = yield* hosts.current
      yield* used({
        hosts,
        direct,
        key,
        roads,
        relayed,
        port,
        pairs: (over) =>
          hosts.join(
            {
              name: "arc",
              hostKey: HOST_KEY,
              device: "second",
              door: direct,
              ...over,
            },
            Effect.die("a new row")
          ),
        unchanged: Effect.gen(function* () {
          expect(yield* hosts.current).toEqual(before)
          expect(roads.get(HOST_KEY)?.handedDevice).toBeUndefined()
          expect(readFileSync(file, "utf8")).toBe(toml)
        }),
      })
    }).pipe(
      Effect.scoped,
      Effect.provide(hostsOn(fake, {}, toml, KEY, proved, dial, roads))
    )
  }).pipe(Effect.scoped)

it.live(
  "a machine that removed this device is asked again at its bare address, and pairs it in the same row once its Person allows it (#4669)",
  () =>
    Effect.gen(function* () {
      for (const row of ["relay", "ssh", "handed"] as const)
        yield* removedArc(
          ({ hosts, direct, pairs, unchanged }) =>
            Effect.gen(function* () {
              yield* hosts.door(direct)
              // Refused there or out of time, the page returns nothing:
              // the row is as it was, and asks again.
              yield* unchanged
              yield* hosts.door(direct)
              yield* unchanged
              const renewed = yield* pairs()
              expect(renewed).toMatchObject({ name: "arc", renewed: true })
              yield* reaches((host) => host.state === "live")
              expect(yield* hosts.current).toHaveLength(1)
              expect(yield* hosts.addressNow("arc")).toMatchObject({
                door: { device: "second", hostKey: HOST_KEY },
              })
              // Used once; and live, it is asked at no more.
              yield* addedAlready(pairs({ device: "third" }))
              yield* addedAlready(hosts.door(direct))
            }),
          { row }
        )
    }),
  20_000
)

it.live(
  "the code a removed device waits by is taken as it was asked, whatever its row does until its Person allows it (#4669)",
  () =>
    Effect.gen(function* () {
      // Its row is on its next go, which has not answered.
      yield* removedArc(({ hosts, direct, relayed, pairs }) =>
        Effect.gen(function* () {
          yield* hosts.door(direct)
          relayed.now = Effect.never
          yield* hosts.start("arc")
          yield* reaches((host) => host.state === "connecting")
          const row = yield* pairs()
          expect(row).toMatchObject({ name: "arc", renewed: true })
          yield* reaches((host) => host.state === "live")
          expect(yield* hosts.current).toHaveLength(1)
        })
      )
      // The engine holds it no more, and the row waits for its next go.
      yield* removedArc(
        ({ hosts, direct, pairs }) =>
          Effect.gen(function* () {
            yield* until(() =>
              logged.some((line) => /holds it again/.test(line))
            )
            yield* hosts.door(direct)
            const row = yield* pairs()
            expect(row).toMatchObject({ name: "arc", renewed: true })
            yield* reaches((host) => host.state === "live")
          }),
        { ends: true }
      )
      // Let in again there meanwhile, as the device it was: it takes the
      // ID its door gave last.
      yield* removedArc(({ hosts, direct, relayed, port, roads, pairs }) =>
        Effect.gen(function* () {
          yield* hosts.door(direct)
          relayed.now = Effect.succeed({ port })
          yield* hosts.start("arc")
          yield* reaches((host) => host.state === "live")
          yield* pairs()
          expect(roads.get(HOST_KEY)?.handedDevice).toBe("second")
          expect(yield* hosts.current).toHaveLength(1)
        })
      )
      // Paired by another way meanwhile: that newer pairing stands.
      yield* removedArc(({ hosts, direct, roads, pairs }) =>
        Effect.gen(function* () {
          yield* hosts.door(direct)
          yield* hosts.hand([
            {
              name: "arc",
              host_key: HOST_KEY,
              device: "newer",
              door: direct,
            },
          ])
          yield* addedAlready(pairs())
          expect(roads.get(HOST_KEY)?.handedDevice).toBeUndefined()
        })
      )
      // Stopped from here meanwhile: paired again, and still stopped.
      yield* removedArc(
        ({ hosts, direct, roads, pairs }) =>
          Effect.gen(function* () {
            yield* hosts.door(direct)
            yield* hosts.stop("arc", false)
            yield* reaches((host) => host.state === "stopped")
            yield* pairs()
            expect(roads.get(HOST_KEY)?.handedDevice).toBe("second")
            expect((yield* hosts.current)[0]).toMatchObject({
              name: "arc",
              state: "stopped",
            })
          }),
        { row: "ssh" }
      )
    }),
  20_000
)

it.live(
  "a bare address renews no row but one whose own machine proved that it removed this device (#4669)",
  () =>
    Effect.gen(function* () {
      // Refused by its relay alone, which is no word of the machine's.
      yield* removedArc(
        ({ hosts, direct, unchanged }) =>
          Effect.andThen(addedAlready(hosts.door(direct)), unchanged),
        { removed: false }
      )
      // Another machine answers at the address it had, at once or once it
      // was asked, and an older asking ends with that.
      yield* removedArc(({ hosts, direct, key, pairs, unchanged }) =>
        Effect.gen(function* () {
          yield* hosts.door(direct)
          const hostKey = "b".repeat(43)
          yield* addedAlready(pairs({ hostKey }))
          key.now = hostKey
          yield* addedAlready(hosts.door(direct))
          yield* addedAlready(pairs())
          yield* unchanged
        })
      )
      // Stopped from here, it waits for Start.
      yield* removedArc(
        ({ hosts, direct }) =>
          Effect.gen(function* () {
            yield* hosts.stop("arc", false)
            yield* reaches((host) => host.state === "stopped")
            yield* addedAlready(hosts.door(direct))
          }),
        { row: "ssh" }
      )
      // Not asked first, no pairing is taken for it.
      yield* removedArc(({ pairs, unchanged }) =>
        Effect.andThen(addedAlready(pairs()), unchanged)
      )
    }),
  20_000
)

it.live(
  "only the machine of a row renews it, by its key and while the row is not live: another's key is refused at its address, and by the same name it is a machine of its own (#5166)",
  () =>
    Effect.gen(function* () {
      const OTHER = "b".repeat(43)
      const ports = new Map<string, number>()
      for (const key of [HOST_KEY, OTHER])
        ports.set(key, ((yield* doorOf(key)).address() as AddressInfo).port)
      const relay = yield* relayOf
      const mine = `http://127.0.0.1:${ports.get(HOST_KEY)}`
      const others = `http://127.0.0.1:${ports.get(OTHER)}`
      let there = false
      const dials: string[] = []
      const dial = (key: string, _relay: string, by?: DialBy) =>
        Effect.sync(() => {
          if (by?.pass) dials.push(key)
          return there || by?.pass
            ? { port: ports.get(key)! }
            : { refused: "away" }
        })
      const roads: Roads = new Map([[HOST_KEY, { relay }]])
      // The row's address now answers with the other machine's key.
      const toml = `[[hosts]]
name = "arc"
door = "${others}"
relay = "${relay}"
`
      const fake = fakeHosts()
      const file = join(fake.dir, "hosts.toml")
      const proved = join(fake.dir, "host-keys.json")
      writeFileSync(proved, JSON.stringify({ [HOST_KEY]: others }))
      yield* Effect.gen(function* () {
        const hosts = yield* Hosts
        yield* hosts.hand([
          { name: "arc", host_key: HOST_KEY, device: "first", relay },
        ])
        yield* reaches((host) => host.state === "refused")
        const before = yield* hosts.current
        const kept = { ...roads.get(HOST_KEY) }
        // Another key at the row's address: refused, nothing changed.
        const no = yield* Effect.flip(hosts.door(others, invitedBy(OTHER)))
        expect(no.message).toContain("added already: it is arc")
        // One that says the row's key, where another answers.
        const lies = yield* Effect.flip(hosts.door(others, invitedBy(HOST_KEY)))
        expect(lies.message).toContain("not the machine that made")
        // Another machine of the same name renews no row of this one.
        yield* hosts.door(relay, invitedBy(OTHER))
        expect(yield* hosts.current).toEqual(before)
        expect(roads.get(HOST_KEY)).toEqual(kept)
        const joining = yield* Effect.forkScoped(
          hosts.join(
            { name: "arc", hostKey: OTHER, device: "theirs", door: relay },
            Effect.die("a relay's is handed by the window")
          )
        )
        yield* until(() => roads.get(OTHER)?.handedDevice === "theirs")
        yield* hosts.hand([
          { name: "arc", host_key: HOST_KEY, device: "first", relay },
          { name: "arc-2", host_key: OTHER, device: "theirs", relay },
        ])
        expect(yield* Fiber.join(joining)).toEqual({ name: "arc-2", relay })
        expect(roads.get(HOST_KEY)).toEqual(kept)
        expect(readFileSync(file, "utf8")).toContain(toml)
        // The machine's own key renews the row.
        yield* hosts.door(relay, invitedBy(HOST_KEY))
        expect(dials).toEqual([OTHER, HOST_KEY])
        const row = yield* hosts.join(
          { name: "arc", hostKey: HOST_KEY, device: "second", door: relay },
          Effect.die("a new row")
        )
        expect(row).toMatchObject({ name: "arc", door: others, renewed: true })
        expect(roads.get(HOST_KEY)?.handedDevice).toBe("second")
        // Live by one road, it takes none by any, and none is used.
        there = true
        yield* hosts.start("arc")
        yield* reaches((host) => host.name === "arc" && host.state === "live")
        for (const at of [relay, mine]) {
          const live = yield* Effect.flip(hosts.door(at, invitedBy(HOST_KEY)))
          expect(live.message).toContain("added already: it is arc")
        }
        expect(dials).toEqual([OTHER, HOST_KEY])
        expect(roads.get(HOST_KEY)?.handedDevice).toBe("second")
      }).pipe(
        Effect.scoped,
        Effect.provide(hostsOn(fake, {}, toml, KEY, proved, dial, roads))
      )
    }).pipe(Effect.scoped),
  20000
)

it.live(
  "a row of hosts.toml removed while its invitation is asked does not come back with its settings (#5166)",
  () =>
    Effect.gen(function* () {
      const relay = yield* relayOf
      const door = yield* doorOf(HOST_KEY)
      const { port } = door.address() as AddressInfo
      const roads: Roads = new Map([[HOST_KEY, {}]])
      const dial = (_key: string, _relay: string, by?: DialBy) =>
        Effect.succeed(by?.pass ? { port } : { refused: "away" })
      const fake = fakeHosts()
      const proved = join(fake.dir, "host-keys.json")
      writeFileSync(proved, JSON.stringify({ [HOST_KEY]: "arc" }))
      const toml = `[[hosts]]\nname = "arc"\nrelay = "${relay}"\nbanda = "/opt/banda"\n`
      yield* Effect.gen(function* () {
        const hosts = yield* Hosts
        yield* hosts.door(relay, invitedBy(HOST_KEY))
        yield* hosts.remove("arc", () => Effect.void)
        const joining = yield* Effect.forkScoped(
          hosts.join(
            { name: "Arc", hostKey: HOST_KEY, device: "second", door: relay },
            Effect.die("a relay's is handed by the window")
          )
        )
        yield* until(() => roads.get(HOST_KEY)?.handedDevice === "second")
        yield* hosts.hand([
          { name: "arc", host_key: HOST_KEY, device: "second", relay },
        ])
        expect(yield* Fiber.join(joining)).toEqual({ name: "arc", relay })
      }).pipe(
        Effect.scoped,
        Effect.provide(hostsOn(fake, {}, toml, KEY, proved, dial, roads))
      )
    }).pipe(Effect.scoped),
  20000
)

it.live(
  "an invitation of a machine only handed is not wasted where this machine's engine starts meanwhile (#5166)",
  () =>
    Effect.gen(function* () {
      const relay = yield* relayOf
      const door = yield* doorOf(HOST_KEY)
      const { port } = door.address() as AddressInfo
      const dial = (_key: string, _relay: string, by?: DialBy) =>
        Effect.succeed(by?.pass ? { port } : { refused: "away" })
      const at = { host_key: HOST_KEY, door: "https://arc.example" }
      const said = [{ ...at, name: "arc", device: "first", relay }]
      for (const [before, after] of [
        [said, []],
        [[], said],
      ]) {
        const roads: Roads = new Map([[HOST_KEY, {}]])
        yield* Effect.gen(function* () {
          const hosts = yield* Hosts
          yield* hosts.hand(before!)
          yield* hosts.door(relay, invitedBy(HOST_KEY))
          yield* hosts.hand(after!)
          const joining = yield* Effect.forkScoped(
            hosts.join(
              { name: "Arc", hostKey: HOST_KEY, device: "second", door: relay },
              Effect.die("a new row")
            )
          )
          yield* until(() => roads.get(HOST_KEY)?.handedDevice === "second")
          // That engine is up, and says its list.
          yield* hosts.hand([{ ...said[0]!, device: "second" }])
          expect((yield* Fiber.join(joining)).name).toBe("arc")
          // The road its engine knew stays.
          expect(roads.get(HOST_KEY)).toMatchObject({
            handedDevice: "second",
            door: at.door,
            relay,
          })
        }).pipe(
          Effect.scoped,
          Effect.provide(
            hostsOn(fakeHosts(), {}, "", KEY, undefined, dial, roads)
          )
        )
      }
    }).pipe(Effect.scoped),
  20000
)

it.live(
  "an invitation renews a row whose ssh waits for a sign-in, and none stopped from here (#5166)",
  () =>
    Effect.gen(function* () {
      const door = yield* doorOf(HOST_KEY)
      const at = `http://127.0.0.1:${(door.address() as AddressInfo).port}`
      const connecting: Held = { reach: { state: "connecting" } }
      for (const said of ["signin", "stopped"] as const) {
        const fake = fakeHosts({
          brings: [
            [
              said === "stopped"
                ? STOPPED
                : { ...connecting, sign_in: "https://login.tailscale.com/a/1" },
            ],
          ],
        })
        const proved = join(fake.dir, "host-keys.json")
        writeFileSync(proved, JSON.stringify({ [HOST_KEY]: "devbox" }))
        yield* Effect.gen(function* () {
          const hosts = yield* Hosts
          yield* reaches((host) => host.state === said)
          const found = yield* Effect.result(
            hosts.door(at, invitedBy(HOST_KEY))
          )
          expect(found._tag).toBe(said === "signin" ? "Success" : "Failure")
        }).pipe(
          Effect.scoped,
          Effect.provide(hostsOn(fake, {}, undefined, KEY, proved))
        )
      }
    }).pipe(Effect.scoped),
  20000
)

it.live(
  "a door the page can ask at keeps only the last host key that answered there",
  () =>
    Effect.gen(function* () {
      const door = "https://studio.example"
      let key = HOST_KEY
      vi.spyOn(globalThis, "fetch").mockImplementation(
        async () => new Response(`Banda on studio · ${key}\n`)
      )
      const hosts = yield* Hosts
      yield* hosts.door(door)
      expect(yield* hosts.doors).toEqual(["studio.example"])
      key = "b".repeat(43)
      const refused = yield* Effect.flip(hosts.door(door, invitedBy(HOST_KEY)))
      expect(refused.message).toContain("not the machine")
      expect(yield* hosts.doors).toEqual([])
      key = HOST_KEY
      yield* hosts.door(door)
      key = "b".repeat(43)
      yield* hosts.door(door)
      const wrong = yield* Effect.flip(
        hosts.join(
          { name: "studio", hostKey: HOST_KEY, device: "device-1", door },
          Effect.die("the previous machine")
        )
      )
      expect(wrong.message).toContain("where it asked first")
    }).pipe(Effect.scoped, Effect.provide(hostsOn(fakeHosts(), {}, "", KEY)))
)

it.live(
  "two invitations through the same relay keep the door each machine proved",
  () =>
    Effect.gen(function* () {
      const relay = yield* relayOf
      const keys = ["a".repeat(43), "b".repeat(43)]
      const ports = new Map<string, number>()
      for (const key of keys) {
        const door = yield* doorOf(key)
        ports.set(key, (door.address() as AddressInfo).port)
      }
      const dial = (key: string) => Effect.succeed({ port: ports.get(key)! })
      const fake = fakeHosts()
      const proved = join(fake.dir, "host-keys.json")
      const roads: Roads = new Map()
      yield* Effect.gen(function* () {
        const hosts = yield* Hosts
        for (const key of keys) yield* hosts.door(relay, invitedBy(key))
        expect(yield* hosts.doors).toEqual([])
        const rows = []
        for (const hostKey of keys) {
          const name = "studio-" + hostKey[0]
          const device = "device-" + hostKey[0]
          rows.push({ name, host_key: hostKey, relay, device })
          yield* Effect.forkScoped(
            until(() => roads.get(hostKey)?.relay === relay).pipe(
              Effect.andThen(hosts.hand(rows.slice()))
            )
          )
          const entry = yield* hosts.join(
            { name, hostKey, device, door: relay },
            Effect.die("a relay's is handed by the window")
          )
          expect(entry).toEqual({ name, relay })
        }
      }).pipe(
        Effect.scoped,
        Effect.provide(hostsOn(fake, {}, "", KEY, proved, dial, roads))
      )
    }).pipe(Effect.scoped),
  20000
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
      const fake = fakeHosts()
      const proved = join(fake.dir, "host-keys.json")
      yield* Effect.gen(function* () {
        const hosts = yield* Hosts
        // Found a relay first, as the page asks.
        yield* hosts.door(relay, invitedBy(key))
        const joining = yield* Effect.forkScoped(
          hosts.join(
            {
              door: relay,
              hostKey: key,
              device: "device-9",
              name: "Arc",
            },
            Effect.die("a relay's is handed by the window")
          )
        )
        // This machine's engine says what the window handed it.
        yield* until(() => roads.get(key)?.relay === relay)
        yield* hosts.hand([
          { name: "Arc", host_key: key, relay, device: "device-9" },
        ])
        const entry = yield* Fiber.join(joining)
        expect(entry).toEqual({ name: "arc", relay })
        const live = yield* reaches((host) => host.state === "live")
        expect(live).toMatchObject({ name: "arc", route: "relay" })
        // Its invitation again is refused before a dial, which would
        // start its connection anew under the page.
        const dialled = dials
        const again = yield* Effect.flip(hosts.door(relay, invitedBy(key)))
        expect(again.message).toContain("is added already")
        expect(dials).toBe(dialled)
        // A hold from before Held.device gives no id. The next live
        // address uses the latest hand for this key, even on a retry.
        yield* hosts.hand([
          { name: "Arc", host_key: key, relay, device: "device-new" },
        ])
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
        expect(yield* hosts.addressNow("arc")).toMatchObject({
          door: { device: "device-new", hostKey: key },
        })
        expect(dials).toBe(dialled)
        // Its tailnet silent, the go goes back to its relay, dialled anew,
        // and the machine is away at no time (#2774).
        const seen = yield* watched
        const before = dials
        tailnet.close()
        yield* reaches(
          (host) => host.state === "live" && host.route === "relay"
        )
        expect(dials).toBe(before + 1)
        expect(yield* hosts.addressNow("arc")).toMatchObject({
          door: { device: "device-new", hostKey: key },
        })
        expect(seen.map((host) => host.state)).not.toContain("away")
      }).pipe(
        Effect.scoped,
        Effect.provide(hostsOn(fake, {}, "", KEY, proved, dial, roads))
      )
    }).pipe(Effect.scoped),
  20_000
)

it.live(
  "a machine joined through its relay is reached as the device the engine's hold went as there, the one the network knows this window by once that machine joined this network (#2804) or the one it paired where it never did (#3352); its pairing is handed to the engine that holds it, and its row keeps its name and relay alone, found by its host key (ADR 0164; #3045, 4c-2b)",
  () =>
    Effect.gen(function* () {
      const key = "m".repeat(43)
      const door = yield* doorOf(key)
      const { port } = door.address() as AddressInfo
      const relay = yield* relayOf
      let dials = 0
      const dial = () => Effect.sync(() => (dials++, { port }))
      // Of this machine's network, as an engine from before joined it:
      // it keeps no road there of its own, and is handed the relay main
      // keeps (#3045).
      // The fake hold says `as` as the device it went as (`Held.device`),
      // as the engine says the network's id once that machine joined.
      const roads: Roads = new Map([[key, { as: "device-here" }]])
      const fake = fakeHosts()
      const proved = join(fake.dir, "host-keys.json")
      yield* Effect.gen(function* () {
        const hosts = yield* Hosts
        // Found a relay first, as the page asks.
        yield* hosts.door(relay, invitedBy(key))
        const joining = yield* Effect.forkScoped(
          hosts.join(
            {
              door: relay,
              hostKey: key,
              device: "device-9",
              name: "Arc",
            },
            Effect.die("a relay's is handed by the window")
          )
        )
        // Handed as that machine paired it, which the engine then says.
        yield* until(() => roads.get(key)?.relay === relay)
        yield* hosts.hand([
          { name: "Arc", host_key: key, relay, device: "device-9" },
        ])
        expect(yield* Fiber.join(joining)).toEqual({ name: "arc", relay })
        expect(readFileSync(join(fake.dir, "hosts.toml"), "utf8")).toContain(
          `relay = "${relay}"`
        )
        expect(JSON.parse(readFileSync(proved, "utf8"))).toEqual({
          [key]: "arc",
        })
        yield* reaches((host) => host.state === "live")
        expect((yield* hosts.current).map(({ name }) => name)).toEqual(["arc"])
        expect(yield* hosts.address("arc")).toMatchObject({
          door: { device: "device-here", hostKey: key },
        })
        // A join can change the id on either side of the hold saying
        // which device it came as. Neither list update starts it again.
        const first = dials
        for (const device of ["device-here", "device-next"]) {
          yield* hosts.hand([{ name: "Arc", host_key: key, relay, device }])
          expect(yield* hosts.addressNow("arc")).toMatchObject({
            door: { device: "device-here", hostKey: key },
          })
          expect(dials).toBe(first)
        }
        yield* hosts.pair("arc")
        expect(logged).toContain(
          "banda: pairing window machine=arc device=device-here attempt"
        )
        // Nothing of it in main's old file: a Stable from before finds no
        // pairing for its row, and says so in words.
        expect(existsSync(join(fake.dir, "host-doors.json"))).toBe(false)
        expect(roads.get(key)).toEqual({
          relay,
          as: "device-here",
          handedDevice: "device-9",
        })
      }).pipe(
        Effect.scoped,
        Effect.provide(hostsOn(fake, {}, "", KEY, proved, dial, roads))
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
      const fake = fakeHosts({ brings: [[awayBy("ssh could not reach it")]] })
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
          hostsOn(fake, { first: 50 }, "", KEY, proved, undefined, roads)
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
      const fake = fakeHosts()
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
      }).pipe(
        Effect.scoped,
        Effect.provide(
          hostsOn(
            fake,
            { first: 50 },
            "",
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
      const fake = fakeHosts()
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
        expect(existsSync(join(fake.dir, "host-keys.json"))).toBe(false)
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
            { first: 50 },
            "",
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
      const fake = fakeHosts()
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
  "a row of the file goes as its machine was just removed from the network: handed no more, it goes by the key it was last handed with (#5830)",
  () =>
    Effect.gen(function* () {
      const fake = fakeHosts()
      const proved = join(fake.dir, "host-keys.json")
      const door = "https://harbor.tail1234.ts.net"
      const relay = "https://relay.example"
      const rows = [
        // Found by its door alone: it proved no key.
        [`door = "${door}"`, {}],
        [`ssh = "ssh"\ndoor = "${door}"`, { [HOST_KEY]: "ssh" }],
        // Joined through its relay, and given an ssh address since.
        [`ssh = "ssh"\nrelay = "${relay}"`, { [HOST_KEY]: "mine" }],
      ] as const
      for (const [goes, keys] of rows) {
        writeFileSync(proved, JSON.stringify(keys))
        yield* Effect.gen(function* () {
          const hosts = yield* Hosts
          yield* hosts.hand([
            { name: "harbor", host_key: HOST_KEY, door, device: "d" },
          ])
          const [shown] = yield* hosts.current
          expect(shown).toMatchObject({ handed: true, hostKey: HOST_KEY })
          // As `network.remove` does, before the window takes its row out.
          yield* hosts.hand([])
          const let_go: string[] = []
          yield* hosts.remove(
            "mine",
            (key) => Effect.sync(() => void let_go.push(key)),
            shown!.hostKey
          )
          expect(let_go).toEqual([HOST_KEY])
          expect(readFileSync(join(fake.dir, "hosts.toml"), "utf8")).toBe("")
          expect(yield* hosts.current).toEqual([])
        }).pipe(
          Effect.scoped,
          Effect.provide(
            hostsOn(
              fake,
              { first: 60_000 },
              `[[hosts]]\nname = "mine"\n${goes}\n`,
              KEY,
              proved
            )
          )
        )
      }
    }).pipe(Effect.scoped),
  20_000
)

it.live(
  "a file row and a handed row said by the same name each remove only their own, and a handed row goes by the key it showed, whatever its name is now (#3020)",
  () =>
    Effect.gen(function* () {
      const fake = fakeHosts()
      const at = "https://harbor.tail1234.ts.net"
      const theirs = "j".repeat(43)
      yield* Effect.gen(function* () {
        const hosts = yield* Hosts
        // Another machine says the file's name: its row is given another.
        yield* hosts.hand([
          {
            name: "mine",
            host_key: theirs,
            door: "https://other.tail1234.ts.net",
            device: "d",
          },
        ])
        const rows = yield* hosts.current
        expect(rows.map(({ name }) => name)).toEqual(["mine", "mine-2"])
        expect(rows[0]!.handed).toBeUndefined()
        const let_go: string[] = []
        const unhand = (key: string) => Effect.sync(() => void let_go.push(key))
        // The handed one goes by its key, and the file's row stays; one
        // shown handed by the file's name, since another machine's, too.
        yield* hosts.remove("mine-2", unhand, theirs)
        yield* hosts.remove("mine", unhand, "s".repeat(43))
        expect(let_go).toEqual([theirs, "s".repeat(43)])
        expect(readFileSync(join(fake.dir, "hosts.toml"), "utf8")).toContain(
          'name = "mine"'
        )
        // The file's goes from the file, and lets go of nothing.
        yield* hosts.remove("mine", unhand)
        expect(let_go).toEqual([theirs, "s".repeat(43)])
        expect(readFileSync(join(fake.dir, "hosts.toml"), "utf8")).toBe("")
        // A name handed to another machine since its row was shown: the
        // one shown is let go of, not the one under the name now.
        yield* hosts.hand([
          {
            name: "mine",
            host_key: "n".repeat(43),
            door: "https://next.tail1234.ts.net",
            device: "d",
          },
        ])
        yield* hosts.remove("mine", unhand, theirs)
        expect(let_go.at(-1)).toBe(theirs)
        expect(let_go).not.toContain("n".repeat(43))
        // A row in neither, shown with no key, is refused in words.
        expect((yield* Effect.flip(hosts.remove("gone", unhand))).message).toBe(
          "This machine is not in your list any more."
        )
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
      const fake = fakeHosts({ brings: [[awayBy("ssh could not reach it")]] })
      const proved = join(fake.dir, "host-keys.json")
      // Paired there before, by ssh, as the hand trial's Mac is at arc:
      // kept by a window from before, and moved to the engine as it starts.
      const roads: Roads = new Map()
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
        // The engine took it, and hands it as it holds it.
        yield* until(() => roads.has(key))
        yield* hosts.hand([
          {
            name: "arc",
            host_key: key,
            relay: "https://relay.example",
            device: "device-9",
          },
        ])
        const live = yield* reaches((host) => host.state === "live")
        // The build a window from before kept is not said: the engine there
        // says its own as it welcomes the page.
        expect(live).toMatchObject({ route: "relay", build: null })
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
        Effect.provide(hostsOn(fake, {}, toml, KEY, proved, dial, roads))
      )
    }).pipe(Effect.scoped),
  20_000
)

it.live(
  "a relay a machine joined at its door says, which refuses this device, leaves it refused, in the relay's words, as the engine says (#3045)",
  () =>
    Effect.gen(function* () {
      const key = "q".repeat(43)
      const fake = fakeHosts()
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
        yield* until(() =>
          logged.includes(
            `banda: harbor is refused device=device-7 code=forbidden words=${JSON.stringify(words)}`
          )
        )
        expect(logged.join("\n")).not.toContain(key)
      }).pipe(
        Effect.scoped,
        Effect.provide(hostsOn(fake, {}, "", KEY, proved, dial, roads))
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
