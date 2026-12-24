/** The blocker's lists: what is kept, and when they are fetched again. */
import {
  existsSync,
  mkdtempSync,
  rmSync,
  utimesSync,
  writeFileSync,
} from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { adsAndTrackingLists, FiltersEngine } from "@ghostery/adblocker"
import { afterEach, beforeEach, expect, test, vi } from "vitest"
import { keptLists } from "./lists"

let folder: string
let kept: string
const log = vi.fn()
beforeEach(() => {
  folder = mkdtempSync(join(tmpdir(), "banda-blocker-"))
  kept = join(folder, "blocker.bin")
  log.mockReset()
})
afterEach(() => {
  vi.useRealTimers()
  rmSync(folder, { recursive: true, force: true })
})

/** The lists kept in `kept`, fetched by `fetcher`. */
const lists = (fetcher: typeof fetch, came?: () => void) =>
  keptLists({
    kept,
    read: (bytes) => FiltersEngine.deserialize(bytes),
    build: (got) => FiltersEngine.fromLists(got, adsAndTrackingLists),
    log,
    came,
    fetcher,
  })
const engine = () => FiltersEngine.parse("||ads.example^\n")
/** Lists a day and an hour old. */
const old = () => {
  writeFileSync(kept, engine().serialize())
  const then = Date.now() / 1000 - 25 * 60 * 60
  utimesSync(kept, then, then)
}
/** GitHub: the lists, an error page, or an address that never answers. */
const answers = () =>
  vi.fn(
    async (url: string | URL | Request) =>
      new Response(
        String(url).endsWith(".json")
          ? '{"redirects":[],"scriptlets":[]}'
          : "||ads.example^\n"
      )
  )
const errs = () =>
  answers().mockImplementation(async () => new Response("no", { status: 429 }))
const silent = () => vi.fn(() => new Promise<Response>(() => {}))

test("lists under a day old are read, and nothing is fetched", async () => {
  writeFileSync(kept, engine().serialize())
  const fetched = answers()
  const kepts = lists(fetched)
  await kepts.ready()
  expect(kepts.now()).not.toBeNull()
  expect(fetched).not.toHaveBeenCalled()
})

test("old lists are used at once, and fetched behind", async () => {
  old()
  const fetched = silent()
  const kepts = lists(fetched)
  await kepts.ready()
  expect(kepts.now()).not.toBeNull()
  expect(fetched).toHaveBeenCalled()
})

test("a file that is no lists is fetched again, and kept whole", async () => {
  writeFileSync(kept, "half a file")
  const kepts = lists(answers())
  await kepts.ready()
  expect(kepts.now()).not.toBeNull()
  await vi.waitFor(async () => {
    const again = lists(silent())
    await again.ready()
    expect(again.now()).not.toBeNull()
  })
})

test("a server's error page is no list, and the next page after a while asks again", async () => {
  vi.useFakeTimers({ toFake: ["Date"] })
  const answer = errs()
  const kepts = lists(answer)
  await kepts.ready()
  await vi.waitFor(() => expect(log).toHaveBeenCalled(), 10_000)
  expect(kepts.now()).toBeNull()
  expect(existsSync(kept)).toBe(false)
  const before = answer.mock.calls.length
  await kepts.ready()
  expect(answer).toHaveBeenCalledTimes(before)
  answer.mockImplementation(answers())
  vi.setSystemTime(Date.now() + 2 * 60 * 1000)
  // It waits for the lists no more: they come behind.
  await kepts.ready()
  await vi.waitFor(() => expect(kepts.now()).not.toBeNull())
}, 20_000)

test("with no lists and no answer, the pages wait once, together", async () => {
  const kepts = lists(silent())
  const start = Date.now()
  await Promise.all([kepts.ready(), kepts.ready()])
  await kepts.ready()
  expect(Date.now() - start).toBeLessThan(3_000)
  expect(kepts.now()).toBeNull()
})

test("a list Ghostery dropped leaves the rest", async () => {
  const all = answers()
  const kepts = lists(async (url) =>
    String(url).includes("easyprivacy")
      ? new Response("404: Not Found", { status: 404 })
      : all(url)
  )
  await kepts.ready()
  expect(kepts.now()).not.toBeNull()
})

test("most lists gone are no lists: the ones kept stay", async () => {
  old()
  const kepts = lists(vi.fn(async () => new Response("", { status: 404 })))
  await kepts.ready()
  const were = kepts.now()
  await vi.waitFor(
    () =>
      expect(log).toHaveBeenCalledWith(expect.stringContaining("not fetched")),
    10_000
  )
  expect(kepts.now()).toBe(were)
}, 20_000)

test("its holder is told the lists kept, then the ones fetched", async () => {
  old()
  const told: unknown[] = []
  const kepts = lists(answers(), () => told.push(kepts.now()))
  await kepts.ready()
  await vi.waitFor(() => expect(told).toHaveLength(2))
  expect(told[0]).not.toBe(told[1])
  expect(told).not.toContain(null)
})
