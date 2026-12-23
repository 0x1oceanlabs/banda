import type { Machine } from "@banda/contract/network"
import { expect, test, vi } from "vitest"

import { runsOn, Engine, PING, type Status } from "@banda/contract"
import type { Listed } from "./tasks"

import { admission, FIRST, followNetwork, hosts, keyed } from "./hosts"
import { link } from "./link"
import type { Paired } from "./pairing"
import { fakeNative } from "./testing"

const paired: Paired = {
  device: "d-first",
  hostKey: "key-first",
  address: "machine:key-first@https://relay.example",
}
const machine = (name: string, more: Partial<Machine> = {}): Machine => ({
  name,
  host_key: `key-${name}`,
  device: `d-${name}` as Machine["device"],
  relay: "https://relay.example",
  ...more,
})
const arcKey = admission(machine("arc"))
const macKey = admission(machine("mac"))

const made = () => {
  const native = fakeNative()
  const never = () => () => {}
  return { native, hosts: hosts(native, link(native), paired, never) }
}
const names = (told: { name: string }[][]) =>
  told.map((hosts) => hosts.map(({ name }) => name))

test("the machines are keyed by host key, none without a relay, none twice, and never the one paired at", () => {
  const by = keyed(
    [
      machine("arc"),
      machine("arc", { host_key: "key-arc-2" }),
      machine("arc"),
      machine("mac", { relay: undefined }),
      machine("old", { host_key: paired.hostKey }),
      machine(FIRST, { host_key: "key-named-first" }),
    ],
    paired
  )
  expect([...by.keys()]).toEqual([
    "key-arc.d-arc",
    "key-arc-2.d-arc",
    "key-named-first.d-first",
  ])
})

test("the phone has the machine it paired at, and each it is handed, as they change", () => {
  const { hosts } = made()
  const told: { name: string; state: string }[][] = []
  const stop = hosts.follow((now) => told.push(now))
  expect(told).toEqual([
    [expect.objectContaining({ name: FIRST, state: "live" })],
  ])
  hosts.hand([machine("arc")])
  // The same handed again tells nothing.
  hosts.hand([machine("arc")])
  hosts.hand([machine("arc"), machine("mac")])
  expect(names(told)).toEqual([
    [FIRST],
    [FIRST, arcKey],
    [FIRST, arcKey, macKey],
  ])
  stop?.()
  hosts.hand([])
  expect(told).toHaveLength(3)
})

test("each machine is reached by its own key, as the device the phone is there", async () => {
  const { hosts } = made()
  hosts.hand([machine("arc")])
  expect(await hosts.engine(FIRST)).toMatchObject({
    url: paired.address,
    door: { device: "d-first", hostKey: "key-first" },
  })
  expect(await hosts.engine(arcKey)).toMatchObject({
    url: "machine:key-arc@https://relay.example",
    door: { device: "d-arc", hostKey: "key-arc" },
  })
  await expect(hosts.engine("nowhere")).rejects.toThrow(/not let in/)
})

test("what was handed is kept for the next start, so the rest answer while the first is off", () => {
  const native = fakeNative()
  const never = () => () => {}
  hosts(native, link(native), paired, never).hand([machine("arc")])
  const again = hosts(native, link(native), paired, never)
  const told: { name: string }[][] = []
  again.follow((now) => told.push(now))
  expect(names(told)).toEqual([[FIRST, arcKey]])
})

test("what is kept and does not read is none", () => {
  const native = fakeNative()
  native.write("machines.json", "{ not json")
  const told: { name: string }[][] = []
  hosts(native, link(native), paired, () => () => {}).follow((now) =>
    told.push(now)
  )
  expect(names(told)).toEqual([[FIRST]])
})

test("a page is shown at its machine: the one paired at, or one handed, by its own key and device", async () => {
  const { hosts } = made()
  expect(hosts.at(FIRST)).toBe(paired)
  expect(hosts.at(arcKey)).toBeUndefined()
  hosts.hand([machine("arc")])
  const arc = hosts.at(arcKey)
  expect(arc).toEqual({
    device: "d-arc",
    hostKey: "key-arc",
    address: "machine:key-arc@https://relay.example",
  })
  // The same until the machines are handed anew: a screen is not made
  // again for a place that did not change.
  expect(hosts.at(arcKey)).toBe(arc)
  expect(await hosts.engine(arcKey)).toMatchObject({
    url: arc!.address,
    door: { device: "d-arc", hostKey: "key-arc" },
  })
  hosts.hand([])
  expect(hosts.at(arcKey)).toBeUndefined()
})

test("a machine is named as its own engine says it, and the one paired at by no key", () => {
  const { hosts } = made()
  hosts.hand([machine("arc")])
  const named = hosts.names
  expect(named.seen(FIRST).name).toBe("")
  expect(named.seen(arcKey).name).toBe("arc")
  const heard: string[] = []
  let tell: (status: Status) => void = () => undefined
  const engine = {
    watch: (watcher: (status: Status) => void) => {
      tell = watcher
      return () => undefined
    },
  } as unknown as Engine
  named.follow(engine, FIRST, ({ name }) => heard.push(name))
  tell({ state: "connecting" })
  tell({ state: "open", named: { name: "arc" } } as unknown as Status)
  expect(heard).toEqual(["arc"])
})

test("two machines of one name can trade places without moving the open page", () => {
  const { hosts } = made()
  const a = machine("arc")
  const b = machine("arc", { host_key: "second" })
  hosts.hand([a, b])
  const open = hosts.at(admission(a))
  hosts.hand([b, a])
  expect(hosts.at(admission(a))).toBe(open)
  hosts.hand([b])
  expect(hosts.at(admission(a))).toBeUndefined()
  expect(hosts.at(admission(b))?.hostKey).toBe("second")
})

test("a new pairing never takes the previous pairing's machines", () => {
  const { native, hosts: mine } = made()
  mine.hand([machine("arc")])
  const again = hosts(
    native,
    link(native),
    { ...paired, device: "another" },
    () => () => {}
  )
  expect(again.at(arcKey)).toBeUndefined()
})

test("KeptHosts dials both doors over the phone link without a local engine", async () => {
  const native = fakeNative()
  const made = link(native)
  const restore = runsOn(made.runs)
  const port = hosts(native, made, paired, () => () => {})
  const stream = vi.spyOn(Engine.prototype, "stream")
  let now: Listed | undefined
  // Hermes on the Pixel has no toSorted. The first list goes through
  // the core's Project picker even before it has any Projects (#4532).
  const sorted = vi
    .spyOn(Array.prototype, "toSorted")
    .mockImplementation(() => {
      throw new TypeError("toSorted is unavailable on the phone")
    })
  let stop: (() => void) | undefined
  try {
    stop = followNetwork(port, (listed) => {
      now = listed
    })
    port.hand([machine("arc")])
    await new Promise((resolve) => setTimeout(resolve, 0))
    expect(
      [...native.opened.values()].map(({ address }) => address).sort()
    ).toEqual([paired.address, port.at(arcKey)!.address].sort())
    expect(now?.machines.map(({ key }) => key)).toEqual([FIRST, arcKey])
    // The phone shows the link to each machine, but no battery.
    const methods = stream.mock.calls.map(([, method]) => method)
    expect(methods).toContain("network.machines")
    expect(methods).not.toContain("machine.power")
    port.hand([])
    expect(now?.machines.map(({ key }) => key)).toEqual([FIRST])
    expect(
      [...native.opened.values()].find((one) => one.address !== paired.address)
        ?.closed
    ).toBe(true)
  } finally {
    sorted.mockRestore()
    stream.mockRestore()
    stop?.()
    restore()
  }
})

test("a link silent before its welcome can be retried from the Inbox", async () => {
  vi.useFakeTimers()
  const native = fakeNative()
  const made = link(native)
  const restore = runsOn(made.runs)
  const fronts = new Set<() => void>()
  const port = hosts(native, made, paired, (take) => {
    fronts.add(take)
    return () => void fronts.delete(take)
  })
  let latest: Listed | undefined
  const stop = followNetwork(port, (now) => {
    latest = now
  })
  try {
    await vi.advanceTimersByTimeAsync(1)
    expect(latest?.machines[0]?.status.state).toBe("connecting")
    await vi.advanceTimersByTimeAsync(PING.every * 3)
    expect(latest?.machines[0]?.status.state).toBe("away")
    // Let go as silent, it waits for its next try: one dial now, away
    // until that is heard.
    expect(native.opened.get(1)?.closed).toBe(true)
    for (const take of fronts) take()
    await vi.advanceTimersByTimeAsync(1)
    expect(native.opened.size).toBe(2)
    expect(native.opened.get(2)?.closed).toBe(false)
    expect(latest?.machines[0]?.status.state).toBe("away")
    // Asked for again and again, it is left while it is young.
    for (const take of fronts) take()
    await vi.advanceTimersByTimeAsync(PING.quiet - 10)
    for (const take of fronts) take()
    await vi.advanceTimersByTimeAsync(1)
    expect(native.opened.size).toBe(2)
    expect(native.opened.get(2)?.closed).toBe(false)
    // Then another takes its place.
    await vi.advanceTimersByTimeAsync(10)
    for (const take of fronts) take()
    await vi.advanceTimersByTimeAsync(1)
    expect(native.opened.size).toBe(3)
    expect(native.opened.get(2)?.closed).toBe(true)
    expect(native.opened.get(3)?.closed).toBe(false)
  } finally {
    stop()
    restore()
    vi.useRealTimers()
  }
})

test.each([
  ["forbidden", "new", 1],
  ["revoked", "new", 0],
  ["forbidden", "saved", 0],
  ["forbidden", "unsigned", 0],
  ["forbidden", "another", 0],
  ["forbidden", "answered", 0],
  ["forbidden", "removed", 0],
] as const)(
  "a %s greeting of a %s machine gets %s more try while the pairing arrives",
  async (code, caseOf, retries) => {
    vi.useFakeTimers()
    const native = fakeNative()
    const made = link(native)
    const restore = runsOn(made.runs)
    const port = hosts(native, made, paired, () => () => {})
    const mac = machine("mac")
    const arc = machine("arc")
    port.hand(caseOf === "saved" ? [mac, arc] : [mac])
    const engines: Engine[] = []
    const stop = followNetwork(
      port,
      () => {},
      (engine) => {
        engines.push(engine)
        vi.spyOn(engine, "watch")
        return () => {}
      }
    )
    const say = (engine: Engine, status: Status) => {
      vi.spyOn(engine, "status", "get").mockReturnValue(status)
      for (const [hear] of vi.mocked(engine.watch).mock.calls) hear(status)
    }
    try {
      // A refused sibling neither stops nor shares the new greeting.
      say(engines[1]!, {
        state: "refused",
        signed: true,
        refusal: { code: "revoked", message: "no" },
      })
      port.hand([mac, arc])
      // A slow first answer can take longer than the wait itself.
      await vi.advanceTimersByTimeAsync(6100)
      expect(engines).toHaveLength(3)
      const first = engines[2]!
      if (caseOf === "answered")
        say(first, {
          state: "open",
          engine: "0.0.0",
          modules: [],
          boot: "test",
        })
      const refused: Status = {
        state: "refused",
        ...(caseOf !== "unsigned" && { signed: true }),
        ...(caseOf === "another" && { another: true }),
        refusal: { code, message: "no" },
      }
      say(first, refused)
      const still = caseOf === "removed" ? [mac] : [mac, arc]
      port.hand(still)
      await vi.advanceTimersByTimeAsync(4500)
      expect(engines).toHaveLength(3)
      await vi.advanceTimersByTimeAsync(1000)
      expect(engines).toHaveLength(3 + retries)
      // Neither a second refusal nor a change elsewhere starts a loop.
      if (retries) say(engines[3]!, refused)
      port.hand([{ ...mac, name: "Mac" }, ...still.slice(1)])
      await vi.advanceTimersByTimeAsync(5500)
      expect(engines).toHaveLength(3 + retries)
    } finally {
      stop()
      vi.restoreAllMocks()
      restore()
      vi.useRealTimers()
    }
  }
)

test("a relay change interrupts a dial to the old relay before its welcome", async () => {
  const native = fakeNative()
  const made = link(native)
  const restore = runsOn(made.runs)
  const port = hosts(native, made, paired, () => () => {})
  const stream = vi.spyOn(Engine.prototype, "stream")
  port.hand([machine("arc")])
  const stop = followNetwork(port, () => {})
  try {
    await new Promise((resolve) => setTimeout(resolve, 0))
    const old = [...native.opened.values()].find(
      (one) => one.address === port.at(arcKey)?.address
    )
    expect(old?.closed).toBe(false)
    const hand = stream.mock.calls.find(
      ([, method]) => method === "network.machines"
    )![3]
    hand([machine("arc", { relay: "https://new.example" })])
    await new Promise((resolve) => setTimeout(resolve, 0))
    expect(old?.closed).toBe(true)
    expect(
      [...native.opened.values()]
        .filter((one) => !one.closed)
        .map((one) => one.address)
    ).toEqual([paired.address, "machine:key-arc@https://new.example"])
  } finally {
    stop()
    stream.mockRestore()
    restore()
  }
})

test("a new device ID gets its own session while a new relay keeps the same admission", async () => {
  const { hosts } = made()
  const arc = machine("arc")
  hosts.hand([arc])
  const first = hosts.at(arcKey)
  const moved = { ...arc, relay: "https://new.example" }
  expect(hosts.hand([moved])).toEqual([arcKey])
  expect(hosts.at(arcKey)).not.toBe(first)
  expect(await hosts.engine(arcKey)).toMatchObject({
    url: "machine:key-arc@https://new.example",
    door: { device: "d-arc" },
  })
  const replaced = machine("arc", {
    device: "replacement" as Machine["device"],
  })
  expect(hosts.hand([replaced])).toEqual([])
  expect(hosts.at(arcKey)).toBeUndefined()
  await expect(hosts.engine(arcKey)).rejects.toThrow(/not let in/)
  expect(hosts.at(admission(replaced))?.device).toBe("replacement")
})
