import type { Machine } from "@banda/contract/network"
import { mkdtempSync, rmSync, statSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { expect, test } from "vitest"
import { handedFrom, joinedOf, keepNamed, type Named, namedIn } from "./joined"
import type { Listed, Run } from "./routes"

const device = "01a26a4b-74ef-7520-9d2e-9398a04c3468"
const relay = "https://relay.example.net"
const machine = (name: string, letter: string, roads: object): Machine => ({
  name,
  host_key: letter.repeat(43),
  device,
  ...roads,
})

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
  const run = { proved: undefined, provedHere: {} } as unknown as Run
  const { hosts } = joinedOf(
    [{ name: "away", ssh: "away" }],
    handedFrom([machine("away", "a", { relay })]),
    run
  )
  expect(hosts.map(({ name }) => name)).toEqual(["away", "away-2"])
})

test("a row is reached by what the machine its address proved last was handed, whichever was handed last (#5166)", () => {
  const [old, now] = ["a", "b"].map((one) => one.repeat(43)) as [string, string]
  const run = {
    proved: undefined,
    provedHere: { [old]: "devbox", [now]: "devbox" },
  } as unknown as Run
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
  const proved = { provedHere: { [old]: door } } as unknown as Run
  const { handedAs } = joinedOf([{ name: "devbox", door }], at, proved)
  expect(handedAs.get("devbox")?.hostKey).toBe(now)
})

test("a key proved at an ssh address is that row's, not the one's by that name (#5194)", () => {
  const run = {
    proved: undefined,
    provedHere: { ["a".repeat(43)]: "arc" },
  } as unknown as Run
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
  try {
    const file = join(dir, "host-names.json")
    const run = { proved: undefined, provedHere: {} } as unknown as Run
    const [a, b, c] = ["a", "b", "c"].map((one) =>
      machine("arc", one, { relay })
    ) as [Machine, Machine, Machine]
    /** Which machine has which name, as `named` says, then kept. */
    const names = (list: Machine[], named: Named, rows: Listed[] = []) => {
      const { hosts } = joinedOf(rows, handedFrom(list), run, named)
      keepNamed(file, named)
      return Object.fromEntries(
        hosts.map(({ name, handed }) => [handed?.hostKey[0] ?? "", name])
      )
    }
    expect(names([a, b], namedIn(file))).toEqual({ a: "arc", b: "arc-2" })
    const written = statSync(file).mtimeMs
    // Handed again, it goes to the end of the list.
    const later = namedIn(file)
    expect(names([b, a], later)).toEqual({ a: "arc", b: "arc-2" })
    // An engine that starts again hands none for a moment.
    expect(names([], later)).toEqual({})
    expect(names([b, a], later)).toEqual({ a: "arc", b: "arc-2" })
    expect(statSync(file).mtimeMs).toBe(written)
    // A new one is numbered past them, though it comes first.
    expect(names([c, b, a], namedIn(file))).toEqual({
      a: "arc",
      b: "arc-2",
      c: "arc-3",
    })
    // One that goes takes no name along, and frees its own.
    expect(names([c, b], namedIn(file))).toEqual({ b: "arc-2", c: "arc-3" })
    expect(names([a, c, b], namedIn(file))["a"]).toBe("arc")
    // Given a row by its own name and let go of it, it is still that.
    const row = { name: "arc-2", ssh: "box" }
    const at = { provedHere: { [b.host_key]: "box" } } as unknown as Run
    const kept = namedIn(file)
    joinedOf([row], handedFrom([b, a]), at, kept)
    expect(names([b, a], kept)).toEqual({ a: "arc", b: "arc-2" })
    // A row of the file by that name wins it.
    expect(names([a, b], kept, [{ name: "arc", ssh: "other" }])).toEqual({
      "": "arc",
      a: "arc-3",
      b: "arc-2",
    })
    // A file that does not read is none.
    writeFileSync(file, '{"a": 1')
    expect(namedIn(file).size).toBe(0)
    writeFileSync(file, '{"a": "arc"}')
    expect(namedIn(file).size).toBe(0)
  } finally {
    rmSync(dir, { recursive: true, force: true })
  }
})
