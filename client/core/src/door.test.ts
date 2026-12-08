import { expect, test } from "vitest"
import { doorParts, doorSocket, doorWords } from "./door"

test("a door's address is https, a plain name and a port in digits", () => {
  expect(doorParts("https://arc.tail1234.ts.net")).toEqual({
    host: "arc.tail1234.ts.net",
    name: "arc.tail1234.ts.net",
    port: 443,
    local: false,
  })
  expect(doorParts("https://arc.tail1234.ts.net:8443")).toEqual({
    host: "arc.tail1234.ts.net:8443",
    name: "arc.tail1234.ts.net",
    port: 8443,
    local: false,
  })
  // The rest of what is no door's address is in the list the engine's
  // rule is held to as well, which main's test reads (hosts.test.ts): a
  // test of the core's reads no file.
  for (const no of [
    "http://arc.tail1234.ts.net",
    "https://arc.tail1234.ts.net/",
    `https://${"a".repeat(254)}`,
  ])
    expect(doorParts(no), no).toBeUndefined()
})

test("this machine's loopback is a door over http, with its port, as a test serves one", () => {
  expect(doorParts("http://127.0.0.1:4321")).toEqual({
    host: "127.0.0.1:4321",
    name: "127.0.0.1",
    port: 4321,
    local: true,
  })
  expect(doorParts("http://127.0.0.1")).toBeUndefined()
  expect(doorParts("http://localhost:4321")).toBeUndefined()
  expect(doorParts("http://127.0.0.2:4321")).toBeUndefined()
})

test("a door takes a WebSocket at /ws, over the pipe it is served on", () => {
  expect(doorSocket("https://arc.tail1234.ts.net")).toBe(
    "wss://arc.tail1234.ts.net/ws"
  )
  expect(doorSocket("https://arc.tail1234.ts.net:8443")).toBe(
    "wss://arc.tail1234.ts.net:8443/ws"
  )
  expect(doorSocket("http://127.0.0.1:4321")).toBe("ws://127.0.0.1:4321/ws")
  for (const no of ["", "arc.ts.net", "http://arc.ts.net", "https://arc/ws"])
    expect(doorSocket(no), no).toBeUndefined()
})

test("a door is shown with no scheme", () => {
  expect(doorWords("https://arc.tail1234.ts.net:8443")).toBe(
    "arc.tail1234.ts.net:8443"
  )
  expect(doorWords("http://127.0.0.1:4321")).toBe("127.0.0.1:4321")
})
