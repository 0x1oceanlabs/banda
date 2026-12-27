/**
 * The page in the phone's app (#4354): what it asks of the app's bridge,
 * and that the device's key never comes into the page. The bridge is a
 * fake that writes down what the page says and answers as the app would.
 */
import type { Runs } from "@banda/contract"
import { afterEach, beforeAll, beforeEach, expect, test, vi } from "vitest"

/** What the page gave `runsOn`, each time. */
const ran: Partial<Runs>[] = []
vi.mock("@banda/contract", async (original) => ({
  ...(await original<typeof import("@banda/contract")>()),
  runsOn: (given: Partial<Runs>) => {
    ran.push(given)
    return () => {}
  },
}))

const TOKEN = "t0ken"
const PLACE = {
  url: "wss://arc.example/door",
  origin: "banda-phone://arc",
  device: "dev1",
  hostKey: "H0ST",
}

/** The app's bridge, as it puts it in the main document, with each line
 * the page said read back. */
type Fake = {
  token: string
  said: Record<string, unknown>[]
  say: (line: string) => void
  hears: ((line: string) => void) | null
}
let app: Fake

// The first import compiles all it reads, which on a loaded machine took
// more than a test's 5 s (#5667). Each test loads the module anew.
beforeAll(async () => {
  await import("./phone")
}, 60_000)

beforeEach(() => {
  ran.length = 0
  const said: Record<string, unknown>[] = []
  app = {
    token: TOKEN,
    said,
    say: (line) => said.push(JSON.parse(line)),
    hears: null,
  }
  ;(globalThis as { bandaPhone?: Fake }).bandaPhone = app
  vi.resetModules()
})

afterEach(() => {
  delete (globalThis as { bandaPhone?: Fake }).bandaPhone
  vi.restoreAllMocks()
  vi.unstubAllGlobals()
})

/** The page's boot for the phone, loaded as the page loads it: after the
 * app put its bridge in. */
const load = async () => (await import("./phone")).phoneParts!

/** The app answers the page's last ask `says`. */
const answer = (says: string, ok: unknown) => {
  const asked = app.said.findLast((line) => line.says === says)!
  app.hears!(JSON.stringify({ says: "answer", id: asked.id, ok }))
}

/** Lets the page's promises run. */
const settle = () => new Promise((done) => setTimeout(done, 0))

test("the page asks the app where its engine is, once, and the app signs its hello", async () => {
  const phone = await load()
  const first = phone.engine()
  const second = phone.engine()
  await settle()
  expect(app.said.filter((line) => line.says === "place")).toHaveLength(1)
  answer("place", PLACE)
  const at = await first
  expect((await second).url).toBe(at.url)
  expect(at.url).toBe(PLACE.url)
  const { door } = at
  expect([door.device, door.hostKey]).toEqual([PLACE.device, PLACE.hostKey])
  // Each line carries the document's token.
  expect(app.said.every((line) => line.token === TOKEN)).toBe(true)
  const signed = door.sign("banda-door/hello/1\nn\nH0ST\nbanda-phone://arc\nm")
  await settle()
  expect(app.said.at(-1)).toMatchObject({
    says: "sign",
    message: "banda-door/hello/1\nn\nH0ST\nbanda-phone://arc\nm",
  })
  answer("sign", "c2ln")
  expect(await signed).toBe("c2ln")
  // The page says at the door the origin the app's own session says.
  expect(ran.at(-1)?.origin?.()).toBe(PLACE.origin)
})

test("an ask the app refuses fails with its words", async () => {
  const phone = await load()
  const at = phone.engine()
  await settle()
  const asked = app.said.find((line) => line.says === "place")!
  app.hears!(
    JSON.stringify({ says: "answer", id: asked.id, refused: "Not paired." })
  )
  await expect(at).rejects.toThrow("Not paired.")
  // The engine's next try asks again, as the app's link may be up now.
  const again = phone.engine()
  await settle()
  expect(app.said.filter((line) => line.says === "place")).toHaveLength(2)
  answer("place", PLACE)
  expect((await again).url).toBe(PLACE.url)
})

test("an answer that is not its ask's kind fails the ask", async () => {
  const phone = await load()
  const at = phone.engine()
  await settle()
  answer("place", PLACE)
  const { door } = await at
  const signed = door.sign("m")
  await settle()
  answer("sign", true)
  await expect(signed).rejects.toThrow("otherwise")
})

test("an ask the app leaves unanswered fails in time", async () => {
  vi.useFakeTimers()
  try {
    const { phoneParts, ANSWER_IN } = await import("./phone")
    const at = phoneParts!.engine()
    const failed = expect(at).rejects.toThrow("did not answer")
    await vi.advanceTimersByTimeAsync(ANSWER_IN)
    await failed
  } finally {
    vi.useRealTimers()
  }
})

test("a socket goes through the app, and one it will not open hears closed", async () => {
  const phone = await load()
  const at = phone.engine()
  await settle()
  answer("place", PLACE)
  await at
  const socket = ran.at(-1)!.socket!(PLACE.url)
  const heard: string[] = []
  socket.onopen = () => heard.push("open")
  socket.onmessage = ({ data }) => heard.push(String(data))
  socket.onclose = () => heard.push("closed")
  const opened = app.said.at(-1)!
  expect(opened).toMatchObject({ says: "open", url: PLACE.url })
  const number = opened.socket
  app.hears!(JSON.stringify({ says: "opened", socket: number }))
  app.hears!(JSON.stringify({ says: "text", socket: number, text: "hi" }))
  socket.send("back")
  expect(app.said.at(-1)).toMatchObject({
    says: "send",
    socket: number,
    text: "back",
  })
  app.hears!(JSON.stringify({ says: "closed", socket: number }))
  // What comes after the end counts for nothing.
  app.hears!(JSON.stringify({ says: "text", socket: number, text: "late" }))
  expect(heard).toEqual(["open", "hi", "closed"])
})

test("a line of the app's that does not read is nothing", async () => {
  const phone = await load()
  const at = phone.engine()
  await settle()
  const asked = app.said.find((line) => line.says === "place")!
  app.hears!("{not json")
  app.hears!(JSON.stringify({ says: "answer", id: asked.id, ok: 7 }))
  app.hears!(JSON.stringify({ says: "answer", id: 999, ok: "x" }))
  let done = false
  void at.then(() => (done = true))
  await settle()
  expect(done).toBe(false)
  answer("place", PLACE)
  await at
})

test("the page asks the app to check a signature only where its WebView cannot", async () => {
  {
    const phone = await load()
    const at = phone.engine()
    await settle()
    answer("place", PLACE)
    await at
    expect(ran.at(-1)?.verify).toBeUndefined()
  }
  ran.length = 0
  vi.resetModules()
  vi.spyOn(crypto.subtle, "importKey").mockRejectedValue(
    new Error("no Ed25519")
  )
  const phone = await load()
  const at = phone.engine()
  await settle()
  answer("place", PLACE)
  await at
  const checked = ran.at(-1)!.verify!(
    new Uint8Array([1]),
    new Uint8Array([2]),
    new Uint8Array([3])
  )
  await settle()
  expect(app.said.at(-1)).toMatchObject({
    says: "verify",
    publicKey: "AQ",
    message: "Ag",
    sig: "Aw",
  })
  answer("verify", true)
  expect(await checked).toBe(true)
})

/** A line the page said, without its token. */
const bare = (line: Record<string, unknown>) =>
  Object.fromEntries(Object.entries(line).filter(([key]) => key !== "token"))

test("what the one Pane says goes to the app", async () => {
  const { phoneSays } = await import("./phone")
  vi.stubGlobal("location", { hash: ROUTE })
  const said = phoneSays!(ROUTE)
  said.title("A Task")
  said.opens("p1" as never, { kind: "files.file", args: { path: "a" } })
  expect(app.said.map(bare)).toEqual([
    { says: "title", route: ROUTE, title: "A Task" },
    {
      says: "opens",
      route: ROUTE,
      project: "p1",
      pane: { kind: "files.file", args: { path: "a" } },
    },
  ])
})

/** The route the app gave the page, as the box's messages name it. */
const ROUTE = "#one/p1/agents.task/t1/writes"
const write = (id: number, text: string, route = ROUTE) =>
  app.hears!(JSON.stringify({ says: "written", id, text, route }))

test("what the Person writes in the app's box goes by the Thread's send, and the page says once what became of it (#4422)", async () => {
  const { phoneSays, TAKES_IN } = await import("./phone")
  const { writes } = phoneSays!(ROUTE)
  const told = () =>
    app.said
      .filter((line) => line.says === "sent" || line.says === "unsent")
      .map(bare)
  vi.stubGlobal("location", { hash: ROUTE })
  // Before a Thread took the box, it waits for one a while; then it is
  // said unsent.
  vi.useFakeTimers()
  write(1, "too soon")
  await vi.advanceTimersByTimeAsync(TAKES_IN)
  vi.useRealTimers()
  expect(told()).toEqual([
    { says: "unsent", id: 1, why: "This page takes no message yet." },
  ])
  const send = vi.fn((text: string) =>
    Promise.resolve(
      text === "no" ? { unsent: "arc refused your message." } : { sent: true }
    )
  )
  // One written as the Thread loads goes once it takes the box.
  write(2, "hello")
  await settle()
  expect(told()).toHaveLength(1)
  const letGo = writes.takes(send as never)
  write(3, "no")
  await settle()
  expect(send.mock.calls).toEqual([["hello"], ["no"]])
  expect(told().slice(1)).toEqual([
    { says: "sent", id: 2 },
    { says: "unsent", id: 3, why: "arc refused your message." },
  ])
  // Let go, it sends no more; another Thread's send it takes instead.
  letGo()
  vi.useFakeTimers()
  write(4, "after")
  await vi.advanceTimersByTimeAsync(TAKES_IN)
  vi.useRealTimers()
  expect(send).toHaveBeenCalledTimes(2)
  expect(told().at(-1)).toMatchObject({ says: "unsent", id: 4 })
  // One written for the Task the page showed before goes nowhere (#4452).
  writes.takes(send as never)
  write(5, "for the last", "#one/p1/agents.task/t0/writes")
  await settle()
  expect(send).toHaveBeenCalledTimes(2)
  expect(told().at(-1)).toEqual({
    says: "unsent",
    id: 5,
    why: "This message was for another Task.",
  })
  // What the Thread would put in its composer goes to the box.
  writes.put({ text: "a quote", quote: true })
  writes.put({ text: "put back" })
  expect(app.said.filter((line) => line.says === "writes").map(bare)).toEqual([
    { says: "writes", route: ROUTE, text: "a quote", quote: true },
    { says: "writes", route: ROUTE, text: "put back" },
  ])
  // Whether a Question stands open, so the app gives it its box's room.
  writes.asking(true)
  writes.asking(false)
  expect(app.said.filter((line) => line.says === "asking").map(bare)).toEqual([
    { says: "asking", route: ROUTE, open: true },
    { says: "asking", route: ROUTE, open: false },
  ])
})

test("what was written as the page loaded goes once its Thread takes the box, one after another (#4452)", async () => {
  const { phoneSays } = await import("./phone")
  vi.stubGlobal("location", { hash: ROUTE })
  write(1, "a")
  write(2, "b")
  // The Thread sends one at a time, as its Send does.
  let going = false
  const send = vi.fn(async () => {
    if (going) return { unsent: "Your last message is still on its way." }
    going = true
    await settle()
    going = false
    return { sent: true } as const
  })
  phoneSays!(ROUTE).writes.takes(send)
  await vi.waitFor(() =>
    expect(app.said.filter((line) => line.says === "sent")).toHaveLength(2)
  )
  expect(send.mock.calls).toEqual([["a"], ["b"]])
})

test("a message that expired behind another never goes later (#5019)", async () => {
  const { phoneSays, TAKES_IN } = await import("./phone")
  vi.stubGlobal("location", { hash: ROUTE })
  vi.useFakeTimers()
  try {
    write(1, "1")
    write(2, "2")
    const send = vi.fn(async () => {
      await new Promise((done) => setTimeout(done, TAKES_IN + 1))
      return { sent: true } as const
    })
    const leave = phoneSays!(ROUTE).writes.takes(send)
    leave()
    phoneSays!(ROUTE).writes.takes(send)
    await vi.advanceTimersByTimeAsync(TAKES_IN + 1)
    expect(send.mock.calls).toEqual([["1"]])
    expect(app.said.map(bare)).toEqual([
      { says: "unsent", id: 2, why: "This page takes no message yet." },
      { says: "sent", id: 1 },
    ])
  } finally {
    vi.useRealTimers()
  }
})

test("the first message waits for its own Thread, even during a change of route (#5019)", async () => {
  const { phoneSays } = await import("./phone")
  let finish!: () => void
  const pending = new Promise<void>((done) => (finish = done))
  const old = vi.fn(async () => {
    await pending
    return { sent: true } as const
  })
  const next = vi.fn(async () => ({ sent: true }) as const)
  vi.stubGlobal("location", { hash: ROUTE })
  const previous = phoneSays!(ROUTE)
  write(2, "for the first Task")
  const leave = previous.writes.takes(old)
  const route = "#one/p2/agents.task/new/writes"
  location.hash = route
  write(1, "hello", route)
  expect(old.mock.calls).toEqual([["for the first Task"]])
  leave()
  previous.writes.takes(old)
  previous.opens("p1" as never, {
    kind: "agents.task",
    args: { thread: "old" },
  })
  previous.writes.put({ text: "late" })
  previous.writes.asking(true)
  previous.title("The old Task")
  expect(old).toHaveBeenCalledTimes(1)
  phoneSays!(route).writes.takes(next)
  await settle()
  expect(next.mock.calls).toEqual([["hello"]])
  expect(app.said.map(bare)).toEqual([{ says: "sent", id: 1 }])
  finish()
  await settle()
  expect(app.said.map(bare)).toEqual([
    { says: "sent", id: 1 },
    { says: "sent", id: 2 },
  ])
})

test("what lies under the app's controls is the page's to pad by, as it changes (#4512)", async () => {
  const style = new Map<string, string>()
  vi.stubGlobal("document", {
    documentElement: {
      style: {
        setProperty: (name: string, value: string) => style.set(name, value),
      },
    },
  })
  await load()
  const tell = (top: number, bottom: number) =>
    app.hears!(JSON.stringify({ says: "under", top, bottom }))
  tell(59, 88)
  expect(Object.fromEntries(style)).toEqual({
    "--under-top": "59px",
    "--under-bottom": "88px",
  })
  // The keyboard up, then the box gone for a Question.
  tell(59, 336)
  expect(style.get("--under-bottom")).toBe("336px")
})

test("a message for a newly selected tab never reaches the box still mounted underneath it", async () => {
  const { phoneSays } = await import("./phone")
  const tab = ROUTE + "/agents.side/s1"
  const task = vi.fn(async () => ({ sent: true as const }))
  const side = vi.fn(async () => ({ sent: true as const }))
  vi.stubGlobal("location", { hash: ROUTE })
  const leave = phoneSays!(ROUTE).writes.takes(task)
  const write = (route: string, id: number) =>
    app.hears!(JSON.stringify({ says: "written", id, text: "private", route }))
  vi.stubGlobal("location", { hash: tab })
  write(tab, 1)
  await settle()
  expect(task).not.toHaveBeenCalled()
  const back = phoneSays!(tab).writes.takes(side)
  leave()
  await vi.waitFor(() => expect(side.mock.calls).toEqual([["private"]]))
  vi.stubGlobal("location", { hash: ROUTE })
  write(tab, 2)
  write(ROUTE, 3)
  back()
  phoneSays!(ROUTE).writes.takes(task)
  await vi.waitFor(() => expect(task.mock.calls).toEqual([["private"]]))
  expect(side).toHaveBeenCalledTimes(1)
  expect(app.said.find((line) => line.says === "unsent")).toMatchObject({
    id: 2,
  })
})
