import { type Engine, Refused } from "@banda/contract"
import type { Listed, PairedDevice } from "@banda/contract/network"
import { expect, test, vi } from "vitest"
import { bringIn } from "./asking"
import { device } from "../boot"
import {
  besides,
  expel,
  keepsRelay,
  roadsHere,
  share,
  signsBeside,
  unite,
} from "./network"
import { remove } from "./paired"

/** A network as its machines keep it: the entries, as words, the
 * machines that sign and the devices. */
type Network = { entries: string[]; machines: string[]; devices: string[] }

/**
 * A machine of the network `of`, which it keeps as its engine would:
 * `admit` adds a machine, `join` takes the network handed over as its
 * own with the devices it had, `take` takes in what it lacks, and a
 * device is removed by an entry. Each command is noted.
 */
function machine(name: string, devices: string[], door?: string) {
  const state: { of: Network } = {
    of: {
      entries: [`begin ${name}`, ...devices.map((key) => `add ${key}`)],
      machines: [name],
      devices: [...devices],
    },
  }
  const said: [string, unknown][] = []
  const take = (entries: string[]) => {
    if (entries[0] !== state.of.entries[0]) return
    for (const one of entries) {
      if (state.of.entries.includes(one)) continue
      state.of.entries.push(one)
      const [does, what] = one.split(" ") as [string, string]
      if (does === "admit") state.of.machines.push(what)
      if (does === "add") state.of.devices.push(what)
      if (does === "remove")
        state.of.devices = state.of.devices.filter((key) => key !== what)
      if (does === "expel")
        state.of.machines = state.of.machines.filter((key) => key !== what)
    }
    // Removed from the network, it begins one of its own, with no device.
    if (!state.of.machines.includes(name))
      state.of = {
        entries: [`begin ${name} anew`],
        machines: [name],
        devices: [],
      }
  }
  const write = (entry: string) => take([state.of.entries[0]!, entry])
  const listed = (): Listed =>
    ({
      host_key: name,
      machines: state.of.machines.map((host_key) => ({
        host_key,
        name: host_key,
        here: host_key === name,
        doors: [],
        added_at: 1,
      })),
      devices: state.of.devices.map(
        (key) =>
          ({
            id: key,
            key,
            name: key,
            kind: "phone",
            here: false,
            added_at: 1,
          }) as unknown as PairedDevice
      ),
      doors: door === undefined ? [] : [door],
      guests: [],
      pushed: [],
    }) as Listed
  const command = vi.fn(async (method: string, params: unknown) => {
    said.push([method, params])
    const { entries, host_key, device } = params as {
      entries: string[]
      host_key: string
      device: string
    }
    if (method === "network.admit") write(`admit ${host_key}`)
    if (method === "network.remove") write(`remove ${device}`)
    if (method === "network.remove_machine") {
      if (!state.of.machines.includes(host_key))
        throw new Refused({ code: "not_found", message: "No such machine." })
      write(`expel ${host_key}`)
    }
    if (method === "network.take") take(entries)
    if (method === "network.join") {
      const had = state.of.devices
      const [first, ...rest] = entries
      state.of = { entries: [first!], machines: [], devices: [] }
      state.of.machines.push(first!.split(" ")[1]!)
      take([first!, ...rest])
      for (const key of had)
        if (!state.of.devices.includes(key)) write(`add ${key}`)
      return { entries: [...state.of.entries] }
    }
    if (method === "network.add") return listed().devices[0]
    return [...state.of.entries]
  })
  const call = vi.fn(async (method: string) =>
    method === "network.log" ? [...state.of.entries] : listed()
  )
  const engine = { command, call } as unknown as Engine
  return {
    at: { engine, name },
    listed,
    said,
    keys: () => [...state.of.devices].sort(),
    signs: () => [...state.of.machines],
    did: () => said.map(([method]) => method),
  }
}

const told = (one: ReturnType<typeof machine>) => ({
  ...one.at,
  listed: one.listed(),
})

test("a machine alone in its network joins the other's, and both have every device and machine from then on", async () => {
  const [arc, mac] = [machine("arc", ["phone"]), machine("mac", ["tablet"])]
  expect(await unite(told(mac), told(arc))).toEqual({ united: true })
  expect(arc.did()).toEqual(["network.admit", "network.take"])
  expect(mac.did()).toEqual(["network.join"])
  expect(mac.said[0]![1]).toEqual({
    entries: ["begin arc", "add phone", "admit mac"],
  })
  expect(arc.signs()).toEqual(["arc", "mac"])
  expect(mac.signs()).toEqual(["arc", "mac"])
  expect(arc.keys()).toEqual(["phone", "tablet"])
  expect(mac.keys()).toEqual(arc.keys())

  // One network already: only what each lacks goes over.
  await arc.at.engine.command("network.remove", { device: "phone" })
  expect(await unite(told(mac), told(arc))).toEqual({ united: true })
  expect(mac.keys()).toEqual(["tablet"])
  expect(mac.did()).toEqual(["network.join", "network.take"])

  // The machine this window is on, alone, joins the network of the one
  // it added; two networks of several stay two, and say why.
  const pi = machine("pi", ["watch"])
  expect(await unite(told(arc), told(pi))).toEqual({ united: true })
  expect(pi.did()).toEqual(["network.join"])
  expect(pi.signs()).toEqual(["arc", "mac", "pi"])
  const [box, nas] = [machine("box", []), machine("nas", [])]
  await unite(told(nas), told(box))
  const two = await unite(told(box), told(arc))
  expect(two.united).toBe(false)
  expect(two.why).toMatch(/Remove one from its network first/)
})

test("a machine from before the network is not joined, and one that refuses says why", async () => {
  const arc = machine("arc", ["phone"])
  const old = machine("old", [])
  const before = { ...old.listed(), machines: undefined } as unknown as Listed
  expect(await unite({ ...old.at, listed: before }, told(arc))).toEqual({
    united: false,
  })
  expect(arc.did()).toEqual([])
  // The Mac's join is lost on the way: arc admitted it, and they are not
  // one network. Asked again, it joins.
  const mac = machine("mac", ["tablet"])
  const joins = mac.at.engine.command
  mac.at.engine.command = vi.fn(async () => {
    throw new Refused({ code: "internal", message: "It is away." })
  }) as unknown as Engine["command"]
  expect(await unite(told(mac), told(arc))).toEqual({
    united: false,
    why: "mac: It is away.",
  })
  expect(arc.signs()).toEqual(["arc", "mac"])
  expect(mac.signs()).toEqual(["mac"])
  mac.at.engine.command = joins
  expect(await unite(told(mac), told(arc))).toEqual({ united: true })
  expect(mac.signs()).toEqual(["arc", "mac"])
  expect(arc.keys()).toEqual(["phone", "tablet"])
})

test("what one machine of a network has is handed to the others, and a device removed on one is removed on all (#2310)", async () => {
  const [arc, mac, pi] = [
    machine("arc", ["phone"]),
    machine("mac", []),
    machine("pi", []),
  ]
  await unite(told(mac), told(arc))
  await unite(told(pi), told(arc))
  await share(arc.at.engine, [mac.at.engine, pi.at.engine])
  expect(mac.signs()).toEqual(["arc", "mac", "pi"])
  // Removed on the Mac: arc and the pi take the entry, and none is asked
  // to remove it by its key.
  const done = await remove(
    mac.at.engine,
    { id: "phone", key: "phone" } as {
      id: PairedDevice["id"]
      key: string
    },
    [arc.at, pi.at]
  )
  expect(done).toEqual({ missed: [] })
  expect([arc.keys(), mac.keys(), pi.keys()]).toEqual([[], [], []])
  expect(arc.did().filter((one) => one === "network.remove")).toEqual([])
})

test("a machine removed from the network for good signs for none of its machines, lets go of its devices, and one that did not hear is named", async () => {
  const [arc, mac, pi, nas, box] = [
    machine("arc", ["phone"]),
    machine("mac", []),
    machine("pi", []),
    machine("nas", []),
    machine("box", []),
  ]
  for (const one of [mac, pi, nas]) await unite(told(one), told(arc))
  await share(arc.at.engine, [mac.at.engine, pi.at.engine, nas.at.engine])
  // The window on arc reaches the Mac, the pi and the box. The pi does
  // not answer, the box was admitted and never joined, so it answers a
  // log of its own, and the nas is a machine this window has not added.
  await arc.at.engine.command("network.admit", { host_key: "box", name: "" })
  const away = vi.fn(async () => {
    throw new Error("away")
  }) as unknown as Engine["command"]
  const [ofPi, ofMac] = [pi.at.engine.command, mac.at.engine.command]
  pi.at.engine.command = away
  mac.at.engine.command = away
  const reach = (key: string) =>
    ({ mac: mac.at, pi: { ...pi.at, name: "Pi" }, box: box.at })[key]
  // The Mac is away too: removed here, and it has not heard.
  expect(await expel(arc.at.engine, "mac", reach)).toEqual({
    missed: ["Pi", "nas", "box"],
    heard: false,
  })
  expect(arc.signs()).toEqual(["arc", "pi", "nas", "box"])
  expect(mac.signs()).toEqual(["arc", "mac", "pi", "nas"])
  // Asked again once they are back: removed already, it is handed on.
  pi.at.engine.command = ofPi
  mac.at.engine.command = ofMac
  expect(await expel(arc.at.engine, "mac", reach)).toEqual({
    missed: ["nas", "box"],
    heard: true,
  })
  expect(pi.signs()).toEqual(["arc", "pi", "nas", "box"])
  expect(arc.keys()).toEqual(["phone"])
  // The Mac heard: a network of its own, with none of the devices, and
  // arc took none of that log.
  expect(mac.signs()).toEqual(["mac"])
  expect(mac.keys()).toEqual([])
  expect(arc.did().at(-1)).not.toBe("network.take")
  expect(signsBeside(arc.listed(), "mac")).toBe(false)
  expect(signsBeside(arc.listed(), "pi")).toBe(true)
  // This machine is no machine beside itself; one from before has none.
  expect(signsBeside(arc.listed(), "arc")).toBe(false)
  expect(
    signsBeside({ ...arc.listed(), machines: undefined } as never, "pi")
  ).toBe(false)
  // What the engine refuses is the caller's to show: nothing is handed.
  const alone = machine("alone", [])
  alone.at.engine.command = vi.fn(async () => {
    throw new Refused({ code: "conflict", message: "The last is not removed." })
  }) as unknown as Engine["command"]
  await expect(expel(alone.at.engine, "mac", reach)).rejects.toThrow(
    "The last is not removed."
  )
  expect(mac.did().at(-1)).toBe("network.take")
})

test("a machine added joins this machine's network: the devices of each reach the other, each handed the doors", async () => {
  const here = machine("here", ["phone", "window"], "https://here.ts.net")
  const arc = machine("arc", ["arc-window"], "https://arc.ts.net")
  const pi = machine("pi", [], undefined)
  await unite(told(pi), told(here))
  expect(await bringIn(arc.at, [here.at, pi.at])).toEqual({
    brought: ["phone", "window"],
    sent: ["arc-window"],
    missed: [],
    adminOnly: [],
    refused: [],
  })
  // One network of three, with the same devices; none was paired by key.
  for (const one of [here, arc, pi]) {
    expect(one.signs()).toEqual(["here", "pi", "arc"])
    expect(one.keys()).toEqual(["arc-window", "phone", "window"])
    expect(one.did()).not.toContain("network.add")
  }
  const hands = (one: ReturnType<typeof machine>) =>
    one.said
      .filter(([method]) => method === "network.hand")
      .map(([, params]) => {
        const { device, machines } = params as {
          device: string
          machines: { name: string }[]
        }
        return [device, machines.map(({ name }) => name)]
      })
  expect(hands(arc)).toEqual([
    ["phone", ["here"]],
    ["window", ["here"]],
    ["arc-window", ["here"]],
  ])
  expect(hands(here)).toHaveLength(3)
})

test("the machines a window reaches beside one are of its network or apart, as each says its host key; one that does not answer is neither, nor is the machine itself by another name", async () => {
  const [arc, mac, box] = [
    machine("arc", []),
    machine("mac", []),
    machine("box", []),
  ]
  await unite(told(mac), told(arc))
  const away = {
    name: "nas",
    engine: {
      call: () => Promise.reject(new Error("away")),
    } as unknown as Engine,
  }
  const twice = { ...arc.at, name: "arc by ssh" }
  const said = await besides(arc.at, [mac.at, box.at, away, twice])
  expect(said).toEqual({ inside: [mac.at], apart: [box.at] })
  // Where the one it is done on does not answer, nothing is known of
  // its network: all are apart.
  expect(await besides(away, [arc.at, mac.at])).toEqual({
    inside: [],
    apart: [arc.at, mac.at],
  })
})

test("a machine's door and relay are read from what a member reads, and from its list on an engine from before that (#2835)", async () => {
  const shown = {
    machines: [
      { name: "arc", here: false, doors: ["https://arc.ts.net"], added_at: 1 },
      { name: "arcm", here: true, doors: ["https://arcm.ts.net"], added_at: 2 },
    ],
    devices: [],
    relay: "https://relay.banda.so",
  }
  const now = vi.fn(async () => shown)
  expect(await roadsHere({ call: now } as unknown as Engine)).toEqual({
    door: "https://arcm.ts.net",
    relay: "https://relay.banda.so",
  })
  expect(now).toHaveBeenCalledWith("network.shown", {})
  // A machine that serves no door and names no relay says neither.
  const none = vi.fn(async () => ({ ...shown, machines: [], relay: undefined }))
  expect(await roadsHere({ call: none } as unknown as Engine)).toEqual({})
  const older = vi.fn(async (method: string) => {
    if (method === "network.shown")
      throw new Refused({ code: "not_found", message: "No such method." })
    return { doors: ["https://old.ts.net"] }
  })
  expect(await roadsHere({ call: older } as unknown as Engine)).toEqual({
    door: "https://old.ts.net",
  })
  expect(older).toHaveBeenLastCalledWith("network.list", {})
  const refused = vi.fn(async () => {
    throw new Refused({ code: "forbidden", message: "No." })
  })
  await expect(
    roadsHere({ call: refused } as unknown as Engine)
  ).rejects.toBeInstanceOf(Refused)
  expect(refused).toHaveBeenCalledTimes(1)
})

test("a machine's relay is kept as its engine opens, once while it says the same, and forgotten once it names none", async () => {
  const learn = vi.spyOn(device.hosts, "learn").mockResolvedValue(undefined)
  let relay: string | undefined = "https://relay.banda.so"
  const call = vi.fn(async () => ({ machines: [], devices: [], relay }))
  const engine = { call } as unknown as Engine
  keepsRelay(engine, "arcm")
  await vi.waitFor(() =>
    expect(learn).toHaveBeenCalledWith("arcm", {
      relay: "https://relay.banda.so",
    })
  )
  // Open again with the same relay: main is asked nothing.
  keepsRelay(engine, "arcm")
  await vi.waitFor(() => expect(call).toHaveBeenCalledTimes(2))
  expect(learn).toHaveBeenCalledTimes(1)
  // One it names no more is forgotten.
  relay = undefined
  keepsRelay(engine, "arcm")
  await vi.waitFor(() =>
    expect(learn).toHaveBeenLastCalledWith("arcm", { relay: "" })
  )
  learn.mockRestore()
})
