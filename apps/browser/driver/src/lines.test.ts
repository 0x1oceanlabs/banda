import { PassThrough } from "node:stream"
import { setTimeout as sleep } from "node:timers/promises"
import { expect, test } from "vitest"
import type { Calls, Kept, Said } from "./browsers"
import { serve } from "./lines"
import { noTab, Refusal } from "./refusal"

/** The driver's lines over `calls`: what is written to it, and each line
 * it answered so far. */
function lines(calls: Partial<Calls>) {
  const input = new PassThrough()
  const output = new PassThrough()
  const answers: unknown[] = []
  const said: string[] = []
  let closed = 0
  output.setEncoding("utf8")
  let rest = ""
  output.on("data", (chunk: string) => {
    const parts = (rest + chunk).split("\n")
    rest = parts.pop()!
    for (const line of parts) answers.push(JSON.parse(line))
  })
  let say: Said = () => {}
  let changed = () => {}
  let keeper: (line: Kept) => void = () => {}
  const served = serve(
    input,
    output,
    {
      call: async () => null,
      close: async () => void closed++,
      hears: (heard) => void (say = heard),
      follows: (heard) => void (changed = heard),
      keeps: (heard) => void (keeper = heard),
      ...calls,
    },
    (message) => said.push(message)
  )
  return {
    send: (...requests: unknown[]) => {
      for (const request of requests)
        input.write(
          `${typeof request === "string" ? request : JSON.stringify(request)}\n`
        )
    },
    end: () => {
      input.end()
      return served
    },
    tell: (...told: Parameters<Said>) => say(...told),
    changed: () => changed(),
    kept: (line: Kept) => keeper(line),
    answers,
    said,
    closed: () => closed,
  }
}

test("a request is answered by its id: ok with what the call gave, or refused by its code", async () => {
  const driver = lines({
    call: async (method, params) => {
      if (method === "where") return { url: "https://a.test/", ...params }
      if (method === "close") return undefined
      if (method === "snapshot") throw noTab(9)
      if (method === "act") throw new Refusal({ message: "e2 is not there." })
      throw new TypeError("a bug")
    },
  })
  driver.send(
    { id: 1, method: "where", params: { tab: 3 } },
    { id: 2, method: "close", params: { tab: 3 } },
    { id: 3, method: "snapshot", params: { tab: 9 } },
    { id: 4, method: "act", params: {} },
    { id: 5, method: "open" }
  )
  await driver.end()
  expect(driver.answers).toEqual([
    { id: 1, ok: { url: "https://a.test/", tab: 3 } },
    { id: 2, ok: null },
    {
      id: 3,
      refused: {
        code: "not_found",
        message: "There is no tab 9: browser_tabs lists them.",
      },
    },
    // A refusal that names no code is a conflict.
    { id: 4, refused: { code: "conflict", message: "e2 is not there." } },
    // What is no refusal is the driver's own fault.
    { id: 5, refused: { code: "internal", message: "a bug" } },
  ])
})

test("a cancel ends the call its id names, and one that is done or unknown ends nothing (#2023)", async () => {
  const cuts = new Map<number, AbortSignal | undefined>()
  const driver = lines({
    call: (method, params, cut) => {
      const id = params.n as number
      cuts.set(id, cut)
      if (method === "done") return Promise.resolve("done")
      return new Promise((_, refuse) =>
        cut?.addEventListener("abort", () => refuse(cut.reason), {
          once: true,
        })
      )
    },
  })
  driver.send(
    { id: 1, method: "act", params: { n: 1 } },
    { id: 2, method: "act", params: { n: 2 } },
    { id: 3, method: "done", params: { n: 3 } }
  )
  await sleep(10)
  driver.send({ cancel: 1 }, { cancel: 3 }, { cancel: 99 })
  await sleep(10)
  expect([1, 2, 3].map((n) => cuts.get(n)?.aborted)).toEqual([
    true,
    false,
    false,
  ])
  // Its answer is said all the same: the engine lets it go.
  expect(driver.answers).toEqual([
    { id: 3, ok: "done" },
    {
      id: 1,
      refused: {
        code: "conflict",
        message: "Banda gave up on this call, and it ended.",
      },
    },
  ])
  expect(driver.said).toEqual([])
  driver.send({ cancel: 2 })
  await driver.end()
})

test("what is no request is skipped and said; one with an id and no method is invalid", async () => {
  const called: string[] = []
  const driver = lines({
    call: async (method) => {
      called.push(method)
      return null
    },
  })
  driver.send(
    "not json",
    "[1, 2]",
    { method: "open", params: {} },
    "",
    { id: 4 },
    { id: 5, method: "open", params: [1] },
    { id: 6, method: "tabs", params: { profile: "/p" } }
  )
  await driver.end()
  expect(driver.said).toHaveLength(3)
  expect(driver.said[0]).toContain("not json")
  expect(called).toEqual(["tabs"])
  expect(driver.answers).toEqual([
    {
      id: 4,
      refused: {
        code: "invalid",
        message: 'A request is {"id", "method", "params"}.',
      },
    },
    {
      id: 5,
      refused: {
        code: "invalid",
        message: 'A request is {"id", "method", "params"}.',
      },
    },
    { id: 6, ok: null },
  ])
})

test("requests run side by side, and each is answered as it is done", async () => {
  const driver = lines({
    call: async (method) => {
      if (method === "wait_for") await sleep(50)
      return method
    },
  })
  driver.send(
    { id: 1, method: "wait_for", params: { tab: 1 } },
    { id: 2, method: "where", params: { tab: 2 } }
  )
  await sleep(10)
  expect(driver.answers).toEqual([{ id: 2, ok: "where" }])
  await sleep(80)
  expect(driver.answers).toHaveLength(2)
  await driver.end()
})

test("the input closing closes every Chromium, and only then is it over", async () => {
  const driver = lines({})
  driver.send({ id: 1, method: "where", params: {} })
  await sleep(10)
  expect(driver.closed()).toBe(0)
  await driver.end()
  expect(driver.closed()).toBe(1)
})

test("what a watch is told is a line with no id, by the watch's own", async () => {
  const driver = lines({})
  driver.send({ id: 1, method: "watch", params: { tab: 3, watch: 7 } })
  await sleep(10)
  driver.tell(7, { kind: "page", url: "https://a.test/", title: "A" })
  driver.tell(7, { kind: "ended", why: "closed" })
  await driver.end()
  expect(driver.answers).toEqual([
    { id: 1, ok: null },
    { watch: 7, event: { kind: "page", url: "https://a.test/", title: "A" } },
    { watch: 7, event: { kind: "ended", why: "closed" } },
  ])
})

test("that something of its tabs changed is a line of its own, which names no watch; so is each tab that opened or closed (#2023)", async () => {
  const driver = lines({})
  driver.changed()
  driver.kept({ opened: 7, project: "p" })
  driver.kept({ closed: 7 })
  await driver.end()
  expect(driver.answers).toEqual([
    { changed: "tabs" },
    { opened: 7, project: "p" },
    { closed: 7 },
  ])
})
