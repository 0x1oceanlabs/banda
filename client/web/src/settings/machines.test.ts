import { expect, test } from "vitest"
import type { HostTest } from "@banda/core"
import { Refused } from "@banda/contract"
import {
  isMachineIcon,
  lucideOf,
  machineIconOf,
} from "@banda/ui/components/machine-icon"
import { ELSEWHERE } from "../boot"
import {
  addedWords,
  broughtWords,
  expelledWords,
  AWAKE_ROWS,
  awakeOn,
  awakeSaid,
  awakeValue,
  ended,
  failedWords,
  foundNamed,
  lacksIcon,
  lidWords,
  movedIcon,
  nearOffered,
  NO_ACTS,
  numbered,
  unmetWords,
  unwritten,
  pluggedInThere,
  powerRow,
  settle,
  settleWords,
  shownActs,
  shownOn,
  started,
  SUGGESTED,
  testWords,
  installSteps,
  shellLine,
  Told,
  awayWords,
  servedWords,
} from "./machines"

test("a name a machine shown has is numbered from 2, past the numbers taken, whatever its case", () => {
  expect(numbered("Cloud", [])).toBe("Cloud")
  expect(numbered("Cloud", ["arc"])).toBe("Cloud")
  expect(numbered("Cloud", ["Cloud"])).toBe("Cloud 2")
  // "Cloud 1" is no number Add gives: the first is 2.
  expect(numbered("Cloud", ["Cloud", "Cloud 1"])).toBe("Cloud 2")
  expect(numbered("Cloud", ["Cloud", "Cloud 2"])).toBe("Cloud 3")
  expect(numbered("Windows PC", ["windows pc"])).toBe("Windows PC 2")
  // A name of 16 is cut before its number, so it stays 16 at most.
  expect(numbered("a-very-long-name", ["a-very-long-name"])).toBe(
    "a-very-long-na 2"
  )
  expect(numbered("build box here x", ["build box here x"])).toBe(
    "build box here 2"
  )
})

test("an icon a machine shown has gives way to the first sign none has, and stays with every sign taken (#4878)", () => {
  expect(movedIcon("server", [])).toBe("server")
  expect(movedIcon("server", ["laptop"])).toBe("server")
  expect(movedIcon("server", ["server"])).toBe("anchor")
  // Two laptops are told apart by their icons alone.
  expect(movedIcon("laptop", ["laptop"])).toBe("anchor")
  expect(movedIcon("laptop", ["laptop", "anchor"])).toBe("sailboat")
  expect(movedIcon("anchor", ["anchor"])).toBe("sailboat")
  expect(movedIcon("laptop", ["laptop", ...SUGGESTED])).toBe("laptop")
})

test("the icons offered first are each one a machine can take, once (#4878)", () => {
  expect(new Set(SUGGESTED).size).toBe(SUGGESTED.length)
  for (const name of SUGGESTED) {
    expect(isMachineIcon(name), name).toBe(true)
    expect(lucideOf(machineIconOf(name)), name).toBe(name)
  }
})

test("Add settles a new machine beside the ones shown, and says what it will write and why", () => {
  const shown = [
    { name: "m1pro", icon: "laptop" as const },
    { name: "arc", icon: "server" as const },
  ]
  // Nothing clashes: it stays as it names itself.
  const devbox = settle({ name: "devbox", icon: "desktop" }, "key", shown)
  expect(devbox).toEqual({ named: { name: "devbox", icon: "desktop" } })
  expect(settleWords(devbox)).toEqual([])
  expect(addedWords("devbox", devbox)).toBe("Added devbox.")

  // Its icon clashes with arc's: it takes a sign.
  const moved = settle({ name: "devbox", icon: "server" }, "key", shown)
  expect(moved).toEqual({
    named: { name: "devbox", icon: "anchor" },
    sameIcon: { name: "arc", icon: "server" },
  })
  expect(settleWords(moved)).toEqual([
    "arc has the server icon, so Add gives the new machine the anchor.",
  ])

  // Both clash.
  const both = settle({ name: "ARC", icon: "server" }, "key", shown)
  expect(both).toEqual({
    named: { name: "ARC 2", icon: "anchor" },
    sameName: "ARC",
    sameIcon: { name: "arc", icon: "server" },
  })
  expect(settleWords(both)).toEqual([
    "ARC is taken, so Add names the new machine ARC 2 and writes that on it.",
    "arc has the server icon, so Add gives the new machine the anchor.",
  ])
  expect(addedWords("arc", both)).toBe(
    "Added ARC 2. Written on it: the name ARC 2 and the anchor icon. Change it in its row."
  )
  // Its write refused: by the name it has, and why.
  expect(addedWords("arc", both, "Too long.")).toBe(
    "Added ARC, but Banda could not write the name ARC 2 and the anchor icon on it: Too long."
  )
  // Nothing clashed: by the name it says, not the key it was added by.
  expect(
    addedWords("box2", settle({ name: "Cloud", icon: "vm" }, "key", shown))
  ).toBe("Added Cloud.")
  // Before its first welcome, by the name Connect found.
  expect(addedWords("arc")).toBe("Added arc.")
})

test("an older engine, which has not the sign, is said, and the name Add wrote stays (#4878)", () => {
  const found = { name: "arc", icon: "server" as const }
  const older = new Refused({
    code: "invalid",
    message: "icon: unknown variant `anchor`, expected one of `laptop`",
  })
  const { settled, failed } = unwritten(settle(found, "key", [found]), older)
  expect(addedWords("arc", settled, failed)).toBe(
    "Added arc 2, but Banda could not write the anchor icon on it: Banda is older there and has no such icon. Update it, then pick one in its row."
  )
  const refused = (message: string) =>
    lacksIcon(new Refused({ code: "invalid", message }))
  expect(
    refused("icon: unknown variant `anchor`, expected one of `laptop`")
  ).toBe(true)
  // A machine.toml it cannot read is said as it is.
  expect(refused("machine.toml:1: expected `=`")).toBe(false)
})

test("a machine never heard has no icon to clash with, and its name counts (#4878)", () => {
  const mini = { name: "mini", icon: "desktop" as const }
  expect(settle(mini, "key", [{ name: "mini" }])).toEqual({
    named: { name: "mini 2", icon: "desktop" },
    sameName: "mini",
  })
  expect(settle({ ...mini, name: "studio" }, "key", [mini]).named.icon).toBe(
    "anchor"
  )
  // One a newer Banda has, drawn as a desktop here, stays its own.
  const newer = { icon: "desktop", lucide: "toaster-9000" }
  expect(settle({ ...newer, name: "studio" }, "key", [mini])).toEqual({
    named: { ...mini, name: "studio" },
  })
})

test("a member who adds a machine is told of a name that stays shared, and of no icon (#4078)", () => {
  const shown = [{ name: "arc", icon: "server" as const }]
  const member = new Refused({
    code: "forbidden",
    message: "Only the owner or an admin of arc changes this.",
  })
  const added = (name: string, error: unknown) => {
    const found = { name, icon: "server" as const }
    const { settled, failed } = unwritten(settle(found, "key", shown), error)
    return addedWords(name, settled, failed)
  }
  expect(added("team", member)).toBe("Added team.")
  expect(added("arc", member)).toBe(
    "Added arc. You have another machine by that name. Only the owner or an admin of arc can rename it."
  )
  // Refused for another cause, that cause is said.
  expect(
    added("arc", new Refused({ code: "forbidden", message: "Not here." }))
  ).toBe("Added arc. You have another machine by that name. Not here.")
  // What failed otherwise is said.
  expect(
    added("team", new Refused({ code: "invalid", message: "Too long." }))
  ).toMatch(/^Added team, but Banda could not write the anchor icon on it: /)
})

test("a Test says what it found, cleaned, or why it found nothing", () => {
  const found: HostTest = {
    state: "found",
    system: "Arch\u202e Linux",
    named: { name: "arc‮", icon: "server" },
    banda: { build: "abc", version: "0.1.0-dev.421" },
    own: { build: "abc", version: "0.1.0-dev.421" },
    engine: null,
  }
  expect(testWords(found, "arc-key")).toEqual({
    found: true,
    title: "Found arc · Arch Linux",
    detail: "banda dev.421, same build",
  })
  expect(foundNamed(found, "arc-key")).toEqual({ name: "arc", icon: "server" })
  // From a banda before names, with no system: by the key, or address.
  const older: HostTest = {
    ...found,
    system: null,
    named: null,
    banda: { build: "def", version: "0.1.0-dev.418" },
  }
  expect(testWords(older, "roma@devbox")).toEqual({
    found: true,
    title: "Found roma@devbox",
    detail: "banda dev.418, dev.421 here",
  })
  expect(foundNamed(older, "roma@devbox")).toBeUndefined()
  expect(
    testWords({ state: "away", why: "ssh could not reach arc" }, "arc")
  ).toEqual({ found: false, title: "No answer: ssh could not reach arc" })
  expect(
    testWords(
      { state: "refused", why: "no banda-dev found there; set banda" },
      "arc"
    ).title
  ).toBe("Cannot use it: no banda-dev found there; set banda")
  expect(testWords({ state: "signin", url: "https://x" }, "arc").title).toBe(
    "Sign in to Tailscale to reach it"
  )
})

test("what went wrong is Settings' own words, the window's, main's over the bridge, or the engine's", () => {
  expect(
    failedWords(
      new Error(
        "Error invoking remote method 'hostAdd': Error: arc is in hosts.toml already"
      )
    )
  ).toBe("arc is in hosts.toml already")
  expect(
    failedWords(new Refused({ code: "invalid", message: "Too long." }))
  ).toBe("Too long.")
  expect(failedWords(new Error("x"))).toBe("Something went wrong. Try again.")
  // Settings' own words, and the window's without the desktop.
  expect(failedWords(new Told("Set it on arc when it is back"))).toBe(
    "Set it on arc when it is back"
  )
  expect(failedWords(new Error(ELSEWHERE))).toBe(
    "Only Banda's app reaches other machines."
  )
})

test("acts that overlap keep a part busy until the last ends, with the words of the latest still running", () => {
  const testing = { words: "Testing arc…" }
  const adding = { words: "Adding…" }
  expect(shownActs(NO_ACTS)).toEqual({ busy: false })
  const both = started(started(NO_ACTS, testing), adding)
  expect(shownActs(both)).toEqual({ busy: true, doing: "Adding…" })
  // The first to end leaves the other running, and its words shown.
  const left = ended(both, testing)
  expect(shownActs(left)).toEqual({ busy: true, doing: "Adding…" })
  expect(shownActs(ended(left, adding))).toEqual({ busy: false })
  // The latest ending first gives the words back to the one still running.
  expect(shownActs(ended(both, adding))).toEqual({
    busy: true,
    doing: "Testing arc…",
  })
})

test("an act is known by itself: one of two with the same words ends only itself", () => {
  const first = { words: "Working…" }
  const second = { words: "Working…" }
  const both = started(started(NO_ACTS, first), second)
  const left = ended(both, first).running
  expect(left).toHaveLength(1)
  expect(left[0]).toBe(second)
  expect(shownActs(ended(ended(both, second), first)).busy).toBe(false)
})

test("what went wrong stays until the next act starts, whatever ends meanwhile", () => {
  const address = { words: "Working…" }
  const testing = { words: "Testing arc…" }
  const both = started(started(NO_ACTS, testing), address)
  // The address is refused while the Test runs on.
  const refused = ended(both, address, "ssh refuses it")
  expect(shownActs(refused)).toEqual({
    busy: true,
    doing: "Testing arc…",
    problem: "ssh refuses it",
  })
  // The Test ends well: the refusal stays.
  const done = ended(refused, testing)
  expect(shownActs(done)).toEqual({ busy: false, problem: "ssh refuses it" })
  // The next act takes it out.
  expect(shownActs(started(done, testing))).toEqual({
    busy: true,
    doing: "Testing arc…",
  })
})

/** A setting as the look reads it from the file, or from Banda's own. */
const setting = (value: boolean, layer = "file") => ({
  value,
  from: { layer },
})

/** What an engine's `machines.get` answers, kept awake as `awake` says. */
const naming = (awake?: object, more: object = {}) => ({
  name: "m1pro",
  icon: "laptop",
  found: { name: "m1pro", icon: "laptop" },
  ...(awake && { awake }),
  ...more,
})

test("this machine stays awake as the look reads its machine.toml, else as its engine said, else as Banda does by itself", () => {
  // Banda's own: awake while Agents work, not for being plugged in.
  expect(awakeOn("awake-while-working", undefined)).toBe(true)
  expect(awakeOn("awake-plugged-in", undefined)).toBe(false)
  // The look reads the file, so a change by hand shows.
  const keyed = {
    "awake-while-working": setting(false),
    "awake-plugged-in": setting(true),
  }
  expect(awakeOn("awake-while-working", keyed)).toBe(false)
  expect(awakeOn("awake-plugged-in", keyed)).toBe(true)
  // Before the look comes, as the engine says; the look wins once there.
  const said = naming({ while_working: false, plugged_in: true })
  expect(awakeOn("awake-while-working", {}, said)).toBe(false)
  expect(awakeOn("awake-plugged-in", {}, said)).toBe(true)
  const defaults = { "awake-plugged-in": setting(false, "defaults") }
  expect(awakeOn("awake-plugged-in", defaults, said)).toBe(false)
  // An engine before it, or one that says it otherwise, says nothing.
  expect(awakeSaid(naming())).toBeUndefined()
  expect(awakeSaid(naming({ while_working: "yes", plugged_in: true }))).toBe(
    undefined
  )
  expect(awakeSaid(null)).toBeUndefined()
  expect(awakeOn("awake-while-working", {}, naming())).toBe(true)
})

test("a switch shows what the Person set until its file says otherwise, and Banda's own takes the line out", () => {
  const line = setting(false)
  expect(shownOn(false, line)).toBe(false)
  // Written, and the file not heard yet: as it was set.
  const wrote = { to: line, was: false, on: true }
  expect(shownOn(false, line, wrote)).toBe(true)
  // The file heard: as it says, whatever was set.
  expect(shownOn(true, setting(true), wrote)).toBe(true)
  expect(shownOn(true, setting(true), { ...wrote, on: false })).toBe(true)
  // Heard again as it was, by hand or from another machine: as the file
  // says, not as the Person set it before.
  expect(shownOn(false, setting(false), wrote)).toBe(false)
  // Nothing heard of the file, as before the look comes: as it was set,
  // while what the engine said is still what it said then.
  const unheard = { ...wrote, to: undefined }
  expect(shownOn(false, undefined, unheard)).toBe(true)
  expect(shownOn(true, undefined, { ...unheard, on: false })).toBe(true)
  // Banda's own value takes the Person's line out; the other is written.
  expect(awakeValue("awake-plugged-in", true)).toBe(true)
  expect(awakeValue("awake-plugged-in", false)).toBeNull()
  expect(awakeValue("awake-while-working", false)).toBe(false)
  expect(awakeValue("awake-while-working", true)).toBeNull()
})

test("this machine's switches say what each does, and its lid as its system does it", () => {
  expect(AWAKE_ROWS.map((row) => [row.title, row.about("arc")])).toEqual([
    [
      "Stay awake while Agents work",
      "arc does not sleep by itself while a Turn runs here, and for 10 minutes after. Its screen sleeps as usual.",
    ],
    [
      "Stay awake while plugged in",
      "While on power, arc never sleeps by itself, so other machines can reach it.",
    ],
  ])
  expect(lidWords("m1pro", "macOS 26.1")).toBe(
    "A closed lid still sleeps m1pro. Banda does not change its settings."
  )
  for (const system of ["Arch Linux", "Windows 11 Pro", undefined, 42])
    expect(lidWords("arc", system)).toBe(
      "A closed lid does what arc's own settings say. Banda does not change them."
    )
})

test("another machine's switch is set there while it is live, as its engine says, and is off and still while it is away", () => {
  const mac = naming(
    { while_working: true, plugged_in: true },
    { battery: true, system: "macOS 26.1" }
  )
  expect(pluggedInThere("m1pro", true, mac)).toEqual({
    on: true,
    can: true,
    about: "Set on m1pro. A closed lid still sleeps it.",
  })
  const linux = naming(
    { while_working: true, plugged_in: false },
    { battery: true, system: "Arch Linux" }
  )
  expect(pluggedInThere("arc", true, linux)).toEqual({
    on: false,
    can: true,
    about: "Set on arc. A closed lid does what its own settings say.",
  })
  // No battery, no lid.
  const server = naming({ while_working: true, plugged_in: true })
  expect(pluggedInThere("devbox", true, server).about).toBe("Set on devbox.")
  // Away: off, and not to be turned, whatever it said before.
  expect(pluggedInThere("m1pro", false, mac)).toEqual({
    on: false,
    can: false,
    about: "Set it on m1pro when it is back.",
  })
  // Asked, and no answer yet.
  expect(pluggedInThere("m1pro", true, undefined)).toEqual({
    on: false,
    can: false,
    about: "Set on m1pro.",
  })
  // A Banda there from before it, or one that refused.
  for (const said of [naming(), null])
    expect(pluggedInThere("m1pro", true, said)).toEqual({
      on: false,
      can: false,
      about: "Update Banda on m1pro to set it here.",
    })
})

test("another machine says why it is awake under its Battery, or on its own as Awake where it has none", () => {
  const battery = { percent: 42, charging: false, on_power: false, left: 122 }
  expect(powerRow({ battery, awake: "working" }, 2)).toEqual({
    key: "battery",
    title: "Battery",
    about: "Kept awake: 2 Agents work there.",
  })
  // A desktop, a server: the same line, as Awake.
  expect(powerRow({ awake: "working" }, 2)).toEqual({
    key: "awake",
    title: "Awake",
    about: "Kept awake: 2 Agents work there.",
  })
  expect(powerRow({ awake: "plugged-in" }, 0)?.about).toBe(
    "Kept awake: plugged in, its switch on."
  )
  // Held by nothing: it says so, as its hover does.
  expect(powerRow({ awake: null }, 0)).toEqual({
    key: "awake",
    title: "Awake",
    about: "Sleeps by itself when idle.",
  })
  // Before its engine says it, from one older than it, or away: none.
  expect(powerRow(undefined, 2)).toBeUndefined()
})

test("a machine with no Banda says what Install would put there", () => {
  expect(
    testWords(
      {
        state: "missing",
        system: "Ubuntu 24.04",
        arch: "x86_64",
        version: "0.1.0-dev.642",
      },
      "devbox"
    )
  ).toEqual({
    found: true,
    title: "Found devbox · Ubuntu 24.04 · x64",
    detail:
      "No Banda there yet. Banda dev.642 is put in devbox's own folder; it then updates itself.",
  })
  expect(
    testWords(
      { state: "missing", system: null, arch: "arm64", version: "0.2.0" },
      "m1"
    ).title
  ).toBe("Found m1 · arm64")
})

test("Install's warning is a step of its own, said as install.sh says it", () => {
  const steps = installSteps(
    [
      "version 0.1.0-dev.700",
      "downloading banda-dev-0.1.0-dev.700-engine-linux-x86_64.tar.gz 55000000",
      "checked banda-dev-0.1.0-dev.700-engine-linux-x86_64.tar.gz",
      "warning no Node 22 or newer for its Agents: this release carries none, and the PATH here has Node 18",
      "installed 0.1.0-dev.700 /home/roma/.local/share/banda-dev/engine/0.1.0-dev.700",
    ],
    "devbox"
  )
  expect(steps.map((step) => step.words)).toEqual([
    "Downloaded dev.700 (55 MB), on devbox",
    "Checked",
    "Putting it in place",
    "No Node 22 or newer for its Agents: this release carries none, and the PATH here has Node 18",
    "Starting its engine",
  ])
})

test("Install's steps are its lines in words, the last still running", () => {
  const said = [
    "machine linux x86_64 Ubuntu 24.04",
    "version 0.1.0-dev.642",
    "downloading banda-dev-0.1.0-dev.642-engine-linux-x86_64.tar.gz 68123456",
  ]
  expect(installSteps(said, "devbox")).toEqual([
    { words: "Downloading dev.642 (68 MB), on devbox", done: false },
  ])
  expect(
    installSteps(
      [...said, "checked banda-dev-0.1.0-dev.642-engine-linux-x86_64.tar.gz"],
      "devbox"
    )
  ).toEqual([
    { words: "Downloaded dev.642 (68 MB), on devbox", done: true },
    { words: "Checked", done: true },
    { words: "Putting it in place", done: false },
  ])
  expect(
    installSteps(
      [
        ...said,
        "checked banda-dev-0.1.0-dev.642-engine-linux-x86_64.tar.gz",
        "installed 0.1.0-dev.642 /home/roma/.local/share/banda-dev/engine/0.1.0-dev.642",
      ],
      "devbox"
    ).at(-1)
  ).toEqual({ words: "Starting its engine", done: false })
  expect(
    installSteps(
      [
        "version 0.1.0-dev.642",
        "present 0.1.0-dev.642 /home/r/.local/share/banda-dev/engine/0.1.0-dev.642",
      ],
      "devbox"
    )
  ).toEqual([
    { words: "dev.642 is on devbox already", done: true },
    { words: "Starting its engine", done: false },
  ])
})

test("a terminal's line keeps each argument whole, quoting only what is not plain", () => {
  expect(
    shellLine(["-t", "-o", "LogLevel=INFO", "--", "roma@devbox", "claude"])
  ).toBe("-t -o LogLevel=INFO -- roma@devbox claude")
  expect(shellLine(["my box", "it's"])).toBe(`'my box' 'it'\\''s'`)
})

test("the door's switch says how the machine's door on the tailnet stands, as its engine says (ADR 0152, decision 4)", () => {
  const at = "https://arc.example.ts.net"
  const off = { wanted: false, pending: false }
  expect(servedWords("arc", true, { ...off, wanted: true, at })).toBe(
    "Banda serves its door on your tailnet, at arc.example.ts.net."
  )
  const why = "Tailscale is not on this machine."
  expect(servedWords("arc", true, { ...off, wanted: true, why })).toBe(why)
  // A take-down that failed says so while off too.
  expect(servedWords("arc", true, { ...off, why })).toBe(why)
  expect(servedWords("arc", true, { wanted: true, pending: true })).toBe(
    "Asking Tailscale to serve its door…"
  )
  expect(servedWords("arc", true, { wanted: false, pending: true })).toBe(
    "Taking its door down…"
  )
  expect(servedWords("arc", true, { ...off, wanted: true })).toBe(
    "Tailscale has not said where it serves the door."
  )
  expect(servedWords("arc", true, off)).toContain("reaches arc.")
  expect(servedWords("arc", true, undefined)).toBe("Asking…")
  expect(servedWords("arc", false, undefined)).toBe(`${awayWords("arc")}.`)
})

test("a machine added says the devices it let in there, its window let in on the others, and the machines that did not answer or refused (ADR 0152, decision 6)", () => {
  const none = {
    brought: [],
    sent: [],
    missed: [],
    adminOnly: [],
    refused: [],
  }
  expect(broughtWords("harbor", none)).toBeUndefined()
  expect(broughtWords("harbor", { ...none, brought: ["Roma's iPhone"] })).toBe(
    "Roma's iPhone reaches harbor now."
  )
  expect(
    broughtWords("harbor", {
      ...none,
      brought: ["Roma's iPhone", "arc", "Safari"],
    })
  ).toBe(
    "Your 3 other devices reach harbor now: Roma's iPhone, arc and Safari."
  )
  expect(broughtWords("harbor", { ...none, sent: ["harbor"] })).toBe(
    "What was paired on harbor reaches your other machines now: harbor."
  )
  expect(
    broughtWords("harbor", {
      ...none,
      missed: ["devbox"],
      refused: ["arc: This key is paired already."],
    })
  ).toBe(
    "devbox did not answer: harbor and your devices there are not let in on each other. Refused on arc: This key is paired already."
  )
})

test("a machine that lets only an admin see its devices is said to answer, never not to (#2835)", () => {
  const none = {
    brought: [],
    sent: [],
    missed: [],
    adminOnly: [],
    refused: [],
  }
  expect(broughtWords("arcm", { ...none, adminOnly: ["arcm"] })).toBe(
    "arcm answers."
  )
  expect(broughtWords("arcm", { ...none, adminOnly: ["arcm", "pi"] })).toBe(
    "arcm and pi answer."
  )
})

test("a machine removed from the network says who did not hear of it: the removed one, and the machines that did not answer", () => {
  expect(expelledWords("arc", { missed: [], heard: true })).toBeUndefined()
  expect(expelledWords("arc", { missed: ["devbox"], heard: true })).toBe(
    "devbox did not answer, and trusts arc for now."
  )
  expect(expelledWords("arc", { missed: ["devbox", "pi"], heard: false })).toBe(
    "arc did not hear of it: your devices are let in there until it does. devbox and pi did not answer, and trust arc for now."
  )
})

test("Add a machine offers the machines near that it reaches not, by host key or by door (ADR 0152, decision 5)", () => {
  const near = [
    { name: "harbor", door: "https://harbor.t.ts.net", host_key: "h" },
    { name: "arc", door: "https://arc.t.ts.net", host_key: "a" },
    { name: "devbox", door: "https://devbox.t.ts.net", host_key: "d" },
    // Another machine of the same name is another machine.
    { name: "arc", door: "https://arc2.t.ts.net", host_key: "a2" },
  ]
  expect(
    nearOffered(near, [
      { hostKey: "a" },
      { door: "https://devbox.t.ts.net" },
      {},
    ]).map((one) => one.door)
  ).toEqual(["https://harbor.t.ts.net", "https://arc2.t.ts.net"])
  expect(nearOffered(near, [])).toEqual(near)
})

test("the Network line says what the machine lacks since when, then the engine's why (#2831)", () => {
  const since = new Date(2026, 11, 10, 10, 41).getTime()
  const why = "arcm does not answer by its key at relay.banda.so."
  const unmet = { host_key: "k", since, why }
  expect(unmetWords("arcm", unmet, since + 60_000)).toBe(
    `arcm has not had this machine's changes since 10:41: Quiet, devices, machines. ${why}`
  )
  // Not met since another day: the line says which.
  const later = new Date(2026, 11, 20, 9, 0).getTime()
  expect(unmetWords("arcm", unmet, later)).toMatch(/since Dec 10, 10:41:/)
})
