import type { Engine } from "@banda/contract"
import { afterEach, expect, test, vi } from "vitest"
import { browser } from "./browser"
import { device, ELSEWHERE } from "./desktop"

/** The browser's end of the road, as the test sees it reached. */
const tabAct = vi.hoisted(() => ({
  asked: vi.fn(() => () => undefined),
  answer: vi.fn(),
}))

/** A browser's Panes in tabs of their own, as the test sees them. */
const tabPanes = vi.hoisted(() => ({
  open: vi.fn(),
  close: vi.fn(),
  follow: vi.fn(() => () => undefined),
  prepare: vi.fn(),
  ask: vi.fn(),
  asked: vi.fn(() => () => undefined),
}))
vi.mock("./tabs", () => ({ browserPopped: () => tabPanes }))

// A browser's own keeping is IndexedDB, which a test has none of.
vi.mock("./browser", () => ({
  browser: {
    hosts: {
      follow: vi.fn(() => () => undefined),
      engine: () =>
        Promise.reject(new Error("This browser was not let in there.")),
    },
    bytes: (token: string) => `https://arc.example.ts.net/b/${token}`,
  },
  browserAct: () => tabAct,
}))

afterEach(() => vi.unstubAllGlobals())

test("without the desktop each part does nothing, and the settings say why they are not written", async () => {
  vi.stubGlobal("window", {})
  // Panes go to tabs of their own (#4610).
  device.popped.open("p1", 0, 0)
  expect(tabPanes.open).toHaveBeenCalledWith("p1", 0, 0)
  device.popped.follow(() => undefined)
  expect(tabPanes.follow).toHaveBeenCalled()
  expect(() => device.act.answer({ id: 0 })).not.toThrow()
  // The menu opens in the page itself, at the route asked (#4447).
  const routes: string[] = []
  const stop = device.menu.listen((route) => routes.push(route))
  device.menu.open("actions")
  stop?.()
  device.menu.open("themes")
  expect(routes).toEqual(["actions"])
  expect(device.files.exists("/a")).toBeUndefined()
  expect(() => device.quit()).not.toThrow()
  expect(() => device.sidebar.edit()).not.toThrow()
  expect(await device.look.current()).toBeNull()
  expect(device.look.listen(() => undefined)).toBeUndefined()
  expect(() => device.frame.follow(() => undefined)).not.toThrow()
  expect(device.settings.own()).toBe(false)
})

test("the device saves a copy on the desktop and, as a download, in a page of its own, which opens nothing in the system's apps (#4447)", () => {
  vi.stubGlobal("window", {})
  expect(device.has("save_file")).toBe(true)
  expect(device.has("clipboard")).toBe(true)
  expect(device.has("open_outside")).toBe(false)
  vi.stubGlobal("window", { banda: {} })
  expect(device.has("save_file")).toBe(true)
})

test("the Panes in windows of their own come now and as they change, and nothing after the stop", async () => {
  let answer: (ids: string[]) => void = () => undefined
  let tell: (ids: string[]) => void = () => undefined
  const stopped = vi.fn()
  vi.stubGlobal("window", {
    banda: {
      popped: {
        current: () => new Promise<string[]>((done) => (answer = done)),
        listen: (listener: (ids: string[]) => void) => {
          tell = listener
          return stopped
        },
      },
    },
  })
  const taken: string[][] = []
  const stop = device.popped.follow((panes) => taken.push([...panes]))
  answer(["a"])
  await Promise.resolve()
  tell(["a", "b"])
  expect(taken).toEqual([["a"], ["a", "b"]])

  // A first answer that comes after the stop is dropped.
  const late = device.popped.follow((panes) => taken.push([...panes]))
  late?.()
  answer(["c"])
  await Promise.resolve()
  expect(taken).toEqual([["a"], ["a", "b"]])
  stop?.()
  expect(stopped).toHaveBeenCalledTimes(2)
})

test("the hosts come now and as they change, a change before the first answer wins, and without the desktop none is reached", async () => {
  let answer: (hosts: unknown[]) => void = () => undefined
  let tell: (hosts: unknown[]) => void = () => undefined
  vi.stubGlobal("window", {
    banda: {
      hosts: {
        current: () => new Promise((done) => (answer = done)),
        listen: (listener: (hosts: unknown[]) => void) => {
          tell = listener
          return () => undefined
        },
      },
    },
  })
  const taken: unknown[] = []
  device.hosts.follow((hosts) => taken.push(hosts))
  tell(["newer"])
  answer(["older"])
  await Promise.resolve()
  expect(taken).toEqual([["newer"]])

  // A first answer that fails is said, and the changes still come.
  const warned = vi.spyOn(console, "warn").mockImplementation(() => undefined)
  vi.stubGlobal("window", {
    banda: {
      hosts: {
        current: () => Promise.reject(new Error("gone")),
        listen: (listener: (hosts: unknown[]) => void) => {
          tell = listener
          return () => undefined
        },
      },
    },
  })
  device.hosts.follow((hosts) => taken.push(hosts))
  await Promise.resolve()
  expect(warned).toHaveBeenCalledOnce()
  tell(["later"])
  expect(taken.at(-1)).toEqual(["later"])
  warned.mockRestore()

  // With no desktop, as in a browser, the hosts are those its machine
  // handed it (`browser.ts`); the rest of a host's part does nothing.
  vi.stubGlobal("window", {})
  expect(device.hosts.alone).toBe(true)
  const handed = vi.fn()
  device.hosts.follow(handed)()
  expect(browser.hosts.follow).toHaveBeenCalledWith(handed)
  await expect(device.hosts.engine("arc")).rejects.toThrow("not let in")
  await expect(device.hosts.remove("arc")).rejects.toThrow(ELSEWHERE)
  expect(() => device.hosts.start("arc")).not.toThrow()
})

test("the frame comes now and as it changes, and a change told first wins", async () => {
  let tell: (inset: number | null) => void = () => undefined
  vi.stubGlobal("window", {
    banda: {
      frame: {
        current: () => Promise.resolve(78),
        listen: (listener: (inset: number | null) => void) => {
          tell = listener
        },
      },
    },
  })
  const taken: (number | null)[] = []
  device.frame.follow((inset) => taken.push(inset))
  await Promise.resolve()
  tell(0)
  expect(taken).toEqual([78, 0])
  const late: (number | null)[] = []
  device.frame.follow((inset) => late.push(inset))
  tell(null)
  await Promise.resolve()
  expect(late).toEqual([null])
})

test("the desktop names a file's bytes on its own hosts, a page's on the sandbox host, another machine's by its name; a browser at its door", () => {
  vi.stubGlobal("window", { banda: {} })
  expect(device.bytes("f00d", "page", null)).toBe("app://preview/f00d")
  expect(device.bytes("f00d", "file", null)).toBe("app://files/f00d")
  expect(device.bytes("f00d", "media", null)).toBe("app://files/f00d")
  expect(device.bytes("f00d", "file", "arc")).toBe("app://files/arc/f00d")
  vi.stubGlobal("window", {})
  expect(device.bytes("f00d", "file", null)).toBe(
    "https://arc.example.ts.net/b/f00d"
  )
})

test("in a browser the page holds the road on the engine it reached; on the desktop main does, and the engine is not used (P1-7, #4185)", () => {
  const engine = {} as Engine
  const listener = () => undefined
  vi.stubGlobal("window", {})
  device.act.asked(listener, engine)
  device.act.answer({ id: 3 })
  expect(tabAct.asked).toHaveBeenCalledWith(listener, engine)
  expect(tabAct.answer).toHaveBeenCalledWith({ id: 3 })
  const host = { asked: vi.fn(() => () => undefined), answer: vi.fn() }
  vi.stubGlobal("window", { banda: { act: host } })
  device.act.asked(listener, engine)
  device.act.answer({ id: 4 })
  expect(host.asked).toHaveBeenCalledWith(listener)
  expect(host.answer).toHaveBeenCalledWith({ id: 4 })
  expect(tabAct.asked).toHaveBeenCalledOnce()
})
