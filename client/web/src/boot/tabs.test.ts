import type { PoppedAsk } from "@banda/core"
import { expect, onTestFinished, test, vi } from "vitest"
import { BLOCKED, browserPopped, LEFT } from "./tabs"

vi.mock("@banda/ui/components/sonner", () => ({
  toast: { warning: vi.fn() },
}))
const { toast } = await import("@banda/ui/components/sonner")

/** The channel of one door's origin, its tabs' ends in one memory. */
function door() {
  const ends: EventTarget[] = []
  return () => {
    const end = new EventTarget() as EventTarget & BroadcastChannel
    ends.push(end)
    end.postMessage = (data: unknown) => {
      for (const other of ends)
        if (other !== end)
          other.dispatchEvent(new MessageEvent("message", { data }))
    }
    return end
  }
}

/** Once what was started now has run. */
const settled = () => new Promise((done) => setTimeout(done))

/** A tab named `name`, whose `open` makes the tabs `opened` lists; one
 * `stays` the browser does not let its script close. */
function tabOf(name = "", self = "w1", { stays = false, locks = {} } = {}) {
  const kept = new Map([["banda-pane", self]])
  const opened: { url: string; name: string; tab: Window }[] = []
  const on = Object.assign(new EventTarget(), {
    name,
    closed: false,
    location: {
      href: "https://arc.example/#pane/p1",
      pathname: "/",
      search: "",
      replace: vi.fn(),
    },
    navigator: locks,
    sessionStorage: {
      getItem: (key: string) => kept.get(key) ?? null,
      setItem: (key: string, value: string) => kept.set(key, value),
    },
    crypto: { randomUUID: () => "made" },
    setTimeout: (done: () => void, ms: number) => setTimeout(done, ms),
    open: vi.fn((url: string, name: string): Window | null => {
      const tab = {
        closed: false,
        name,
        location: { href: url },
        focus: vi.fn(),
        close: vi.fn(),
      } as unknown as Window
      opened.push({ url, name, tab })
      return tab
    }),
    close: vi.fn(() => {
      on.closed = !stays
    }),
  })
  return { on: on as unknown as Window & typeof on, opened, kept }
}

test("a window opens a Pane in a tab named for it, follows it while it is there, and closes it", () => {
  const channel = door()
  const window = tabOf()
  const panes = browserPopped(window.on, channel())
  const out: ReadonlySet<string>[] = []
  panes.follow((now) => out.push(now))
  panes.open("p1")
  expect(window.opened).toEqual([
    expect.objectContaining({
      url: "https://arc.example/#pane/p1",
      name: "banda-pane:w1:p1",
    }),
  ])
  // Its tab says it is there as it starts.
  const popped = tabOf("banda-pane:w1:p1", "w1")
  browserPopped(popped.on, channel())
  expect(out.at(-1)).toEqual(new Set(["p1"]))
  // Opened again, it comes to the front, not a second tab.
  panes.open("p1")
  expect(window.opened).toHaveLength(1)
  expect(window.opened[0]!.tab.focus).toHaveBeenCalled()
  // The window closes it, and it says it went as it closes.
  panes.close("p1")
  expect(popped.on.close).toHaveBeenCalled()
  popped.on.dispatchEvent(new Event("pagehide"))
  expect(out.at(-1)).toEqual(new Set())
  // A Pane's tab asked to close its own Pane, by Alt+W, closes itself.
  const again = tabOf("banda-pane:w1:p2", "w1")
  browserPopped(again.on, channel()).close("p2")
  expect(again.on.close).toHaveBeenCalled()
})

test("another window's Panes and asks are not its own", async () => {
  const channel = door()
  const mine = browserPopped(tabOf("", "w1").on, channel())
  const out: ReadonlySet<string>[] = []
  mine.follow((now) => out.push(now))
  const asked: PoppedAsk[] = []
  mine.asked((one) => asked.push(one))
  const theirs = browserPopped(tabOf("banda-pane:w2:p9", "w2").on, channel())
  theirs.ask({ run: { action: "pane.zoom" } })
  // An ask goes once it knows its window is there.
  await settled()
  expect(out.at(-1)).toEqual(new Set())
  expect(asked).toEqual([])
  // Its own Pane's ask comes.
  const own = browserPopped(tabOf("banda-pane:w1:p1", "w1").on, channel())
  own.ask({ run: { action: "pane.zoom" } })
  await settled()
  expect(asked).toEqual([{ run: { action: "pane.zoom" } }])
})

test("a tab readied on a key takes the Pane that stands after, and a blocked tab says why", () => {
  const channel = door()
  const window = tabOf()
  const panes = browserPopped(window.on, channel())
  panes.prepare()
  expect(window.opened).toHaveLength(1)
  panes.open("p2")
  expect(window.opened).toHaveLength(1)
  const { tab } = window.opened[0]!
  expect(tab.name).toBe("banda-pane:w1:p2")
  expect(tab.location.href).toBe("https://arc.example/#pane/p2")
  // One readied for a Task whose Pane never stands closes.
  const release = panes.prepare()
  const readied = window.opened[1]!.tab
  release()
  expect(readied.close).toHaveBeenCalled()
  release()
  expect(readied.close).toHaveBeenCalledTimes(1)

  window.on.open.mockReturnValueOnce(null)
  panes.open("p3")
  expect(toast.warning).toHaveBeenCalledWith(BLOCKED.title, {
    id: BLOCKED.title,
    description: BLOCKED.description,
  })
})

test("a Pane's tab the browser restored, which its script cannot close, says it went and becomes a window", () => {
  const channel = door()
  const panes = browserPopped(tabOf("", "w1").on, channel())
  const out: ReadonlySet<string>[] = []
  panes.follow((now) => out.push(now))
  const restored = tabOf("banda-pane:w1:p1", "w1", { stays: true })
  browserPopped(restored.on, channel())
  expect(out.at(-1)).toEqual(new Set(["p1"]))
  panes.close("p1")
  expect(out.at(-1)).toEqual(new Set())
  expect(restored.on.name).toBe("")
  expect(restored.on.location.replace).toHaveBeenCalledWith("/")
})

test("a window duplicated, which copies its name, takes a new one and follows only its own tabs", async () => {
  const channel = door()
  const held = new Set<string>()
  const locks = {
    locks: {
      request: (
        name: string,
        _: object,
        granted: (lock: object | null) => unknown
      ) => {
        const free = !held.has(name)
        held.add(name)
        return Promise.resolve(granted(free ? {} : null))
      },
    },
  }
  browserPopped(tabOf("", "w1", { locks }).on, channel())
  const copy = tabOf("", "w1", { locks })
  const panes = browserPopped(copy.on, channel())
  const out: ReadonlySet<string>[] = []
  panes.follow((now) => out.push(now))
  await settled()
  expect(copy.kept.get("banda-pane")).toBe("made")
  // The first window's Pane is not the copy's.
  browserPopped(tabOf("banda-pane:w1:p1", "w1").on, channel())
  expect(out.at(-1)).toEqual(new Set())
  panes.open("p2")
  expect(copy.opened[0]!.name).toBe("banda-pane:made:p2")
})

test("a Pane's tab asks its window nothing once it went, however it went, and offers to become a window of its own", async () => {
  vi.useFakeTimers()
  onTestFinished(() => void vi.useRealTimers())
  const channel = door()
  const held = new Set<string>()
  const locks = {
    locks: {
      request: (
        name: string,
        _: object,
        granted: (lock: object | null) => unknown
      ) => {
        const free = !held.has(name)
        held.add(name)
        return Promise.resolve(granted(free ? {} : null))
      },
      query: () =>
        Promise.resolve({ held: [...held].map((name) => ({ name })) }),
    },
  }
  const panes = browserPopped(tabOf("", "w1", { locks }).on, channel())
  const asked: PoppedAsk[] = []
  panes.asked((one) => asked.push(one))
  const popped = tabOf("banda-pane:w1:p1", "w1", { locks })
  const pane = browserPopped(popped.on, channel())
  const zoom: PoppedAsk = { run: { action: "pane.zoom" } }
  const after = (ms = 0) => vi.advanceTimersByTimeAsync(ms)

  pane.ask(zoom)
  await after()
  expect(asked).toEqual([zoom])

  // A window that reloads claims its name again a moment later: the
  // asks wait for it, and go in the order they were made.
  held.delete("banda-pane:w1")
  pane.ask(zoom)
  pane.ask({ run: { action: "pane.close" } })
  await after(1200)
  expect(asked).toHaveLength(1)
  held.add("banda-pane:w1")
  await after(500)
  expect(asked).toEqual([zoom, zoom, { run: { action: "pane.close" } }])

  // Its window went, closed or crashed: its lock stays free, and after a
  // while the tab says so.
  held.delete("banda-pane:w1")
  pane.ask(zoom)
  await after(2000)
  expect(toast.warning).not.toHaveBeenCalledWith(LEFT.title, expect.anything())
  await after(1500)
  expect(asked).toHaveLength(3)
  expect(toast.warning).toHaveBeenLastCalledWith(LEFT.title, {
    id: LEFT.title,
    action: { label: LEFT.action, onClick: expect.any(Function) },
  })
  const shown = vi.mocked(toast.warning).mock.lastCall?.[1]
  const action = shown?.action as unknown as { onClick: () => void }
  // One more ask, behind the one that gave up, does not wait again.
  vi.mocked(toast.warning).mockClear()
  pane.ask(zoom)
  await after()
  expect(toast.warning).toHaveBeenCalledTimes(1)
  action.onClick()
  // A window of a name of its own, not the one that went.
  expect(popped.kept.get("banda-pane")).toBe("made")
  expect(popped.on.name).toBe("")
  expect(popped.on.location.replace).toHaveBeenCalledWith("/")
})
