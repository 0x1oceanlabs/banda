// The page's worker (`public/sw.js`), which no bundle holds, run as it is.
import { readFileSync } from "node:fs"
import { join } from "node:path"
import { expect, test } from "vitest"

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
        // A moment later, as a browser shows one.
        await new Promise((shows) => setTimeout(shows))
        const close = () => shown.delete(said.tag)
        shown.set(said.tag, { ...said, title, close })
      },
    },
  }
  new Function("self", SOURCE)(self)
  const push = async (tag: string, at?: number, calls?: string[]) => {
    let done: unknown
    hears.get("push")!({
      data: { json: () => ({ title: tag, tag, at, calls }) },
      waitUntil: (until: unknown) => (done = until),
    })
    await done
  }
  return { push, tags: () => [...shown.keys()] }
}

test("a push takes back what its Task asked that calls no more, as the machine says, whatever it shows under (#3776)", async () => {
  const { push, tags } = started()
  // Two asked at once may come in either order.
  await push("one:q2", 10, ["q2", "q1"])
  await push("one", 10, ["q1", "q2"])
  await push("two:q9", 10, ["q9", "q8"])
  expect(tags()).toEqual(["one:q2", "one", "two:q9"])
  // The first is answered, and the second stands in front: a third asked
  // then takes back the first's notice alone.
  await push("one:q3", 20, ["q3", "q2"])
  expect(tags()).toEqual(["one:q2", "two:q9", "one:q3"])
  await push("one", 21, ["turn"])
  expect(tags()).toEqual(["two:q9", "one"])
})

test("a device that was away gets several pushes at once, and what was over by the last of them goes (#3776)", async () => {
  const { push, tags } = started()
  await Promise.all([
    push("one", 10, ["q1"]),
    push("one:q2", 20, ["q2", "q1"]),
    push("one", 30, ["turn"]),
  ])
  expect(tags()).toEqual(["one"])
})

test("a push that comes late takes back nothing that began since (#3776)", async () => {
  const { push, tags } = started()
  await push("one:q2", 20, ["q2", "q1"])
  await push("one", 10, ["q1"])
  expect(tags()).toEqual(["one:q2", "one"])
})

test("a push of a machine that does not say what calls shows, and takes back nothing; one that says it takes back what its tag says is over", async () => {
  const { push, tags } = started()
  await push("one:q2")
  await push("one")
  expect(tags()).toEqual(["one:q2", "one"])
  await push("one:q3", 30, ["q3"])
  expect(tags()).toEqual(["one", "one:q3"])
})
