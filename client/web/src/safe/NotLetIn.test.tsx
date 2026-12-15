// @vitest-environment happy-dom
import type { HostState } from "@banda/core"
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, test, vi } from "vitest"
import { device } from "../boot"
import { NotLetInCard, useNotLetIn } from "./NotLetIn"

/** What main says of this machine's engine, and who follows it. */
const said: { now?: HostState; take?: (here: HostState) => void } = {}

vi.mock("../boot", () => ({
  device: {
    hosts: {
      pair: vi.fn(),
      get here() {
        return {
          now: () => Promise.resolve(said.now),
          follow: (take: (here: HostState) => void) => {
            said.take = take
            return () => (said.take = undefined)
          },
        }
      },
    },
    problems: { logs: vi.fn() },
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
  vi.mocked(device.hosts.pair!).mockClear()
  vi.mocked(device.problems.logs).mockClear()
  said.now = undefined
})

/** The window's start as it draws it: the card while main says why it
 * was not let in, nothing else. */
function Start() {
  const notLetIn = useNotLetIn()
  return notLetIn ? <NotLetInCard notLetIn={notLetIn} /> : null
}

const refused = (
  cause: "older" | "taken" | "silent" | "other",
  words: string
): HostState => ({
  name: "",
  state: "refused",
  why: `Banda on this machine has not let this window in: ${words}`,
  notLetIn: { cause, said: words },
})

const buttons = () =>
  [...page.querySelectorAll("button")].map((one) => one.textContent)

async function draw() {
  root = createRoot(page)
  await act(async () => root?.render(<Start />))
}

test("a key taken says so, the engine's words, and tries now or opens the log", async () => {
  said.now = refused(
    "taken",
    "This key is paired already, as Elsewhere. Remove that device first."
  )
  await draw()
  expect(page.querySelector("h1")?.textContent).toBe(
    "This window's key is taken"
  )
  expect(page.textContent).toContain(
    "This key is paired already, as Elsewhere."
  )
  expect(buttons()).toEqual(["Try now", "Open the log"])
  const [tryNow, log] = page.querySelectorAll("button")
  await act(async () => tryNow!.click())
  expect(device.hosts.pair).toHaveBeenCalledWith("")
  act(() => log!.click())
  expect(device.problems.logs).toHaveBeenCalledOnce()
})

test("an older engine is never asked again: the card says to quit and open Banda again", async () => {
  said.now = refused("older", "its engine is older than this window")
  await draw()
  expect(page.querySelector("h1")?.textContent).toBe(
    "This window is newer than Banda here"
  )
  expect(page.textContent).toContain("Quit Banda and open it again")
  expect(buttons()).toEqual(["Open the log"])
})

test("the card goes as main says the window was let in, and comes as it says why not", async () => {
  // Main's first answer comes after it told a change: the change wins.
  said.now = { name: "", state: "connecting" }
  await draw()
  expect(page.textContent).toBe("")
  act(() => said.take?.(refused("silent", "its engine did not answer.")))
  expect(page.querySelector("h1")?.textContent).toBe(
    "Banda here isn't answering"
  )
  // Its own words are said in the card's, not again below them.
  expect(page.textContent).not.toContain("its engine did not answer.")
  // As main tries again, the card stays.
  act(() => said.take?.({ name: "", state: "connecting" }))
  expect(page.querySelector("h1")?.textContent).toBe(
    "Banda here isn't answering"
  )
  act(() =>
    said.take?.({
      name: "",
      state: "live",
      build: null,
      version: null,
      own: { build: null, version: null },
    })
  )
  expect(page.textContent).toBe("")
})
