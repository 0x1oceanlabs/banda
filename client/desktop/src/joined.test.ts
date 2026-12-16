import type { Machine } from "@banda/contract/network"
import { expect, test } from "vitest"
import { handedFrom, joinedOf } from "./joined"
import type { Run } from "./routes"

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
