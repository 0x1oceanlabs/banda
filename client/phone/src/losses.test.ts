import { expect, test, vi } from "vitest"

import { link } from "./link"
import { behind, goes, LINGERS, PAUSED, settled } from "./losses"
import { fakeNative } from "./testing"
import { linkSaid } from "./words"

test("the app is behind in the background and in front while active; another word changes nothing", () => {
  expect(behind("background")).toBe(true)
  expect(behind("active")).toBe(false)
  expect(behind("inactive")).toBeUndefined()
  expect(behind("unknown")).toBeUndefined()
})

const later = () => new Promise((done) => setTimeout(done))

test("a paused link closes what it had and dials nothing, until it is resumed", async () => {
  const native = fakeNative()
  let pauses = 0
  native.pause = () => {
    pauses++
    return Promise.resolve()
  }
  const made = link(native)
  const before = made.runs.socket("machine:k@r")
  let closed = 0
  before.onclose = () => closed++
  await later()
  expect(native.opened.size).toBe(1)

  await made.pause()
  expect(pauses).toBe(1)
  // The crate closed it, and says so.
  native.heard({ socket: 1, ev: "closed", why: "paused" })
  expect(closed).toBe(1)

  const behind = made.runs.socket("machine:k@r")
  let ended = 0
  behind.onclose = () => ended++
  behind.send("unheard")
  await later()
  expect(ended).toBe(1)
  expect(native.opened.size).toBe(1)
  expect(made.why()).toBe(PAUSED)

  made.resume()
  const after = made.runs.socket("machine:k@r")
  let opened = 0
  after.onopen = () => opened++
  await later()
  expect(native.opened.size).toBe(2)
  native.heard({ socket: 3, ev: "open", road: "relay" })
  expect(opened).toBe(1)
  expect(made.why()).toBeUndefined()
})

test("a link paused twice asks the crate once, and one that fails to pause is paused all the same", async () => {
  const native = fakeNative()
  let pauses = 0
  native.pause = () => {
    pauses++
    return Promise.reject(new Error("not started"))
  }
  const made = link(native)
  await made.pause()
  await made.pause()
  expect(pauses).toBe(1)
  const socket = made.runs.socket("machine:k@r")
  let ended = 0
  socket.onclose = () => ended++
  await later()
  expect(ended).toBe(1)
  expect(native.opened.size).toBe(0)
})

test("a link lost is said with the link's own reason, but not that the app was behind", () => {
  const lost = { state: "lost", retryIn: 250 } as const
  expect(linkSaid(lost)).toBe("No link to your machine. Trying again…")
  expect(linkSaid(lost, "the relay did not answer")).toBe(
    "No link to your machine: the relay did not answer. Trying again…"
  )
  expect(linkSaid(lost, PAUSED)).toBe("No link to your machine. Trying again…")
  expect(linkSaid({ state: "away" }, "x")).toContain(": x.")
  // A try after one that failed keeps the reason; the first says none.
  expect(linkSaid({ state: "connecting" }, "x")).toContain(": x.")
  expect(linkSaid({ state: "connecting" })).toBe("Connecting to your machine…")
  expect(linkSaid({ state: "connecting" }, PAUSED)).toBe(
    "Connecting to your machine…"
  )
})

test("a dial made while a pause is on its way waits it out, and a dial the pause cut says so", async () => {
  const native = fakeNative()
  let paused!: () => void
  native.pause = () => new Promise<void>((done) => (paused = done))
  const made = link(native)
  // A dial the pause closes ended for the pause, whatever the crate says.
  const cut = made.runs.socket("machine:k@r")
  const pausing = made.pause()
  native.heard({ socket: 1, ev: "closed", why: "endpoint closed" })
  expect(made.why()).toBe(PAUSED)
  // In front again before the crate is done: nothing is dialled yet.
  made.resume()
  const socket = made.runs.socket("machine:k@r")
  await later()
  expect(native.opened.size).toBe(1)
  paused()
  await pausing
  await later()
  expect(native.opened.size).toBe(2)
  cut.close()
  socket.close()
})

test("the pause's cut is said for the pause though its word comes once the app is back, and a dial that opens behind is closed", async () => {
  const native = fakeNative()
  const made = link(native)
  const late = made.runs.socket("machine:k@r")
  const behind = made.runs.socket("machine:k@r")
  let opened = false
  behind.onopen = () => (opened = true)
  let closed = false
  behind.onclose = () => (closed = true)
  const pausing = made.pause()
  // The crate had not begun this dial as it closed what it had: it opens.
  native.heard({ socket: 2, ev: "open", road: "relay" })
  expect(opened).toBe(false)
  expect(closed).toBe(true)
  expect(native.opened.get(2)?.closed).toBe(true)
  await pausing
  made.resume()
  native.heard({ socket: 1, ev: "closed", why: "endpoint closed" })
  expect(made.why()).toBe(PAUSED)
  late.close()
})

test("a dial that waits out one pause waits out the next begun meanwhile", async () => {
  const native = fakeNative()
  const done: (() => void)[] = []
  native.pause = () => new Promise<void>((one) => done.push(one))
  const made = link(native)
  const first = made.pause()
  made.resume()
  const socket = made.runs.socket("machine:k@r")
  const second = made.pause()
  made.resume()
  done[0]!()
  await first
  await later()
  expect(native.opened.size).toBe(0)
  done[1]!()
  await second
  await later()
  expect(native.opened.size).toBe(1)
  socket.close()
})

test("what is on its way has its word before the link pauses, a moment at most", async () => {
  vi.useFakeTimers()
  try {
    // Nothing on its way: at once.
    let done = false
    void settled().then(() => (done = true))
    await vi.advanceTimersByTimeAsync(0)
    expect(done).toBe(true)
    // A word that comes settles it; one that never does, the bound.
    let went!: () => void
    goes(new Promise<void>((resolve) => (went = resolve)))
    goes(new Promise<void>(() => {}))
    done = false
    void settled().then(() => (done = true))
    went()
    await vi.advanceTimersByTimeAsync(LINGERS - 1)
    expect(done).toBe(false)
    await vi.advanceTimersByTimeAsync(1)
    expect(done).toBe(true)
  } finally {
    vi.useRealTimers()
  }
})
