import { expect, test } from "vitest"
import { handedFrom } from "./joined"

test("a machine handed by its relay alone is no host of main's until it reads the engine's roads (#3045)", () => {
  const device = "01a26a4b-74ef-7520-9d2e-9398a04c3468"
  const hosts = handedFrom([
    {
      name: "away",
      host_key: "a".repeat(43),
      relay: "https://relay.example.net",
      device,
    },
    {
      name: "devbox",
      host_key: "b".repeat(43),
      door: "https://devbox.example.ts.net",
      device,
    },
  ])
  expect(hosts.map((one) => one.name)).toEqual(["devbox"])
})
