import { beforeEach, expect, test, vi } from "vitest"

const kept = () => Number(localStorage.getItem("banda.starts")) || 0

let sight = Object.assign(new EventTarget(), { hidden: false })
let events = new EventTarget()

/** The module as a page just loaded has it: its storage is the browser's. */
const page = async () => {
  vi.resetModules()
  sight = Object.assign(new EventTarget(), { hidden: false })
  events = new EventTarget()
  vi.stubGlobal("document", sight)
  vi.stubGlobal("addEventListener", events.addEventListener.bind(events))
  return import("./starts")
}
/** The page is left: the Person closes it, or loads it again. */
const leave = () => events.dispatchEvent(new Event("pagehide"))
/** The page goes out of sight, as a phone's does behind another app. */
const turn = (hidden: boolean) => {
  sight.hidden = hidden
  sight.dispatchEvent(new Event("visibilitychange"))
}

beforeEach(() => {
  const store = new Map<string, string>()
  vi.stubGlobal("localStorage", {
    getItem: (key: string) => store.get(key) ?? null,
    setItem: (key: string, value: string) => void store.set(key, value),
    removeItem: (key: string) => void store.delete(key),
  })
  vi.stubGlobal("location", { reload: () => {} })
})

test("a start that is left before it stands is kept as broken", async () => {
  expect((await page()).starting()).toBe(0)
  expect((await page()).starting()).toBe(1)
  expect((await page()).starting()).toBe(2)
})

test("a start left while the page waits is not kept, whichever wait ended first", async () => {
  const { starting, waits } = await page()
  const door = waits()
  expect(starting()).toBe(0)
  waits()
  door()
  leave()
  expect(kept()).toBe(0)
})

test("a tab that dies in sight is kept, be it as its wait ends", async () => {
  const { starting, waits } = await page()
  starting()
  waits()
  expect(kept()).toBe(1)
})

test("out of sight a page that waits is not kept, and is again as it is back", async () => {
  const { starting, waits } = await page()
  starting()
  const answer = waits()
  turn(true)
  expect(kept()).toBe(0)
  turn(false)
  expect(kept()).toBe(1)
  answer()
  turn(true)
  leave()
  expect(kept()).toBe(1)
})

test("a wait takes back only its own start, not those that broke before", async () => {
  ;(await page()).starting()
  const { starting, waits } = await page()
  expect(starting()).toBe(1)
  waits()
  expect(kept()).toBe(2)
  leave()
  leave()
  expect(kept()).toBe(1)
})

test("a page served again before any start began takes none back", async () => {
  ;(await page()).starting()
  ;(await page()).servedAgain()
  expect(kept()).toBe(1)
})

test("a start that went well is kept no more, whatever waits after", async () => {
  vi.useFakeTimers()
  const { starting, stands, waits } = await page()
  starting()
  stands()
  vi.advanceTimersByTime(5000)
  expect(kept()).toBe(0)
  waits()()
  expect(kept()).toBe(0)
  vi.useRealTimers()
})
