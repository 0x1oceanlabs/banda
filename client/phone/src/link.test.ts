import { base64url, bytesOf } from "@banda/contract"
import { expect, test } from "vitest"

import { link, ORIGIN } from "./link"
import { fakeNative, keyPair } from "./testing"

const bytes = (text: string) => new TextEncoder().encode(text)

test("a socket hears its open, its text and its end, and nothing after", async () => {
  const native = fakeNative()
  const { runs } = link(native)
  const socket = runs.socket(native.machine("host", "http://relay"))
  const heard: string[] = []
  socket.onopen = () => heard.push("open")
  socket.onmessage = ({ data }) => heard.push(String(data))
  socket.onclose = () => heard.push("closed")

  native.heard({ socket: 1, ev: "open", road: "relay" })
  native.heard({ socket: 1, ev: "text", text: "one" })
  socket.send("two")
  native.heard({ socket: 1, ev: "closed", why: "the machine went" })
  native.heard({ socket: 1, ev: "text", text: "late" })
  socket.send("never")

  expect(heard).toEqual(["open", "one", "closed"])
  expect(native.opened.get(1)?.sent).toEqual(["two"])
})

test("only the pairing socket dials by the invitation, even at the same address", () => {
  const native = fakeNative()
  const { invited, runs } = link(native)
  const address = native.machine("host", "http://relay")
  const pairing = invited(address, "secret")
  runs.socket(address)
  pairing.close()
  runs.socket(address)
  expect(
    [...native.opened.values()].map(({ invitation }) => invitation)
  ).toEqual(["secret", null, null])
})

test("each socket hears its own, and a closed one says so once", () => {
  const native = fakeNative()
  const { runs } = link(native)
  const address = native.machine("host", "http://relay")
  const [one, two] = [runs.socket(address), runs.socket(address)]
  const heard: string[] = []
  one.onmessage = ({ data }) => heard.push(`one ${String(data)}`)
  two.onmessage = ({ data }) => heard.push(`two ${String(data)}`)
  one.onclose = () => heard.push("one closed")

  native.heard({ socket: 2, ev: "text", text: "b" })
  one.close()
  one.close()
  native.heard({ socket: 1, ev: "text", text: "a" })

  expect(heard).toEqual(["two b", "one closed"])
  expect(native.opened.get(1)?.closed).toBe(true)
  expect(native.opened.get(2)?.closed).toBe(false)
})

test("an address the link refuses is a socket that closed", async () => {
  const { runs } = link(fakeNative())
  const socket = runs.socket("https://not.the.links")
  const closed = new Promise<void>((done) => (socket.onclose = done))
  await expect(closed).resolves.toBeUndefined()
})

test("why a socket ended before it opened is kept, until one opens", () => {
  const native = fakeNative()
  const made = link(native)
  const address = native.machine("host", "http://relay")
  expect(made.why()).toBeUndefined()

  made.runs.socket(address)
  native.heard({
    socket: 1,
    ev: "closed",
    why: "the relay refuses this device",
  })
  expect(made.why()).toBe("the relay refuses this device")

  made.runs.socket(address)
  native.heard({ socket: 2, ev: "open", road: "relay" })
  native.heard({ socket: 2, ev: "closed", why: "closed here" })
  expect(made.why()).toBeUndefined()
})

test("the checks cross as base64url and text, and answer bytes", async () => {
  const native = fakeNative()
  const { runs, key, sign } = link(native)
  const host = keyPair()
  const sig = host.sign("said")

  expect(
    await runs.verify(bytesOf(host.key), bytes("said"), bytesOf(sig))
  ).toBe(true)
  expect(
    await runs.verify(bytesOf(host.key), bytes("other"), bytesOf(sig))
  ).toBe(false)
  expect(
    await runs.verify(bytesOf(key), bytes("mine"), bytesOf(await sign("mine")))
  ).toBe(true)

  const secret = runs.random(32)
  expect(secret).toHaveLength(32)
  expect(base64url(await runs.hmac(secret, bytes("message")))).toBe(
    native.hmac(base64url(secret), "message")
  )
  expect(runs.origin()).toBe(ORIGIN)
})
