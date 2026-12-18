// @vitest-environment happy-dom
import { act } from "react"
import { type Engine, Refused } from "@banda/contract"
import { createRoot } from "react-dom/client"
import { afterEach, beforeEach, expect, test, vi } from "vitest"
import { renderToStaticMarkup } from "react-dom/server"
import { machineAtDoor } from "../boot/browser"
import { servedAgain } from "../safe/starts"
import { hearMissing, missing, NoAnswer, NotCome, notComeIn } from "./NotCome"

vi.mock("../boot/browser", () => ({
  ANSWERS_IN: 5000,
  machineAtDoor: vi.fn(),
  within: () => new AbortController().signal,
}))
vi.mock("../safe/starts", () => ({
  servedAgain: vi.fn(),
  waits: () => () => {},
}))
Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const refused = new Refused({ code: "forbidden", message: "Not yours." })
const unsent = new Refused(
  { code: "invalid", message: "No such method." },
  { unsent: true }
)

const page = Object.assign(new EventTarget(), { hidden: false })
const turn = (hidden: boolean) => {
  page.hidden = hidden
  page.dispatchEvent(new Event("visibilitychange"))
}

beforeEach(() => {
  vi.useFakeTimers()
  page.hidden = false
  vi.stubGlobal("document", page)
})
afterEach(() => {
  vi.useRealTimers()
  vi.unstubAllGlobals()
  vi.mocked(servedAgain).mockReset()
  vi.mocked(machineAtDoor).mockReset()
  vi.restoreAllMocks()
})

test("a page says the window did not come after a while in sight, and once ended never", () => {
  const say = vi.fn()
  notComeIn(say, 1000)
  vi.advanceTimersByTime(999)
  expect(say).not.toHaveBeenCalled()
  vi.advanceTimersByTime(1)
  expect(say).toHaveBeenCalledOnce()

  const ended = vi.fn()
  notComeIn(ended, 1000)()
  turn(false)
  vi.advanceTimersByTime(5000)
  expect(ended).not.toHaveBeenCalled()
})

test("a page out of sight waits anew as it comes back", () => {
  const say = vi.fn()
  notComeIn(say, 1000)
  vi.advanceTimersByTime(900)
  turn(true)
  vi.advanceTimersByTime(60_000)
  turn(false)
  vi.advanceTimersByTime(900)
  expect(say).not.toHaveBeenCalled()
  vi.advanceTimersByTime(100)
  expect(say).toHaveBeenCalledOnce()
})

test("a page that starts out of sight waits from when it is seen", () => {
  page.hidden = true
  const say = vi.fn()
  notComeIn(say, 1000)
  vi.advanceTimersByTime(60_000)
  turn(false)
  vi.advanceTimersByTime(999)
  expect(say).not.toHaveBeenCalled()
  vi.advanceTimersByTime(1)
  expect(say).toHaveBeenCalledOnce()
})

test("a file on its way is still loading; one that did not arrive blames the connection, in each browser; any other error says itself", () => {
  const says = (failed?: string) =>
    renderToStaticMarkup(<NotCome failed={failed && new TypeError(failed)} />)
  expect(says()).toContain("Still loading")
  expect(says()).not.toContain("connection")
  for (const gone of [
    "Failed to fetch dynamically imported module: https://a/App.js",
    "error loading dynamically imported module: https://a/App.js",
    "Importing a module script failed.",
    "'text/html' is not a valid JavaScript MIME type.",
    "Unable to preload CSS for /assets/App.css",
  ])
    expect(says(gone)).toContain("Check your connection")
  expect(says("x.at is not a function")).toContain("x.at is not a function")
  expect(says("x.at is not a function")).not.toContain("connection")
})

const cards = [
  ["Banda didn't load", <NotCome failed={new Error("broke")} />],
  // Still loading asks the door too: the network alone does not say the
  // machine is there, and the page loaded again is gone where it is not.
  ["Still loading", <NotCome />],
] as const
test.each(
  [
    ["the door answers", "team", false, 1],
    ["no Banda answers", undefined, false, 0],
    ["the window came meanwhile", "team", true, 0],
  ].flatMap((row) => cards.map(([named, card]) => [...row, named, card]))
)(
  "Try again, where %s, on %s",
  async (_, machine, came, loads, _named, card) => {
    vi.unstubAllGlobals()
    vi.mocked(servedAgain).mockClear()
    let answer: (machine?: string) => void = () => {}
    vi.mocked(machineAtDoor).mockReturnValue(
      new Promise((done) => (answer = done))
    )
    const at = document.body.appendChild(document.createElement("div"))
    const root = createRoot(at)
    act(() => root.render(card))
    act(() => at.querySelector("button")!.click())
    // It shows that it asks, and takes no second press meanwhile.
    expect(
      at.querySelector("button:disabled [data-slot=spinner]")
    ).not.toBeNull()
    if (came) act(() => root.render(<p>The window</p>))
    await act(async () => answer(machine as string | undefined))
    expect(servedAgain).toHaveBeenCalledTimes(loads as number)
    act(() => root.unmount())
    at.remove()
  }
)

test("the page's own files that did not arrive are heard from their elements and read from the browser's timing, others' never (#4134)", () => {
  vi.unstubAllGlobals()
  const own = (path: string) => `${location.origin}/assets/${path}`
  vi.spyOn(performance, "getEntriesByType").mockReturnValue([
    { name: own("Pairing-1.js"), decodedBodySize: 0 },
    { name: own("App-2.js"), decodedBodySize: 120, responseStatus: 404 },
    { name: own("react-3.js"), decodedBodySize: 900, responseStatus: 200 },
    { name: "https://cdn.example/font.css", decodedBodySize: 0 },
    { name: `${location.origin}/manifest.webmanifest`, decodedBodySize: 0 },
  ] as never)
  const stop = hearMissing(window, new EventTarget() as Performance)
  const link = document.head.appendChild(document.createElement("link"))
  link.rel = "modulepreload"
  link.href = own("index-4.css")
  link.dispatchEvent(new Event("error"))
  const empty = document.head.appendChild(document.createElement("script"))
  empty.dispatchEvent(new Event("error"))
  stop()
  const after = document.head.appendChild(document.createElement("link"))
  after.href = own("late-5.js")
  after.dispatchEvent(new Event("error"))
  const said = `Failed to fetch dynamically imported module: ${own("Files-6.js")}`
  expect(missing(said).sort()).toEqual(
    [
      own("App-2.js"),
      own("Pairing-1.js"),
      own("index-4.css"),
      own("Files-6.js"),
    ].sort()
  )
  for (const one of [link, empty, after]) one.remove()
})

test("what the browser's timing says as it is full, at 250 entries, is kept, and it is cleared to read the next (#4118)", () => {
  vi.unstubAllGlobals()
  const early = `${location.origin}/assets/Early-7.js`
  const cleared = vi.fn()
  const timing = Object.assign(new EventTarget(), {
    getEntriesByType: () => [{ name: early, decodedBodySize: 0 }],
    clearResourceTimings: cleared,
  }) as unknown as Performance
  const stop = hearMissing(window, timing)
  timing.dispatchEvent(new Event("resourcetimingbufferfull"))
  stop()
  timing.dispatchEvent(new Event("resourcetimingbufferfull"))
  expect(cleared).toHaveBeenCalledOnce()
  // Gone from the browser's timing, it is the page's still.
  vi.spyOn(performance, "getEntriesByType").mockReturnValue([])
  expect(missing()).toContain(early)
})

test("Try again where a file did not arrive asks for it anew before the page loads again, as WebKit gives the page the failure it kept until then (#4134)", async () => {
  vi.unstubAllGlobals()
  const order: string[] = []
  vi.mocked(machineAtDoor).mockResolvedValue("team")
  vi.mocked(servedAgain).mockImplementation(() => void order.push("load"))
  const file = `${location.origin}/assets/App-1.js`
  vi.spyOn(performance, "getEntriesByType").mockReturnValue([
    { name: file, decodedBodySize: 0 },
  ] as never)
  vi.stubGlobal(
    "fetch",
    vi.fn(async (href: string, asked: RequestInit) => {
      order.push(`${href} ${asked.cache}`)
      // Gone, as an older page's file after an update: answered still.
      return new Response(null, { status: 404 })
    })
  )
  const at = document.body.appendChild(document.createElement("div"))
  const root = createRoot(at)
  const gone = new TypeError("Importing a module script failed.")
  act(() => root.render(<NotCome failed={gone} />))
  await act(async () => at.querySelector("button")!.click())
  // Each asked anew first, then the page is loaded again.
  expect(order).toContain(`${file} reload`)
  expect(order.indexOf("load")).toBe(order.length - 1)
  act(() => root.unmount())
  at.remove()
})

test.each([
  ["answers", "open", async () => [], 1, false],
  [
    "refuses, which is an answer too",
    "open",
    () => Promise.reject(refused),
    1,
    false,
  ],
  [
    "is gone: the door is asked",
    "open",
    () => Promise.reject(new Error("away")),
    0,
    true,
  ],
  [
    "lacks the method here, unsent: the door is asked",
    "open",
    () => Promise.reject(unsent),
    0,
    true,
  ],
  ["is reconnecting: the door is asked at once", "lost", undefined, 0, true],
  [
    "was told goodbye by the machine, which is an answer",
    "refused",
    undefined,
    1,
    false,
  ],
])(
  "Try again where the engine the page reached %s, over the connection the window's code does not hold up",
  async (_, state, answer, loads, doorAsked) => {
    vi.unstubAllGlobals()
    vi.mocked(servedAgain).mockClear()
    vi.mocked(machineAtDoor).mockReset()
    const call = vi.fn(answer)
    const engine = { call, status: { state }, heard: 0 } as unknown as Engine
    const at = document.body.appendChild(document.createElement("div"))
    const root = createRoot(at)
    act(() => root.render(<NotCome engine={() => engine} />))
    await act(async () => at.querySelector("button")!.click())
    expect(call.mock.calls).toEqual(
      state === "open" ? [["sharing.state", {}, { once: true }]] : []
    )
    expect(servedAgain).toHaveBeenCalledTimes(loads)
    expect(vi.mocked(machineAtDoor).mock.calls.length > 0).toBe(doorAsked)
    act(() => root.unmount())
    at.remove()
  }
)

test("Try again where the engine was heard just now loads the page again, asking nothing", async () => {
  vi.unstubAllGlobals()
  vi.mocked(servedAgain).mockClear()
  vi.mocked(machineAtDoor).mockReset()
  const call = vi.fn()
  const engine = {
    call,
    status: { state: "open" },
    heard: Date.now(),
  } as unknown as Engine
  const at = document.body.appendChild(document.createElement("div"))
  const root = createRoot(at)
  act(() => root.render(<NotCome engine={() => engine} />))
  await act(async () => at.querySelector("button")!.click())
  expect(call).not.toHaveBeenCalled()
  expect(machineAtDoor).not.toHaveBeenCalled()
  expect(servedAgain).toHaveBeenCalledTimes(1)
  act(() => root.unmount())
  at.remove()
})

test("a machine that answers is not told to be silent: its first words are still loading", () => {
  vi.unstubAllGlobals()
  const at = document.createElement("div")
  const root = createRoot(at)
  const draw = (answers: boolean, refused?: string) =>
    act(() =>
      root.render(
        <NoAnswer refused={refused} answers={answers} engine={{} as Engine} />
      )
    )
  const waited = (ms: number) => act(() => vi.advanceTimersByTime(ms))
  draw(true)
  waited(14_999)
  expect(at.textContent).toBe("")
  waited(1)
  expect(at.textContent).toContain("Still loading")
  draw(false)
  expect(at.textContent).toContain("No answer")
  // Refused, the door's own cards go first.
  draw(false, "No more devices.")
  expect(at.textContent).not.toContain("Not let in")
  waited(6_000)
  expect(at.textContent).toContain("Not let inNo more devices.")
  act(() => root.unmount())
})
