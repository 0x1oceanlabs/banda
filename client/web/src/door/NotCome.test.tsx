// @vitest-environment happy-dom
import { act } from "react"
import { createRoot } from "react-dom/client"
import { afterEach, beforeEach, expect, test, vi } from "vitest"
import { renderToStaticMarkup } from "react-dom/server"
import { machineAtDoor } from "../boot/browser"
import { servedAgain } from "../safe/starts"
import { NoAnswer, NotCome, notComeIn } from "./NotCome"

vi.mock("../boot/browser", () => ({ machineAtDoor: vi.fn() }))
vi.mock("../safe/starts", () => ({
  servedAgain: vi.fn(),
  waits: () => () => {},
}))
Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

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

test.each([
  ["the door answers", "team", false, 1],
  ["no Banda answers", undefined, false, 0],
  ["the window came meanwhile", "team", true, 0],
])("Try again, where %s", async (_, machine, came, loads) => {
  vi.unstubAllGlobals()
  vi.mocked(servedAgain).mockClear()
  let answer: (machine?: string) => void = () => {}
  vi.mocked(machineAtDoor).mockReturnValue(
    new Promise((done) => (answer = done))
  )
  const at = document.body.appendChild(document.createElement("div"))
  const root = createRoot(at)
  act(() => root.render(<NotCome failed={new Error("broke")} />))
  act(() => at.querySelector("button")!.click())
  // It shows that it asks, and takes no second press meanwhile.
  expect(at.querySelector("button:disabled [data-slot=spinner]")).not.toBeNull()
  if (came) act(() => root.render(<p>The window</p>))
  await act(async () => answer(machine))
  expect(servedAgain).toHaveBeenCalledTimes(loads)
  act(() => root.unmount())
  at.remove()
})

test.each([
  [true, 1],
  [false, 0],
])(
  "Try again on a page still loading asks no door, which what is on its way would hold up: online (%s) is enough",
  async (onLine, loads) => {
    vi.unstubAllGlobals()
    vi.stubGlobal("navigator", { onLine })
    vi.mocked(servedAgain).mockClear()
    vi.mocked(machineAtDoor).mockClear()
    const at = document.body.appendChild(document.createElement("div"))
    const root = createRoot(at)
    act(() => root.render(<NotCome />))
    await act(async () => at.querySelector("button")!.click())
    expect(servedAgain).toHaveBeenCalledTimes(loads)
    expect(machineAtDoor).not.toHaveBeenCalled()
    act(() => root.unmount())
    at.remove()
  }
)

test("a machine that answers is not told to be silent: its first words are still loading", () => {
  vi.unstubAllGlobals()
  const at = document.createElement("div")
  const root = createRoot(at)
  const draw = (answers: boolean, refused?: string) =>
    act(() => root.render(<NoAnswer refused={refused} answers={answers} />))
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
