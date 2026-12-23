import type { ProjectId } from "@banda/contract"
import type { WindowApi } from "@banda/ui/module"
import type { Listed } from "@banda/ui/pane"
import { afterEach, expect, test, vi } from "vitest"
import { followThreads } from "./page-threads"
import { followLists } from "./threads"

const project = "01a28a05-0000-7000-8000-000000000001" as ProjectId

const main = vi.hoisted(() => ({ ended: vi.fn(), settled: vi.fn() }))
vi.mock("./host", () => ({ browserHost: () => main }))
vi.mock("./pages", () => ({
  drivers: () => new Set(["a1"]),
  lends: () => [{ agent: "a2", project }],
  watchPages: () => () => undefined,
}))

afterEach(() => vi.clearAllMocks())

/** A window that lists `rows`, and `list`, which lists others. */
function windowOf(rows: Partial<Listed>[]) {
  const heard = new Set<() => void>()
  const subscribe = (listener: () => void) => {
    heard.add(listener)
    return () => heard.delete(listener)
  }
  return {
    api: {
      items: { get: () => ({ [project]: rows }), subscribe },
      tiled: { subscribe },
    } as unknown as WindowApi,
    list: (next: Partial<Listed>[]) => {
      rows = next
      for (const listener of heard) listener()
    },
  }
}

const a1 = { agent: "a1", changed: 1, began: 5 }
const a2 = { agent: "a2", changed: 1 }

test("a turn that ended ends its drive, and a Thread that is gone its lend", () => {
  const window = windowOf([a1, a2])
  const stops = [followLists(window.api), followThreads()]
  expect(main.settled).not.toHaveBeenCalled()
  window.list([{ agent: "a1", changed: 2 }, a2])
  expect(main.settled.mock.calls).toEqual([["a1"]])
  expect(main.ended).not.toHaveBeenCalled()
  window.list([{ agent: "a1", changed: 2 }])
  expect(main.ended.mock.calls).toEqual([["a2"]])
  for (const stop of stops) stop()
})

test("a window that goes, whichever follower stops first, ends no drive and no lend", () => {
  const window = windowOf([a1, a2])
  const unfollow = followThreads()
  const unlist = followLists(window.api)
  unlist()
  unfollow()
  expect(main.settled).not.toHaveBeenCalled()
  expect(main.ended).not.toHaveBeenCalled()
})
