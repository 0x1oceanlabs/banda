import type { Machine } from "@banda/contract/network"
import {
  mkdirSync,
  mkdtempSync,
  rmSync,
  statSync,
  writeFileSync,
} from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { expect, test, vi } from "vitest"
import { handedFrom, joinedOf, namedBy } from "./joined"
import type { Listed, Run } from "./routes"

const device = "01a26a4b-74ef-7520-9d2e-9398a04c3468"
const relay = "https://relay.example.net"
const machine = (name: string, letter: string, roads: object): Machine => ({
  name,
  host_key: letter.repeat(43),
  device,
  ...roads,
})

/** A run with no file, whose machines proved `provedHere`. */
const runOf = (provedHere: Run["provedHere"] = {}) =>
  ({
    proved: undefined,
    provedHere,
    namedHere: new Map(),
    rowsHere: new Map(),
  }) as unknown as Run

test("a machine handed is a host at its door, or at its relay where it was handed no door Banda takes (#3045)", () => {
  const door = "https://devbox.example.ts.net"
  const hosts = handedFrom([
    machine("away", "a", { relay }),
    machine("devbox", "b", { door, relay }),
    machine("machine aB12", "c", { relay, door: "ftp://no" }),
    machine("nowhere", "d", {}),
    machine("odd", "e", { relay: "https://relay.example.net/path" }),
  ])
  expect(hosts.map(({ name, door, relay }) => ({ name, door, relay }))).toEqual(
    [
      { name: "away", door: undefined, relay },
      { name: "devbox", door, relay: undefined },
      { name: "machine-ab12", door: undefined, relay },
    ]
  )
})

test("a second machine handed by its relay alone under one name is numbered by that name", () => {
  const run = runOf()
  const { hosts } = joinedOf(
    [{ name: "away", ssh: "away" }],
    handedFrom([machine("away", "a", { relay })]),
    run
  )
  expect(hosts.map(({ name }) => name)).toEqual(["away", "away-2"])
})

test("a row keeps the key it was handed with as its machine is handed no more, and none once it went (#5830)", () => {
  const run = runOf()
  const door = "https://devbox.example.ts.net"
  const handed = handedFrom([machine("devbox", "a", { door })])
  const file = [{ name: "mine", door }]
  joinedOf(file, handed, run)
  joinedOf(file, [], run)
  expect([...run.rowsHere]).toEqual([["mine", "a".repeat(43)]])
  joinedOf([], handed, run)
  expect([...run.rowsHere]).toEqual([])
})

test("a row is reached by what the machine its address proved last was handed, whichever was handed last (#5166)", () => {
  const [old, now] = ["a", "b"].map((one) => one.repeat(43)) as [string, string]
  const run = runOf({ [old]: "devbox", [now]: "devbox" })
  const handed = handedFrom([
    machine("devbox", "a", { relay }),
    machine("devbox", "b", { relay }),
  ])
  const file = [{ name: "devbox", ssh: "devbox" }]
  for (const list of [handed, handed.toReversed()]) {
    const { hosts, handedAs } = joinedOf(file, list, run)
    expect(hosts.map(({ name }) => name)).toEqual(["devbox"])
    expect(handedAs.get("devbox")?.hostKey).toBe(now)
  }
  // A door alone proves nothing anew: the last handed is there.
  const door = "https://devbox.example.ts.net"
  const at = handedFrom([
    machine("devbox", "a", { door }),
    machine("devbox", "b", { door }),
  ])
  const proved = {
    provedHere: { [old]: door },
    namedHere: new Map(),
    rowsHere: new Map(),
  } as unknown as Run
  const { handedAs } = joinedOf([{ name: "devbox", door }], at, proved)
  expect(handedAs.get("devbox")?.hostKey).toBe(now)
})

test("a key proved at an ssh address is that row's, not the one's by that name (#5194)", () => {
  const run = runOf({ ["a".repeat(43)]: "arc" })
  const named = { name: "arc", ssh: "box", relay }
  const handed = handedFrom([machine("arc", "a", { relay })])
  const { handedAs } = joinedOf(
    [named, { name: "far", ssh: "arc" }],
    handed,
    run
  )
  expect([...handedAs.keys()]).toEqual(["far"])
  // With no such row it is the one joined through its relay, given an ssh
  // address since.
  expect([...joinedOf([named], handed, run).handedAs.keys()]).toEqual(["arc"])
  // Another machine answers at that address: this one is a host of its own.
  run.provedHere["b".repeat(43)] = "box"
  const { hosts } = joinedOf([named], handed, run)
  expect(hosts.map(({ name }) => name)).toEqual(["arc", "arc-2"])
})

test("machines of one name keep the names they were given, in whatever order they are handed, and as main starts again (#5219)", () => {
  const dir = mkdtempSync(join(tmpdir(), "banda-names-"))
  const proved = join(dir, "host-keys.json")
  const file = join(dir, "host-names.json")
  const [a, b, c] = ["a", "b", "c"].map((one) =>
    machine("arc", one, { relay })
  ) as [Machine, Machine, Machine]
  const started = () =>
    ({ proved, namedHere: namedBy(proved), rowsHere: new Map() }) as Run
  /** Which machine has which name, as main starts or in one `run`. */
  const names = (list: Machine[], rows: Listed[] = [], run = started()) =>
    Object.fromEntries(
      joinedOf(rows, handedFrom(list), run).hosts.map(({ name, handed }) => [
        handed?.hostKey[0] ?? "",
        name,
      ])
    )
  try {
    expect(names([a, b])).toEqual({ a: "arc", b: "arc-2" })
    const written = statSync(file).mtimeMs
    // Handed again, it goes to the end of the list.
    expect(names([b, a])).toEqual({ a: "arc", b: "arc-2" })
    // An engine that starts again hands none for a moment.
    expect(names([])).toEqual({})
    expect(names([b, a])).toEqual({ a: "arc", b: "arc-2" })
    expect(statSync(file).mtimeMs).toBe(written)
    // A new one is numbered past them, though it comes first.
    const all = { a: "arc", b: "arc-2", c: "arc-3" }
    expect(names([c, b, a])).toEqual(all)
    // One that goes frees its name, and no other's changes.
    expect(names([c, b])).toEqual({ b: "arc-2", c: "arc-3" })
    expect(names([a, c, b])).toEqual(all)
    // Given a row by its own name and let go of it, it is still that.
    writeFileSync(proved, JSON.stringify({ [b.host_key]: "box" }))
    expect(names([b, a], [{ name: "arc-2", ssh: "box" }])).toEqual({
      b: "arc-2",
      a: "arc",
    })
    rmSync(proved)
    expect(names([b, a])).toEqual({ a: "arc", b: "arc-2" })
    // A row of another machine by that name wins it.
    expect(names([a, b], [{ name: "arc", ssh: "other" }])).toEqual({
      "": "arc",
      a: "arc-3",
      b: "arc-2",
    })
    // One that says another name has that one.
    expect(names([a, { ...b, name: "box" }])).toEqual({ a: "arc-3", b: "box" })
    // A file that does not read keeps none.
    for (const text of ['{"a": 1', '{"a": "arc"}']) {
      writeFileSync(file, text)
      expect(names([b, a])).toEqual({ b: "arc", a: "arc-2" })
    }
    // One that is not written holds them for the run all the same.
    rmSync(file)
    mkdirSync(join(file, "not a file"), { recursive: true })
    const said = vi.spyOn(console, "error").mockReturnValue()
    const run = started()
    expect(names([a, b], [], run)).toEqual({ a: "arc", b: "arc-2" })
    expect(names([b, a], [], run)).toEqual({ a: "arc", b: "arc-2" })
    expect(said).toHaveBeenCalled()
    said.mockRestore()
  } finally {
    rmSync(dir, { recursive: true, force: true })
  }
})
