import {
  base64url,
  type Engine,
  type ProjectId,
  type Status,
} from "@banda/contract"
import { expect, test, vi } from "vitest"

import {
  hearTaps,
  notifyMachines,
  type Ports,
  type PushNative,
  pushes,
  rowForTap,
  tapped,
} from "./push"
import type { Row } from "./tasks"
import { fakeNative } from "./testing"

const SAYS = { p256dh: "BP", auth: "c2VjcmV0", key: "BK", signs: "cw" }

/** A phone whose build has a push service, and what stands for the
 * system, the gateway and a machine. */
function phone(over: Partial<PushNative> = {}) {
  const native: PushNative = Object.assign(fakeNative(), {
    pushGateway: () => "https://push.example/",
    pushScope: () => "pairing-1",
    pushRelease: () => Promise.resolve("vapid for this gateway"),
    pushToken: () => Promise.resolve(state.token),
    pushSays: () => Promise.resolve(JSON.stringify(SAYS)),
    ...over,
  })
  const state = { token: "token-1", leave: false, grants: true }
  const remove = vi.fn(() => Promise.resolve())
  const post = vi.fn((url: string, body: unknown) => {
    const { token, key } = body as { token: string; key: string }
    return Promise.resolve({
      endpoint: `${url.replace("/subscriptions", "")}/p/${token}-${key}`,
    })
  })
  const ports: Ports = {
    native,
    leave: {
      has: () => Promise.resolve(state.leave),
      ask: () => Promise.resolve((state.leave = state.grants)),
    },
    post,
    remove,
  }
  const machine = () => {
    const command = vi.fn(() => Promise.resolve(null))
    return { engine: { command } as unknown as Engine, command }
  }
  return { ports, state, post, remove, machine }
}

test("a build with no push service takes none, and asks the Person nothing", async () => {
  for (const over of [
    { pushGateway: () => null },
    { pushGateway: () => "http://push.example" },
    { pushGateway: () => "https://login@push.example" },
    { pushGateway: () => "https://push.example/api" },
    { pushGateway: undefined },
    { pushScope: () => null },
    { pushToken: undefined },
  ]) {
    const { ports, machine, post } = phone(over)
    const { engine, command } = machine()
    const made = pushes(ports)
    expect(await made.stand()).toBe("none")
    expect(await made.turnOn()).toBe("none")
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
  expect(await made.turnOn()).toBe("on")
  expect(post).not.toHaveBeenCalled()
  expect(command).not.toHaveBeenCalled()
  await made.keep(engine)
  expect(post).toHaveBeenCalledWith("https://push.example/subscriptions", {
    token: "token-1",
    key: "BK",
  })
  expect(command).toHaveBeenCalledWith("network.push_to", {
    subscription: {
      endpoint: "https://push.example/p/token-1-BK",
      ...SAYS,
    },
  })
  expect(await made.stand()).toBe("on")
})

test("a restart renews the address and a live app notices a token change", async () => {
  const { ports, state, machine, post } = phone()
  const [one, other] = [machine(), machine()]
  const made = pushes(ports)
  await made.turnOn()
  await made.keep(one.engine)
  await made.keep(one.engine)
  await made.keep(other.engine)
  expect(one.command).toHaveBeenCalledTimes(1)
  expect(other.command).toHaveBeenCalledTimes(1)
  expect(post).toHaveBeenCalledTimes(1)

  // A gateway may have expired its old address while the app was away.
  const again = pushes(ports)
  await again.keep(one.engine)
  expect(one.command).toHaveBeenCalledTimes(2)
  expect(post).toHaveBeenCalledTimes(2)

  // The system gave the phone another token.
  state.token = "token-2"
  await again.keep(one.engine)
  expect(post).toHaveBeenCalledTimes(3)
  expect(one.command).toHaveBeenLastCalledWith("network.push_to", {
    subscription: expect.objectContaining({
      endpoint: "https://push.example/p/token-2-BK",
    }) as unknown,
  })
})

test("a machine that did not hear is told as its link next opens", async () => {
  const { ports, machine } = phone()
  const { engine, command } = machine()
  command.mockRejectedValueOnce(new Error("no link"))
  const made = pushes(ports)
  expect(await made.turnOn()).toBe("on")
  await expect(made.keep(engine)).rejects.toThrow("no link")
  await made.keep(engine)
  expect(command).toHaveBeenCalledTimes(2)
  await made.keep(engine)
  expect(command).toHaveBeenCalledTimes(2)
})

test("one reconnect renews a rotated token for the other open machine too", async () => {
  const { ports, state, machine, post } = phone()
  const made = pushes(ports)
  await made.turnOn()
  const notices = notifyMachines(made)
  const connect = () => {
    const { engine, command } = machine()
    let change!: (next: Status) => void
    Object.assign(engine, {
      watch: (say: typeof change) => {
        change = say
        return () => {}
      },
      stream: () => () => {},
    })
    const stop = notices.follow(engine)
    const say = (state: "open" | "away") => change({ state } as Status)
    say("open")
    return { engine, command, say, stop }
  }
  const a = connect()
  const b = connect()
  await Promise.all([made.keep(a.engine), made.keep(b.engine)])
  expect(post).toHaveBeenCalledOnce()
  b.say("away")
  state.token = "rotated"
  b.say("open")
  await vi.waitFor(() => expect(a.command).toHaveBeenCalledTimes(2))
  for (const { command, stop } of [a, b]) {
    expect(command).toHaveBeenLastCalledWith("network.push_to", {
      subscription: { ...SAYS, endpoint: "https://push.example/p/rotated-BK" },
    })
    stop()
  }
  expect(post).toHaveBeenCalledTimes(2)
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
  expect(await made.turnOn()).toBe("denied")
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
  await made.turnOn()
  await expect(made.keep(engine)).rejects.toThrow("no address")
  expect(command).not.toHaveBeenCalled()
})

test("links that open together ask the gateway once, and retry after a refusal", async () => {
  const { ports, machine, post } = phone()
  const [a, b] = [machine(), machine()]
  const made = pushes(ports)
  await made.turnOn()
  post.mockResolvedValueOnce({ endpoint: "https://push.example.evil/p/1" })
  const failed = await Promise.allSettled([
    made.keep(a.engine),
    made.keep(b.engine),
  ])
  expect(failed.map((one) => one.status)).toEqual(["rejected", "rejected"])
  expect(post).toHaveBeenCalledTimes(1)
  expect(a.command).not.toHaveBeenCalled()
  expect(b.command).not.toHaveBeenCalled()
  await Promise.all([
    made.keep(a.engine),
    made.keep(a.engine),
    made.keep(b.engine),
  ])
  expect(post).toHaveBeenCalledTimes(2)
  expect(a.command).toHaveBeenCalledTimes(1)
  expect(b.command).toHaveBeenCalledTimes(1)
})

test("a build naming a different gateway gets its own address", async () => {
  const { ports, machine, post } = phone()
  const { engine, command } = machine()
  const old = pushes(ports)
  await old.turnOn()
  await old.keep(engine)
  ports.native.pushGateway = () => "https://next.example:4321"
  await pushes(ports).keep(engine)
  expect(post).toHaveBeenCalledTimes(2)
  expect(command).toHaveBeenLastCalledWith("network.push_to", {
    subscription: {
      ...SAYS,
      endpoint: "https://next.example:4321/p/token-1-BK",
    },
  })
})

test("a permission revoked in Android stops pushes, a later grant restores them", async () => {
  const { ports, state, machine, post, remove } = phone()
  const { engine, command } = machine()
  const made = pushes(ports)
  await made.turnOn()
  await made.keep(engine)
  state.leave = false
  await made.keep(engine)
  await made.keep(engine)
  expect(command).toHaveBeenCalledTimes(2)
  expect(command).toHaveBeenLastCalledWith("network.push_to", {})
  state.leave = true
  await made.keep(engine)
  expect(command).toHaveBeenCalledTimes(3)
  expect(command).toHaveBeenLastCalledWith("network.push_to", {
    subscription: {
      ...SAYS,
      endpoint: "https://push.example/p/token-1-BK",
    },
  })
  expect(post).toHaveBeenCalledTimes(2)
  expect(remove).toHaveBeenCalledTimes(1)
  expect(remove).toHaveBeenCalledWith(
    "https://push.example/p/token-1-BK",
    "vapid for this gateway"
  )
})

test("after cancelling Pair again a fresh engine waits for the pending return", async () => {
  const { ports, state, machine, post, remove } = phone()
  const delivery = pushes(ports)
  const first = machine()
  await delivery.turnOn()
  await delivery.keep(first.engine)
  let finish!: () => void
  remove.mockImplementationOnce(
    () =>
      new Promise<void>((done) => {
        finish = done
      })
  )
  state.leave = false
  const returning = delivery.keep(first.engine)
  await vi.waitFor(() => expect(remove).toHaveBeenCalledOnce())
  // Cancel remounts the list and its engines, keeping the pairing.
  const next = machine()
  state.leave = true
  const checked = vi.spyOn(ports.leave, "has")
  const again = delivery.keep(next.engine)
  await vi.waitFor(() => expect(checked).toHaveBeenCalled())
  expect(post).toHaveBeenCalledOnce()
  expect(next.command).not.toHaveBeenCalled()
  finish()
  await Promise.all([returning, again])
  expect(post).toHaveBeenCalledTimes(2)
  expect(next.command).toHaveBeenCalledWith("network.push_to", {
    subscription: { ...SAYS, endpoint: "https://push.example/p/token-1-BK" },
  })
  state.leave = false
  await delivery.keep(next.engine)
  expect(remove).toHaveBeenCalledTimes(2)
})

test("leave revoked while a registration is in flight never starts a subscription", async () => {
  const { ports, state, machine, post, remove } = phone()
  const { engine, command } = machine()
  const made = pushes(ports)
  await made.turnOn()
  let answer!: (result: { endpoint: string }) => void
  post.mockImplementationOnce(
    () =>
      new Promise((resolve) => {
        answer = resolve
      })
  )
  const first = made.keep(engine)
  await vi.waitFor(() => expect(post).toHaveBeenCalledOnce())
  state.leave = false
  const next = made.keep(engine)
  answer({ endpoint: "https://push.example/p/stale" })
  await Promise.all([first, next])
  expect(command).toHaveBeenCalledTimes(1)
  expect(command).toHaveBeenCalledWith("network.push_to", {})
  expect(remove).toHaveBeenCalledWith(
    "https://push.example/p/stale",
    "vapid for this gateway"
  )
})

test("an expired address is refreshed in a long running process", async () => {
  const { ports, machine, post } = phone()
  const { engine, command } = machine()
  const made = pushes(ports)
  vi.useFakeTimers()
  try {
    await made.turnOn()
    await made.keep(engine)
    post.mockResolvedValueOnce({ endpoint: "https://push.example/p/replaced" })
    vi.setSystemTime(Date.now() + 61 * 86_400_000)
    await made.keep(engine)
    expect(command).toHaveBeenLastCalledWith("network.push_to", {
      subscription: { ...SAYS, endpoint: "https://push.example/p/replaced" },
    })
  } finally {
    vi.useRealTimers()
  }
})

test("an offline gateway never prevents withdrawal and is retried", async () => {
  const { ports, state, machine, remove } = phone()
  const { engine, command } = machine()
  const made = pushes(ports)
  await made.turnOn()
  await made.keep(engine)
  remove.mockRejectedValueOnce(new Error("offline"))
  state.leave = false
  await made.keep(engine)
  expect(command).toHaveBeenLastCalledWith("network.push_to", {})
  await made.keep(engine)
  expect(remove).toHaveBeenCalledTimes(2)
  expect(command).toHaveBeenCalledTimes(2)
})

test("a push waits for the matching Project and Task, with no guess between machines", () => {
  const to = { project: "p1" as ProjectId, task: "t1" }
  const row = {
    machine: "studio",
    project: to.project,
    task: { id: to.task },
  } as Row
  const other = { ...row, machine: "workshop", project: "another" as ProjectId }
  expect(rowForTap({}, to)).toBeUndefined()
  // The first machine may show its row before the second has answered.
  expect(rowForTap({ rows: [row], complete: false }, to)).toBeUndefined()
  expect(rowForTap({ rows: [other], complete: true }, to)).toBeUndefined()
  expect(rowForTap({ rows: [other, row], complete: true }, to)).toBe(row)
  const both = [row, { ...row, machine: "workshop" }]
  // Neither an archive nor losing the second machine may disambiguate
  // this tap. Only another tap can open the remaining row.
  expect(rowForTap({ rows: both, complete: false }, to)).toBeNull()
  expect(rowForTap({ rows: both, complete: true }, to)).toBeNull()
  expect(rowForTap({ rows: [row], complete: true }, { ...to })).toBe(row)
})

test("permission follows every open machine and can be withdrawn with all of them offline", () => {
  const keep = vi
    .fn<(engine?: Engine) => Promise<void>>()
    .mockResolvedValue(undefined)
  const notices = notifyMachines({ keep })
  const machine = () => {
    const listeners = new Set<(status: Status) => void>()
    const closed = vi.fn()
    const stream = vi.fn(() => closed)
    const engine = {
      stream,
      watch(take: (status: Status) => void) {
        listeners.add(take)
        take({ state: "connecting" })
        return () => listeners.delete(take)
      },
    } as unknown as Engine
    const stop = notices.follow(engine)
    return {
      engine,
      stop,
      closed,
      stream,
      say: (state: "open" | "away") =>
        listeners.forEach((take) => take({ state } as Status)),
    }
  }
  const studio = machine()
  const workshop = machine()
  expect(keep).not.toHaveBeenCalled()
  studio.say("open")
  studio.say("open")
  workshop.say("open")
  expect(keep.mock.calls).toEqual([
    [studio.engine],
    [studio.engine],
    [workshop.engine],
  ])
  expect(studio.stream).toHaveBeenCalledOnce()
  expect(studio.stream).toHaveBeenCalledWith(
    undefined,
    "network.front",
    {},
    expect.any(Function),
    expect.any(Function)
  )
  notices.front(false)
  expect(studio.closed).toHaveBeenCalledOnce()
  expect(workshop.closed).toHaveBeenCalledOnce()
  notices.front(true)
  expect(studio.stream).toHaveBeenCalledTimes(2)
  expect(workshop.stream).toHaveBeenCalledTimes(2)
  keep.mockClear()
  studio.say("away")
  notices.refresh()
  workshop.stop()
  notices.refresh()
  studio.say("open")
  studio.stop()
  expect(studio.closed).toHaveBeenCalledTimes(3)
  expect(workshop.closed).toHaveBeenCalledTimes(2)
  studio.say("open")
  expect(keep.mock.calls).toEqual([
    [workshop.engine],
    [undefined],
    [studio.engine],
  ])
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
    "https://other.example/" +
      to({
        project: "p1",
        pane: { kind: "agents.task", args: { thread: "t1" } },
      }),
    to({ project: "p1" }),
    to({
      project: "a/b",
      pane: { kind: "agents.task", args: { thread: "t" } },
    }),
    to({
      project: "p1",
      pane: { kind: "agents.task", args: { thread: "new" } },
    }),
    to({
      project: "p1",
      pane: { kind: "agents.task", args: { thread: "a/b" } },
    }),
    to({ project: "p1", pane: { kind: "files.folder", args: {} } }),
    to({ pane: { kind: "agents.task", args: { thread: "t1" } } }),
    to(null),
  ])
    expect(tapped(none), String(none)).toBeUndefined()
})

test("withdrawal reaches the gateway even while the machine is asleep", async () => {
  const { ports, state, machine, remove } = phone()
  const { engine, command } = machine()
  const made = pushes(ports)
  await made.turnOn()
  await made.keep(engine)
  state.leave = false
  let finish!: () => void
  remove.mockImplementationOnce(
    () =>
      new Promise<void>((done) => {
        finish = done
      })
  )
  const offline = made.keep()
  await vi.waitFor(() => expect(remove).toHaveBeenCalledOnce())
  const awake = made.keep(engine)
  await vi.waitFor(() =>
    expect(command).toHaveBeenLastCalledWith("network.push_to", {})
  )
  expect(remove).toHaveBeenCalledOnce()
  finish()
  await Promise.all([offline, awake])
})

test("a failed refresh still observes a queued permission withdrawal", async () => {
  const { ports, state, machine, post, remove } = phone()
  const { engine, command } = machine()
  const made = pushes(ports)
  await made.turnOn()
  await made.keep(engine)
  let fail!: (cause: Error) => void
  post.mockImplementationOnce(
    () =>
      new Promise((_, no) => {
        fail = no
      })
  )
  state.token = "new"
  const first = made.keep(engine)
  await vi.waitFor(() => expect(post).toHaveBeenCalledTimes(2))
  state.leave = false
  const next = made.keep(engine)
  fail(new Error("offline"))
  await Promise.all([first, next])
  expect(command).toHaveBeenLastCalledWith("network.push_to", {})
  expect(remove).toHaveBeenCalledOnce()
})

test("a queued wake survives a failed command to the machine", async () => {
  const { ports, state, machine, remove } = phone()
  const { engine, command } = machine()
  const made = pushes(ports)
  await made.turnOn()
  let fail!: (cause: Error) => void
  command.mockImplementationOnce(
    () =>
      new Promise((_, no) => {
        fail = no
      })
  )
  const first = made.keep(engine)
  await vi.waitFor(() => expect(command).toHaveBeenCalledOnce())
  state.leave = false
  const next = made.keep(engine)
  fail(new Error("lost"))
  await Promise.all([first, next])
  expect(command).toHaveBeenLastCalledWith("network.push_to", {})
  expect(remove).toHaveBeenCalledOnce()
})

test("a tap as the screen starts is taken once, including after a missed event", () => {
  const to =
    "./#go/" +
    base64url(
      new TextEncoder().encode(
        JSON.stringify({
          project: "p",
          pane: { kind: "agents.task", args: { thread: "t" } },
        })
      )
    )
  const { ports } = phone()
  const go = vi.fn()
  let pending: string | null = to
  ports.native.pushTapped = () => {
    const next = pending
    pending = null
    return next
  }
  let signal!: () => void
  const remove = vi.fn()
  ports.native.addListener = vi.fn((_, take) => {
    signal = take as () => void
    signal()
    return { remove }
  })
  const stop = hearTaps(ports.native, go)
  expect(go).toHaveBeenCalledOnce()
  expect(go).toHaveBeenCalledWith({ project: "p", task: "t" })
  pending = to
  signal()
  signal()
  expect(go).toHaveBeenCalledTimes(2)
  stop?.()
  expect(remove).toHaveBeenCalledOnce()
})

test("permission withdrawn while the system issues a token prevents the first POST", async () => {
  const { ports, state, machine, post, remove } = phone()
  const { engine, command } = machine()
  let answer!: (token: string) => void
  const token = vi.fn(
    () =>
      new Promise<string>((done) => {
        answer = done
      })
  )
  ports.native.pushToken = token
  const made = pushes(ports)
  await made.turnOn()
  const starting = made.keep(engine)
  await vi.waitFor(() => expect(token).toHaveBeenCalledOnce())
  state.leave = false
  const waking = made.keep(engine)
  answer("arrived too late")
  await Promise.all([starting, waking])
  expect(post).not.toHaveBeenCalled()
  expect(remove).not.toHaveBeenCalled()
  expect(command).not.toHaveBeenCalled()
})

test("a lost reply to a restored subscription does not suppress the next withdrawal", async () => {
  const { ports, state, machine } = phone()
  const made = pushes(ports)
  const { engine, command } = machine()
  await made.turnOn()
  await made.keep(engine)
  state.leave = false
  await made.keep(engine)
  state.leave = true
  command.mockRejectedValueOnce(new Error("lost reply"))
  await expect(made.keep(engine)).rejects.toThrow("lost reply")
  state.leave = false
  await made.keep(engine)
  expect(command).toHaveBeenCalledTimes(4)
  expect(command).toHaveBeenLastCalledWith("network.push_to", {})
})

test("Pair again separates consent and keys, even when the previous address cannot yet be returned", async () => {
  let scope = "one"
  const pushRelease = vi.fn((id: string) => Promise.resolve("return-" + id))
  const { ports, machine, post, remove } = phone({
    pushScope: () => scope,
    pushSays: (id) => Promise.resolve(JSON.stringify({ ...SAYS, key: id })),
    pushRelease,
  })
  const a = machine(),
    b = machine()
  const old = pushes(ports)
  await old.turnOn()
  await old.keep(a.engine)
  scope = "two"
  const next = pushes(ports)
  expect(await next.stand()).toBe("ask")
  remove.mockRejectedValueOnce(new Error("offline"))
  await next.keep(b.engine)
  expect(remove).toHaveBeenCalledWith(
    "https://push.example/p/token-1-one",
    "return-one"
  )
  expect(b.command).not.toHaveBeenCalled()
  await old.keep(a.engine)
  expect(post).toHaveBeenCalledOnce()
  await next.turnOn()
  await next.keep(b.engine)
  expect(remove).toHaveBeenCalledTimes(2)
  expect(b.command).toHaveBeenCalledWith("network.push_to", {
    subscription: {
      ...SAYS,
      key: "two",
      endpoint: "https://push.example/p/token-1-two",
    },
  })
  expect(await pushes(ports).stand()).toBe("on")
  await next.keep(b.engine)
  expect(remove).toHaveBeenCalledTimes(2)
})

test("a registration finishing after Pair again only returns the old address", async () => {
  let scope = "one"
  const { ports, machine, post, remove } = phone({ pushScope: () => scope })
  const { engine, command } = machine()
  const old = pushes(ports)
  await old.turnOn()
  let answer!: (result: { endpoint: string }) => void
  post.mockImplementationOnce(
    () =>
      new Promise((resolve) => {
        answer = resolve
      })
  )
  const pending = old.keep(engine)
  await vi.waitFor(() => expect(post).toHaveBeenCalledOnce())
  scope = "two"
  const now = pushes(ports)
  now.later()
  answer({ endpoint: "https://push.example/p/old" })
  await pending
  expect(command).not.toHaveBeenCalled()
  expect(remove).toHaveBeenCalledWith(
    "https://push.example/p/old",
    "vapid for this gateway"
  )
  expect(await now.stand()).toBe("later")
})
