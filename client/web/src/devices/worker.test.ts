// The page's worker (`public/sw.js`), which no bundle holds, run as it is.
import { readFileSync } from "node:fs"
import { join } from "node:path"
import { afterEach, beforeEach, expect, test, vi } from "vitest"

type Shown = { tag: string; title: string; data: unknown; close: () => void }

const SOURCE = readFileSync(
  join(import.meta.dirname, "../../public/sw.js"),
  "utf8"
)

/** The worker, with what the device shows and a machine's push to it. */
function started() {
  const shown = new Map<string, Shown>()
  const hears = new Map<string, (event: unknown) => void>()
  const self = {
    addEventListener: (name: string, heard: (event: unknown) => void) =>
      hears.set(name, heard),
    registration: {
      getNotifications: async () => [...shown.values()],
      showNotification: async (title: string, said: Omit<Shown, "title">) => {
        const close = () => shown.delete(said.tag)
        shown.set(said.tag, { ...said, title, close })
      },
    },
  }
  new Function("self", SOURCE)(self)
  const push = async (tag: string) => {
    let done: unknown
    hears.get("push")!({
      data: { json: () => ({ title: tag, tag }) },
      waitUntil: (until: unknown) => (done = until),
    })
    await done
  }
  return { push, tags: () => [...shown.keys()] }
}

beforeEach(() => void vi.useFakeTimers())
afterEach(() => void vi.useRealTimers())

test("a Task that calls anew takes back what it asked behind another Question, and none asked with it (#3760)", async () => {
  const { push, tags } = started()
  // Two asked at once may come in either order.
  await push("one:q2")
  await push("one")
  await push("two:q9")
  expect(tags()).toEqual(["one:q2", "one", "two:q9"])
  vi.advanceTimersByTime(60_000)
  // Another Question behind it leaves them.
  await push("one:q3")
  expect(tags()).toEqual(["one:q2", "one", "two:q9", "one:q3"])
  vi.advanceTimersByTime(60_000)
  await push("one")
  expect(tags()).toEqual(["one", "two:q9"])
})
