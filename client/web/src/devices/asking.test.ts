import { type Code, type Engine, Refused } from "@banda/contract"
import type { Ask, PairedDevice } from "@banda/contract/network"
import { readdirSync, readFileSync } from "node:fs"
import { join } from "node:path"
import { expect, test, vi } from "vitest"
import { allow, askedWords, bringIn, hearAsking, named } from "./asking"

const ASK: Ask = {
  code: "4F7K-92QD",
  name: "Safari on macOS",
  kind: "browser",
  origin: "https://arc.example.ts.net",
  asked_at: 1_000,
  until: 301_000,
}

/** A machine's engine: what it paired the device as, where its door is
 * served, and what it was asked. `away` refuses every command. */
function machine(id: string, doors: string[] | "away") {
  const device = {
    id,
    key: "its-key",
    name: ASK.name,
    kind: ASK.kind,
    origin: ASK.origin,
  }
  const command = vi.fn<
    (method: string, params: unknown) => Promise<typeof device>
  >(async () => {
    if (doors === "away") throw new Error("away")
    return device
  })
  const call = vi.fn(async () => ({
    host_key: `key-of-${id}`,
    devices: [],
    doors,
  }))
  return { command, device, it: { command, call } as unknown as Engine }
}

test("a window hears who asks at a door, and no one once its engine ends the stream", () => {
  const stream = vi.fn(
    (
      _project: undefined,
      _method: string,
      _params: object,
      piece: (asking: Ask[]) => void,
      end: () => void
    ) => {
      piece([ASK])
      end()
      return () => {}
    }
  )
  const heard = vi.fn()
  hearAsking({ stream } as unknown as Engine, heard)
  expect(stream.mock.calls[0]!.slice(0, 3)).toEqual([
    undefined,
    "network.asking",
    {},
  ])
  expect(heard.mock.calls).toEqual([[[ASK]], [[]]])
})

test("a device allowed where it asked is paired on the others by the key it proved there, and one that refuses is named", async () => {
  const arc = machine("on-arc", ["https://arc.example.ts.net"])
  const devbox = machine("on-devbox", ["https://devbox.example.ts.net"])
  const mac = machine("on-mac", "away")
  const done = await allow({ engine: arc.it, name: "arc" }, ASK.code, [
    { engine: devbox.it, name: "devbox" },
    { engine: mac.it, name: "this Mac" },
  ])
  expect(arc.command.mock.calls[0]).toEqual([
    "network.allow",
    { code: "4F7K-92QD" },
  ])
  expect(devbox.command.mock.calls[0]).toEqual([
    "network.add",
    {
      key: "its-key",
      name: "Safari on macOS",
      kind: "browser",
      origin: "https://arc.example.ts.net",
      again: true,
    },
  ])
  expect(done).toEqual({ device: arc.device, missed: ["this Mac"] })
  // Each machine it joined is handed the other, by its own host key and
  // door, with the device it is there; the one that refused, nothing.
  expect(arc.command.mock.calls[1]).toEqual([
    "network.hand",
    {
      device: "on-arc",
      machines: [
        {
          name: "devbox",
          host_key: "key-of-on-devbox",
          door: "https://devbox.example.ts.net",
          device: "on-devbox",
        },
      ],
    },
  ])
  expect(devbox.command.mock.calls[1]).toEqual([
    "network.hand",
    {
      device: "on-devbox",
      machines: [
        {
          name: "arc",
          host_key: "key-of-on-arc",
          door: "https://arc.example.ts.net",
          device: "on-arc",
        },
      ],
    },
  ])
  expect(mac.command).toHaveBeenCalledTimes(1)
})

test("a machine that serves its door nowhere is handed to no device, and one machine alone hands nothing", async () => {
  const arc = machine("on-arc", ["https://arc.example.ts.net"])
  const mac = machine("on-mac", [])
  await allow({ engine: arc.it, name: "arc" }, ASK.code, [
    { engine: mac.it, name: "this Mac" },
  ])
  expect(arc.command.mock.calls[1]).toEqual([
    "network.hand",
    { device: "on-arc", machines: [] },
  ])
  expect(mac.command.mock.calls[1]![1]).toMatchObject({
    machines: [{ name: "arc", door: "https://arc.example.ts.net" }],
  })
  // Only where it asked: no other machine hears of it, and no list goes.
  const alone = machine("on-arc", ["https://arc.example.ts.net"])
  const only = await allow({ engine: alone.it, name: "arc" }, ASK.code)
  expect(only.missed).toEqual([])
  expect(alone.command).toHaveBeenCalledTimes(1)
})

test("a device not allowed where it asked is paired nowhere", async () => {
  const arc = machine("on-arc", "away")
  const devbox = machine("on-devbox", [])
  await expect(
    allow({ engine: arc.it, name: "arc" }, ASK.code, [
      { engine: devbox.it, name: "devbox" },
    ])
  ).rejects.toThrow("away")
  expect(devbox.command).not.toHaveBeenCalled()
})

/** A machine that paired `devices`, served at `door`, which pairs what it
 * is asked to by a new ID, and notes each command. */
function holding(name: string, devices: PairedDevice[], door?: string) {
  const paired = [...devices]
  const command = vi.fn(async (method: string, params: unknown) => {
    // Its engine makes it one network with none of these, as with one
    // from before the network.
    if (method === "network.unite") return { united: false }
    if (method !== "network.add") return null
    const one = {
      ...(params as Omit<PairedDevice, "id" | "added_at" | "here">),
      id: `${(params as { key: string }).key}@${name}`,
      here: false,
      added_at: 1,
    } as PairedDevice
    paired.push(one)
    return one
  })
  const call = vi.fn(async () => ({
    host_key: `key-of-${name}`,
    devices: [...paired],
    doors: door === undefined ? [] : [door],
  }))
  const engine = { command, call } as unknown as Engine
  return { command, at: { engine, name }, adds: () => addsOf(command) }
}

const addsOf = (command: ReturnType<typeof vi.fn>) =>
  command.mock.calls
    .filter(([method]) => method === "network.add")
    .map(([, params]) => (params as { key: string }).key)

const handsOf = (command: ReturnType<typeof vi.fn>) =>
  Object.fromEntries(
    command.mock.calls
      .filter(([method]) => method === "network.hand")
      .map(([, params]) => {
        const { device, machines } = params as {
          device: string
          machines: { name: string }[]
        }
        return [device, machines.map(({ name }) => name)]
      })
  )

const paired = (key: string, on: string, more: Partial<PairedDevice> = {}) =>
  ({
    id: `${key}@${on}`,
    key,
    name: key,
    kind: "phone",
    origin: "https://there.example.ts.net",
    here: false,
    added_at: 1,
    ...more,
  }) as PairedDevice

test("a machine joined lets in the Person's devices from the others, and its own window on them, each handed the doors; and leaves what the Person let in on one alone (ADR 0152, decision 6)", async () => {
  // The phone is on arc and devbox, handed devbox on arc before; the
  // tablet on arc alone, as the Person let it; arc's window on arc.
  const arc = holding(
    "arc",
    [
      paired("phone", "arc", {
        machines: [
          {
            name: "devbox",
            host_key: "key-of-devbox",
            door: "https://devbox.ts.net",
            device: "phone@devbox" as PairedDevice["id"],
          },
        ],
      }),
      paired("tablet", "arc"),
      // This window is arc's: one key at every door.
      paired("this-window", "arc", { kind: "desktop", here: true }),
      paired("arc-browser", "arc", { kind: "browser" }),
    ],
    "https://arc.ts.net"
  )
  const devbox = holding("devbox", [paired("phone", "devbox")], undefined)
  // harbor, just joined: its own window, this window's device, and a
  // phone someone else paired there.
  const harbor = holding(
    "harbor",
    [
      paired("harbor-window", "harbor", { kind: "desktop", here: true }),
      paired("this-window", "harbor", { kind: "desktop" }),
      paired("colleague-phone", "harbor"),
    ],
    "https://harbor.ts.net"
  )
  arc.command.mockClear()
  expect(await bringIn(harbor.at, [arc.at, devbox.at])).toEqual({
    brought: ["phone", "tablet", "arc-browser"],
    sent: ["harbor-window"],
    missed: [],
    adminOnly: [],
    refused: [],
  })
  // harbor takes the phone, the tablet and arc's browser; arc and devbox
  // take harbor's window; this window, on both already, nothing.
  expect(harbor.adds()).toEqual(["phone", "tablet", "arc-browser"])
  expect(arc.adds()).toEqual(["harbor-window"])
  expect(devbox.adds()).toEqual(["harbor-window"])
  // The tablet goes to devbox nowhere: between the others, nothing. And
  // nothing of harbor's but its window goes out.
  expect(devbox.adds()).not.toContain("tablet")
  expect(arc.adds()).not.toContain("colleague-phone")
  // Only harbor's own window, the machine brought in, comes back where
  // it was removed; the others' devices stay removed on harbor (#4646).
  const agains = (command: ReturnType<typeof vi.fn>) =>
    command.mock.calls
      .filter(([method]) => method === "network.add")
      .map(([, params]) => (params as { again: boolean }).again)
  expect(agains(harbor.command)).toEqual([false, false, false])
  expect(agains(arc.command)).toEqual([true])
  // Each is handed where else it is paired now, and each machine keeps
  // it beside what it had (`network.hand`): devbox serves no door, so
  // none hands it.
  expect(handsOf(arc.command)).toEqual({
    "phone@arc": ["harbor"],
    "tablet@arc": ["harbor"],
    "arc-browser@arc": ["harbor"],
    "harbor-window@arc": ["harbor"],
  })
  expect(handsOf(harbor.command)).toMatchObject({
    "phone@harbor": ["arc"],
    "harbor-window@harbor": ["arc"],
  })
})

test("a machine's window on some of the others, as after one did not answer, is let in on the rest", async () => {
  const arc = holding(
    "arc",
    [paired("harbor-window", "arc", { kind: "desktop", here: true })],
    "https://arc.ts.net"
  )
  const devbox = holding("devbox", [], "https://devbox.ts.net")
  const harbor = holding(
    "harbor",
    [paired("harbor-window", "harbor", { kind: "desktop", here: true })],
    "https://harbor.ts.net"
  )
  expect(await bringIn(harbor.at, [arc.at, devbox.at])).toMatchObject({
    sent: ["harbor-window"],
  })
  expect(devbox.adds()).toEqual(["harbor-window"])
  expect(arc.adds()).toEqual([])
})

test("a machine that does not answer is named and lets nothing in, and one that refuses says why in its words", async () => {
  const arc = holding(
    "arc",
    [paired("phone", "arc"), paired("tablet", "arc")],
    "https://arc.ts.net"
  )
  const away = {
    engine: {
      call: vi.fn(async () => {
        throw new Error("away")
      }),
      command: vi.fn(),
    } as unknown as Engine,
    name: "devbox",
  }
  const harbor = holding("harbor", [], "https://harbor.ts.net")
  harbor.command.mockImplementationOnce(async () => {
    throw new Refused({
      code: "conflict",
      message: "This key is paired already, as iPhone.",
    })
  })
  expect(await bringIn(harbor.at, [arc.at, away])).toEqual({
    brought: ["tablet"],
    sent: [],
    missed: ["devbox"],
    adminOnly: [],
    refused: ["harbor: This key is paired already, as iPhone."],
  })
  expect(away.engine.command).not.toHaveBeenCalled()
})

/** A machine whose engine refuses: each call answered with `refusal` on
 * an open connection, or, `door`, the connection refused at its door. */
const refusing = (
  name: string,
  refusal: { code: Code; message: string },
  door = false
) => ({
  engine: {
    status: door ? { state: "refused", refusal } : { state: "open" },
    call: vi.fn(async () => {
      throw new Refused(refusal)
    }),
    command: vi.fn(),
  } as unknown as Engine,
  name,
})

const ONLY_AN_ADMIN = {
  code: "forbidden",
  message: "Only the owner or an admin of arc changes this.",
} as const

test("a machine that lets only an admin see its devices, as a member's device is told there, is named apart and lets nothing in, on it or from it (#2835)", async () => {
  const arc = holding("arc", [paired("phone", "arc")], "https://arc.ts.net")
  const arcm = refusing("arcm", ONLY_AN_ADMIN)
  expect(await bringIn(arcm, [arc.at])).toEqual({
    brought: [],
    sent: [],
    missed: [],
    adminOnly: ["arcm"],
    refused: [],
  })
  expect(arcm.engine.command).not.toHaveBeenCalled()
  expect(arc.adds()).toEqual([])
})

test("a machine whose door refuses this device's connection did not answer, whatever its code (#2835)", async () => {
  const arc = holding("arc", [], "https://arc.ts.net")
  const arcm = refusing(
    "arcm",
    { code: "forbidden", message: "This device is not paired here." },
    true
  )
  expect(await bringIn(arcm, [arc.at])).toMatchObject({
    missed: ["arcm"],
    adminOnly: [],
    refused: [],
  })
})

test("a call refused otherwise, or by this window's own machine, says the engine's words, never apart (#2835)", async () => {
  const arcm = refusing("arcm", {
    code: "internal",
    message: "The list did not read.",
  })
  const home = refusing("arc", ONLY_AN_ADMIN)
  expect(await bringIn(arcm, [home])).toMatchObject({
    missed: [],
    adminOnly: [],
    refused: [
      "arcm: The list did not read.",
      "arc: Only the owner or an admin of arc changes this.",
    ],
  })
})

/** A machine that joins a network: it answers its first list, then is
 * away as it ends its sessions, each ask sent `once` failing at once, and
 * answers again after `back` ms; never, if none. */
function rejoining(name: string, back?: number) {
  const it = holding(name, [], `https://${name}.ts.net`)
  const lists = it.at.engine.call as ReturnType<typeof vi.fn>
  const answers = lists.getMockImplementation() as () => Promise<unknown>
  let asked = 0
  lists.mockImplementation(async () => {
    asked += 1
    if (asked === 1) return answers()
    if (back === undefined || Date.now() < back) throw new Error("away")
    return answers()
  })
  return { ...it, lists }
}

test("the machine just united is asked again until it answers through a relay, and named only once its time is up (#4523)", async () => {
  vi.useFakeTimers()
  try {
    const home = holding("arc", [paired("phone", "arc")], "https://arc.ts.net")
    home.command.mockImplementation(async (method: string) =>
      method === "network.unite" ? { united: true } : null
    )
    // Back after three seconds, past the moment it used to be given.
    const slow = rejoining("devbox", Date.now() + 3_000)
    const done = bringIn(slow.at, [home.at])
    await vi.advanceTimersByTimeAsync(4_500)
    expect((await done).missed).toEqual([])
    expect(slow.lists).toHaveBeenCalledTimes(4)
    // Each ask after the union fails at once while it is away.
    expect(slow.lists.mock.calls.slice(1)).toEqual(
      Array(3).fill(["network.list", {}, { once: true }])
    )
    // What arc learned of it meanwhile is read once it answers.
    expect(home.at.engine.call).toHaveBeenCalledTimes(2)
    // Never back: named once its time is up, not waited on for ever.
    const gone = rejoining("pi")
    const never = bringIn(gone.at, [home.at])
    await vi.advanceTimersByTimeAsync(30_000)
    expect((await never).missed).toEqual(["pi"])
  } finally {
    vi.useRealTimers()
  }
})

test("the page pairs a device only in pairOn, which an Allow, an invitation taken and a machine brought in call once each, never a retry of its own (#4646)", () => {
  const src = join(__dirname, "..")
  const files = readdirSync(src, { recursive: true, encoding: "utf8" })
    .filter((file) => /\.tsx?$/.test(file) && !/\.test\.tsx?$/.test(file))
    .filter((file) =>
      readFileSync(join(src, file), "utf8").includes('"network.add"')
    )
  expect(files).toEqual([join("devices", "asking.ts")])
  const asking = readFileSync(join(src, "devices", "asking.ts"), "utf8")
  expect(asking.match(/pairOn\(/g)).toHaveLength(3)
})

test("an asking says its kind, when it asked and the page's address it asks from", () => {
  expect(askedWords(ASK, 1_500)).toBe(
    "Browser · asked now · from arc.example.ts.net"
  )
  expect(askedWords({ ...ASK, kind: "phone" }, 121_000)).toBe(
    "Phone · asked 2m ago · from arc.example.ts.net"
  )
  expect(askedWords({ ...ASK, origin: "http://127.0.0.1:22633" }, 1_500)).toBe(
    "Browser · asked now · from 127.0.0.1:22633"
  )
  expect(askedWords({ ...ASK, kind: "cli", origin: undefined }, 1_500)).toBe(
    "CLI · asked now · not from a page"
  )
})

test("machines read as a row", () => {
  expect(named(["arc"])).toBe("arc")
  expect(named(["arc", "this Mac"])).toBe("arc and this Mac")
  expect(named(["arc", "devbox", "this Mac"])).toBe("arc, devbox and this Mac")
})
