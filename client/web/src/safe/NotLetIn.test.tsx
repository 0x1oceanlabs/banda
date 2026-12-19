// @vitest-environment happy-dom
import type { NotLetIn } from "@banda/core"
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, test, vi } from "vitest"
import { device } from "../boot"
import { NotLetInCard } from "./NotLetIn"

vi.mock("../boot", () => ({
  device: {
    has: () => true,
    hosts: { pair: vi.fn() },
    problems: { logs: vi.fn() },
    reopen: vi.fn(() => Promise.resolve(undefined)),
  },
}))

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

let root: Root | undefined
let page: HTMLElement

beforeEach(() => {
  page = document.body.appendChild(document.createElement("div"))
})

afterEach(() => {
  act(() => root?.unmount())
  page.remove()
  vi.clearAllMocks()
})

async function draw(notLetIn: NotLetIn) {
  root = createRoot(page)
  await act(async () => root?.render(<NotLetInCard notLetIn={notLetIn} />))
}

const buttons = () =>
  [...page.querySelectorAll("button")].map((one) => one.textContent)

const button = (name: string) =>
  [...page.querySelectorAll("button")].find((one) => one.textContent === name)!

test("a key taken says so, the engine's words, where a device is removed, and tries now or opens the log", async () => {
  await draw({
    cause: "taken",
    said: "This key is paired already, as Elsewhere. Remove that device first.",
  })
  expect(page.querySelector("h1")?.textContent).toBe(
    "This window's key is taken"
  )
  expect(page.textContent).toContain("Settings → Devices")
  expect(page.textContent).toContain(
    "This key is paired already, as Elsewhere."
  )
  expect(buttons()).toEqual(["Try now", "Open the log"])
  await act(async () => button("Try now").click())
  expect(device.hosts.pair).toHaveBeenCalledWith("")
  act(() => button("Open the log").click())
  expect(device.problems.logs).toHaveBeenCalledOnce()
})

test("an older engine is never asked again: Banda quits and opens again, and a reopen that could not says why", async () => {
  await draw({ cause: "older", said: "its engine is older than this window" })
  expect(page.querySelector("h1")?.textContent).toBe(
    "This window is newer than Banda here"
  )
  expect(buttons()).toEqual(["Quit and reopen Banda", "Open the log"])
  vi.mocked(device.reopen).mockResolvedValueOnce(
    "Banda could not open again: no such file"
  )
  await act(async () => button("Quit and reopen Banda").click())
  expect(device.reopen).toHaveBeenCalledOnce()
  expect(page.textContent).toContain("Banda could not open again")
})

test("a start that stands at the card did not break: it is not counted as one that did", async () => {
  vi.useFakeTimers()
  localStorage.setItem("banda.starts", "1")
  await draw({ cause: "silent", said: "its engine did not answer." })
  act(() => vi.advanceTimersByTime(5000))
  expect(localStorage.getItem("banda.starts")).toBeNull()
  vi.useRealTimers()
})

test("an engine that does not answer is said in the card's words, not its own again", async () => {
  await draw({ cause: "silent", said: "its engine did not answer." })
  expect(page.querySelector("h1")?.textContent).toBe(
    "Banda here isn't answering"
  )
  expect(page.textContent).not.toContain("its engine did not answer.")
  expect(buttons()).toEqual(["Try now", "Open the log"])
})
