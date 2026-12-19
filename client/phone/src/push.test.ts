import { base64url, type Engine } from "@banda/contract"
import { expect, test, vi } from "vitest"

import { type Ports, type PushNative, pushes, tapped } from "./push"
import { fakeNative } from "./testing"

const SAYS = { p256dh: "BP", auth: "c2VjcmV0", key: "BK", signs: "cw" }

/** A phone whose build has a push service, and what stands for the
 * system, the gateway and a machine. */
function phone(over: Partial<PushNative> = {}) {
  const native: PushNative = Object.assign(fakeNative(), {
    pushGateway: () => "https://push.example/",
    pushToken: () => Promise.resolve(state.token),
    pushSays: () => JSON.stringify(SAYS),
    ...over,
  })
  const state = { token: "token-1", leave: false, grants: true }
  const post = vi.fn((url: string, body: unknown) => {
    const { token, key } = body as { token: string; key: string }
    return Promise.resolve({ endpoint: `${url}/${token}.${key}` })
  })
  const ports: Ports = {
    native,
    leave: {
      has: () => Promise.resolve(state.leave),
      ask: () => Promise.resolve((state.leave = state.grants)),
    },
    post,
  }
  const machine = () => {
    const command = vi.fn(() => Promise.resolve(null))
    return { engine: { command } as unknown as Engine, command }
  }
  return { ports, state, post, machine }
}

test("a build with no push service takes none, and asks the Person nothing", async () => {
  for (const over of [
    { pushGateway: () => null },
    { pushGateway: undefined },
    { pushToken: undefined },
  ]) {
    const { ports, machine, post } = phone(over)
    const { engine, command } = machine()
    const made = pushes(ports)
    expect(await made.stand()).toBe("none")
    expect(await made.turnOn(engine)).toBe("none")
    await made.keep(engine)
    expect(command).not.toHaveBeenCalled()
    expect(post).not.toHaveBeenCalled()
  }
})

test("turned on, the machine is told the address the gateway gave and the device's keys", async () => {
  const { ports, machine, post } = phone()
  const { engine, command } = machine()
  const made = pushes(ports)
  expect(await made.stand()).toBe("ask")
  expect(await made.turnOn(engine)).toBe("on")
  expect(post).toHaveBeenCalledWith("https://push.example/subscriptions", {
    token: "token-1",
    key: "BK",
  })
  expect(command).toHaveBeenCalledWith("network.push_to", {
    subscription: {
      endpoint: "https://push.example/subscriptions/token-1.BK",
      ...SAYS,
    },
  })
  expect(await made.stand()).toBe("on")
})

test("each machine is told once, and the gateway asked again only for a new token", async () => {
  const { ports, state, machine, post } = phone()
  const [one, other] = [machine(), machine()]
  const made = pushes(ports)
  await made.turnOn(one.engine)
  await made.keep(one.engine)
  await made.keep(other.engine)
  expect(one.command).toHaveBeenCalledTimes(1)
  expect(other.command).toHaveBeenCalledTimes(1)
  expect(post).toHaveBeenCalledTimes(1)

  // The app started anew: what was kept serves, and the machine hears it.
  const again = pushes(ports)
  await again.keep(one.engine)
  expect(one.command).toHaveBeenCalledTimes(2)
  expect(post).toHaveBeenCalledTimes(1)

  // The system gave the phone another token.
  state.token = "token-2"
  const after = pushes(ports)
  await after.keep(one.engine)
  expect(post).toHaveBeenCalledTimes(2)
  expect(one.command).toHaveBeenLastCalledWith("network.push_to", {
    subscription: expect.objectContaining({
      endpoint: "https://push.example/subscriptions/token-2.BK",
    }) as unknown,
  })
})

test("a machine that did not hear is told as its link next opens", async () => {
  const { ports, machine } = phone()
  const { engine, command } = machine()
  command.mockRejectedValueOnce(new Error("no link"))
  const made = pushes(ports)
  expect(await made.turnOn(engine)).toBe("on")
  await made.keep(engine)
  expect(command).toHaveBeenCalledTimes(2)
  await made.keep(engine)
  expect(command).toHaveBeenCalledTimes(2)
})

test("put off, the Person is not asked again; refused by the system, nothing is told", async () => {
  const off = phone()
  const later = pushes(off.ports)
  later.later()
  expect(await later.stand()).toBe("later")
  const { engine, command } = off.machine()
  await later.keep(engine)
  expect(command).not.toHaveBeenCalled()

  const refused = phone()
  refused.state.grants = false
  const made = pushes(refused.ports)
  const told = refused.machine()
  expect(await made.turnOn(told.engine)).toBe("denied")
  expect(await made.stand()).toBe("denied")
  await made.keep(told.engine)
  expect(told.command).not.toHaveBeenCalled()
  // The Person gave leave in the system's settings since.
  refused.state.leave = true
  await made.keep(told.engine)
  expect(told.command).toHaveBeenCalledTimes(1)
})

test("an address that is no https address is not handed to a machine", async () => {
  const { ports, machine, post } = phone()
  post.mockResolvedValueOnce({ endpoint: "http://push.example/p/1" })
  const { engine, command } = machine()
  const made = pushes(ports)
  await made.turnOn(engine)
  expect(command).not.toHaveBeenCalled()
})

test("a tap goes to the Task the machine's push names", () => {
  const to = (opens: unknown) =>
    `./#go/${base64url(new TextEncoder().encode(JSON.stringify(opens)))}`
  expect(
    tapped(
      to({
        project: "p1",
        pane: { kind: "agents.task", args: { thread: "t1" } },
      })
    )
  ).toEqual({ project: "p1", task: "t1" })
  for (const none of [
    undefined,
    null,
    "./",
    "./#go/!!",
    to({ project: "p1" }),
    to({ project: "p1", pane: { kind: "files.folder", args: {} } }),
    to({ pane: { kind: "agents.task", args: { thread: "t1" } } }),
    to(null),
  ])
    expect(tapped(none), String(none)).toBeUndefined()
})
