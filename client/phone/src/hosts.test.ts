import type { Machine } from "@banda/contract/network"
import { expect, test } from "vitest"

import type { Engine, Status } from "@banda/contract"

import { FIRST, hosts, keyed, names as named } from "./hosts"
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
const made = () => {
  const native = fakeNative()
  const never = () => () => {}
  return { native, hosts: hosts(native, link(native), paired, never) }
}
const names = (told: { name: string }[][]) =>
  told.map((hosts) => hosts.map(({ name }) => name))

test("the machines are keyed by name, none without a relay, none twice, and never the one paired at", () => {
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
  expect([...by.keys()]).toEqual(["arc", "arc 2", `${FIRST} 2`])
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
  expect(names(told)).toEqual([[FIRST], [FIRST, "arc"], [FIRST, "arc", "mac"]])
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
  expect(await hosts.engine("arc")).toMatchObject({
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
  expect(names(told)).toEqual([[FIRST, "arc"]])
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

test("forgetting the pairing forgets the machines, and keeps none handed after", () => {
  const { native, hosts: mine } = made()
  mine.hand([machine("arc")])
  mine.forget()
  mine.hand([machine("mac")])
  const told: { name: string }[][] = []
  hosts(native, link(native), paired, () => () => {}).follow((now) =>
    told.push(now)
  )
  expect(names(told)).toEqual([[FIRST]])
})

test("a page is shown at its machine: the one paired at, or one handed, by its own key and device", async () => {
  const { hosts } = made()
  expect(hosts.at(FIRST)).toBe(paired)
  expect(hosts.at("arc")).toBeUndefined()
  hosts.hand([machine("arc")])
  const arc = hosts.at("arc")
  expect(arc).toEqual({
    device: "d-arc",
    hostKey: "key-arc",
    address: "machine:key-arc@https://relay.example",
  })
  // The same until the machines are handed anew: a screen is not made
  // again for a place that did not change.
  expect(hosts.at("arc")).toBe(arc)
  expect(await hosts.engine("arc")).toMatchObject({
    url: arc!.address,
    door: { device: "d-arc", hostKey: "key-arc" },
  })
  hosts.hand([])
  expect(hosts.at("arc")).toBeUndefined()
})

test("a machine is named as its own engine says it, and the one paired at by no key", () => {
  expect(named.seen(FIRST).name).toBe("")
  expect(named.seen("arc").name).toBe("arc")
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
