import type { ProjectId } from "@banda/contract"
import type { WindowApi } from "@banda/ui/module"
import type { PaneState } from "@banda/ui/pane"
import { expect, test, vi } from "vitest"
import { hold, type Holder, type Opening } from "./pages"
import {
  forgetWaits,
  hearBeside,
  openFromExtension,
  watchBeside,
  watchedBeside,
} from "./placing"
import { type BrowserArgs, machineTab } from "./tabs"
import { followThreads } from "./threads"

const project = "01a28a05-0000-7000-8000-000000000001" as ProjectId

/** A window with no Thread shown, whose Panes opened are `opened`. */
const windowOf = (opened: PaneState[]) =>
  ({
    beside: () => null,
    items: { get: () => ({}) },
    open: (pane: PaneState) => void opened.push(pane),
  }) as unknown as WindowApi

test("two tabs a Task opened at once open one Pane beside it, which watches both and shows the last (#4292)", () => {
  const opened: PaneState[] = []
  const tabs = [{ tab: 100001, url: "https://a.test/" }, { tab: 100002 }]
  watchBeside(windowOf(opened), { project, thread: "t1", tabs }, false)
  expect(opened).toHaveLength(1)
  const args = opened[0]!.args as BrowserArgs
  expect(args.tabs).toMatchObject([
    { machine: 100001, url: "https://a.test/" },
    { machine: 100002 },
  ])
  expect(args.shown).toBe(1)
})

/** A window that shows the Thread `t1` of the Agent `a1`, with `right` in
 * the column right of its Pane and `left` in the one left of it. */
const showingOf = (
  opened: PaneState[],
  right: PaneState[] | null,
  left: PaneState[] | null = right ? [] : null
) =>
  ({
    beside: (agent: string) =>
      agent === "a1" ? { project, left, right } : null,
    items: { get: () => ({ [project]: [{ id: "t1", agent: "a1" }] }) },
    open: (pane: PaneState) => void opened.push(pane),
  }) as unknown as WindowApi

/** The browser Pane of `project` that holds `args`, as `hold` keeps it,
 * whose tabs watched are `watched`. */
const holderOf = (args: BrowserArgs, watched: number[] = []) =>
  ({
    project,
    watch: (tab: number) => void watched.push(tab),
    args: () => args,
  }) as unknown as Holder

/** A browser Pane of `project` that shows the machine's tab `machine`,
 * as `hold` keeps it by its tab `id`, and the state the window keeps of it. */
function browser(id: string, machine: number, watched: number[] = []) {
  const args = { tabs: [machineTab(id, machine)], shown: 0 }
  const holder = holderOf(args, watched)
  const pane = { kind: "browser.browser", args } as PaneState
  return { holder, pane }
}

test("the browser Pane there takes them all, and shows the last last, a tab another Pane shows too (#4363)", () => {
  const watched: number[] = []
  const { holder } = browser("m1", 100001, watched)
  const other = browser("m9", 100009).holder
  const release = [hold(["m9"], other), hold(["m1"], holder)]
  const opened: PaneState[] = []
  const tabs = [100009, 100002, 100003, 100001].map((tab) => ({ tab }))
  try {
    watchBeside(windowOf(opened), { project, thread: "t1", tabs }, false)
  } finally {
    for (const each of release) each()
  }
  expect(opened).toEqual([])
  expect(watched).toEqual([100009, 100002, 100003, 100001])
})

test("the Pane beside the Thread is the one: Watching there, Watch where another Pane shows the tab (#4363)", () => {
  const watched: number[] = []
  const beside = browser("m1", 100001, watched)
  const elsewhere = browser("m9", 100009)
  // The other Pane is the one the Person was in last.
  const release = [hold(["m1"], beside.holder), hold(["m9"], elsewhere.holder)]
  const opened: PaneState[] = []
  const window = showingOf(opened, [beside.pane])
  try {
    expect(watchedBeside(window, "a1", project, 100001)).toBe(true)
    expect(watchedBeside(window, "a1", project, 100009)).toBe(false)
    watchBeside(
      window,
      { project, thread: "t1", tabs: [{ tab: 100001 }] },
      false
    )
    watchBeside(
      window,
      { project, thread: "t1", tabs: [{ tab: 100009 }] },
      false
    )
  } finally {
    for (const each of release) each()
  }
  expect(opened).toEqual([])
  // The one it shows it shows again; the other comes into it.
  expect(watched).toEqual([100001, 100009])
})

test("a Thread no workspace shows takes the browser the Person was in last, and one the window lists not yet has none beside it (#4363)", () => {
  const watched: number[] = []
  const front = browser("m9", 100009, watched)
  const release = hold(["m9"], front.holder)
  const opened: PaneState[] = []
  const window = showingOf(opened, null)
  try {
    expect(watchedBeside(window, "a1", project, 100009)).toBe(true)
    expect(watchedBeside(window, undefined, project, 100009)).toBe(false)
    watchBeside(
      window,
      { project, thread: "t1", tabs: [{ tab: 100002 }] },
      false
    )
  } finally {
    release()
  }
  expect(opened).toEqual([])
  expect(watched).toEqual([100002])
})

test("with no browser right of the Thread's Pane, a new one opens there, not the one the Person was in last (#4363)", () => {
  const elsewhere = browser("m9", 100009)
  const release = hold(["m9"], elsewhere.holder)
  const opened: PaneState[] = []
  const window = showingOf(opened, [])
  try {
    expect(watchedBeside(window, "a1", project, 100009)).toBe(false)
    watchBeside(
      window,
      { project, thread: "t1", tabs: [{ tab: 100009 }] },
      false
    )
  } finally {
    release()
  }
  expect(opened).toHaveLength(1)
  expect((opened[0]!.args as BrowserArgs).tabs).toMatchObject([
    { machine: 100009 },
  ])
})

test("a browser left of the Thread's Pane that shows the tab is beside it too: Watching, and the tab stays there; one it shows not goes right (#4363)", () => {
  const leftWatched: number[] = []
  const rightWatched: number[] = []
  const left = browser("m9", 100009, leftWatched)
  const right = browser("m1", 100001, rightWatched)
  const release = [hold(["m1"], right.holder), hold(["m9"], left.holder)]
  const opened: PaneState[] = []
  const window = showingOf(opened, [right.pane], [left.pane])
  try {
    expect(watchedBeside(window, "a1", project, 100009)).toBe(true)
    expect(watchedBeside(window, "a1", project, 100001)).toBe(true)
    expect(watchedBeside(window, "a1", project, 100002)).toBe(false)
    watchBeside(
      window,
      { project, thread: "t1", tabs: [{ tab: 100009 }] },
      false
    )
    watchBeside(
      window,
      { project, thread: "t1", tabs: [{ tab: 100002 }] },
      false
    )
  } finally {
    for (const each of release) each()
  }
  expect(opened).toEqual([])
  expect(leftWatched).toEqual([100009])
  expect(rightWatched).toEqual([100002])
})

/** A window that shows the Thread of `agent`, `${agent}'s`, with no
 * browser beside it, whose Panes opened are `opened`. */
const besideNoneOf = (opened: PaneState[], agent: string) =>
  ({
    beside: (asked: string) =>
      asked === agent ? { project, left: [], right: [] } : null,
    items: { get: () => ({ [project]: [{ id: `${agent}'s`, agent }] }) },
    open: (pane: PaneState) => void opened.push(pane),
  }) as unknown as WindowApi

test("a tab that comes while the Pane opened for its Thread is not drawn yet goes into it as it is, not into a second one (#4294)", () => {
  const opened: PaneState[] = []
  const window = besideNoneOf(opened, "a4294")
  const thread = "a4294's"
  watchBeside(window, { project, thread, tabs: [{ tab: 100011 }] }, false)
  watchBeside(window, { project, thread, tabs: [{ tab: 100012 }] }, false)
  expect(opened).toHaveLength(1)
  // The window draws it: its Pane holds its first tab.
  const args = opened[0]!.args as BrowserArgs
  const watched: number[] = []
  hold([args.tabs[0]!.id], holderOf(args, watched))()
  expect(watched).toEqual([100012])
})

test("tabs that waited ten seconds for a Pane the window drew not are placed again, in one new Pane (#4294)", () => {
  vi.useFakeTimers()
  try {
    const opened: PaneState[] = []
    const window = besideNoneOf(opened, "a4294b")
    const thread = "a4294b's"
    for (const tab of [100021, 100022, 100023])
      watchBeside(window, { project, thread, tabs: [{ tab }] }, false)
    expect(opened).toHaveLength(1)
    vi.advanceTimersByTime(10_000)
    expect(opened).toHaveLength(2)
    const args = opened[1]!.args as BrowserArgs
    expect(args.tabs).toMatchObject([{ machine: 100022 }])
    const watched: number[] = []
    hold([args.tabs[0]!.id], holderOf(args, watched))()
    expect(watched).toEqual([100023])
  } finally {
    vi.useRealTimers()
  }
})

test("two tabs an extension opens at once open one Pane, and each keeps the ID the extension was told (#4554)", () => {
  const opened: PaneState[] = []
  const window = windowOf(opened)
  const first = openFromExtension(window, "https://a.test/")
  const second = openFromExtension(window, "https://b.test/")
  expect(opened).toHaveLength(1)
  const args = opened[0]!.args as BrowserArgs
  expect(args.tabs[0]!.id).toBe(first)
  // The window draws it: its Pane holds its first tab.
  const asked: [string, Opening | undefined][] = []
  const holder = {
    ...holderOf(args),
    open: (url: string, how?: Opening) => {
      asked.push([url, how])
      return how?.id ?? ""
    },
  }
  hold([first], holder)()
  expect(asked).toEqual([["https://b.test/", { id: second }]])
})

test("an Agent's tabs with its Thread not shown wait for the one Pane they opened, in their window alone (#4584)", () => {
  const opened: PaneState[] = []
  const elsewhere: PaneState[] = []
  const window = showingOf(opened, null)
  const other = showingOf(elsewhere, null)
  const thread = "t1"
  watchBeside(window, { project, thread, tabs: [{ tab: 100031 }] }, false)
  watchBeside(window, { project, thread, tabs: [{ tab: 100032 }] }, false)
  // Another window's Pane, never drawn, holds none of this one's tabs.
  watchBeside(other, { project, thread, tabs: [{ tab: 100033 }] }, false)
  try {
    expect(opened).toHaveLength(1)
    expect(elsewhere).toHaveLength(1)
    const args = opened[0]!.args as BrowserArgs
    const watched: number[] = []
    hold([args.tabs[0]!.id], holderOf(args, watched))()
    expect(watched).toEqual([100032])
  } finally {
    forgetWaits(window)
    forgetWaits(other)
  }
})

test("a Pane the window never draws is opened again once, never every ten seconds, and the module's stop ends every wait (#4584)", () => {
  vi.useFakeTimers()
  try {
    const opened: PaneState[] = []
    const window = besideNoneOf(opened, "a4584")
    const thread = "a4584's"
    for (const tab of [100041, 100042])
      watchBeside(window, { project, thread, tabs: [{ tab }] }, false)
    expect(opened).toHaveLength(1)
    vi.advanceTimersByTime(10_000)
    expect(opened).toHaveLength(2)
    // A tab new to that second wait is placed again once, as the first.
    watchBeside(window, { project, thread, tabs: [{ tab: 100045 }] }, false)
    vi.advanceTimersByTime(10_000)
    expect(opened).toHaveLength(3)
    vi.advanceTimersByTime(60_000)
    expect(opened).toHaveLength(3)
    // A wait the module's stop finds opens nothing after it.
    for (const tab of [100043, 100044])
      watchBeside(window, { project, thread, tabs: [{ tab }] }, false)
    expect(opened).toHaveLength(4)
    forgetWaits(window)
    vi.advanceTimersByTime(60_000)
    expect(opened).toHaveLength(4)
  } finally {
    vi.useRealTimers()
  }
})

test("the docked tab hears the window come after it, its Tiling and its lists: a Pane moved with the focus where it was, a Thread listed after a reload (#4369, #4587)", () => {
  /** Listeners kept, as a store keeps them. */
  const kept = () => {
    const heard = new Set<() => void>()
    return {
      heard,
      get: () => ({}),
      subscribe: (listener: () => void) => {
        heard.add(listener)
        return () => void heard.delete(listener)
      },
    }
  }
  const windowOf = () => {
    const tiled = kept()
    const items = kept()
    return { tiled, items, api: { tiled, items } as unknown as WindowApi }
  }
  const tell = (store: { heard: Set<() => void> }) => {
    for (const hear of [...store.heard]) hear()
  }
  const first = windowOf()
  let told = 0
  // The docked tab begins before the module's start sets the window.
  const stop = hearBeside(() => told++)
  expect(told).toBe(0)
  const unfollow = followThreads(first.api)
  expect(told).toBe(1)
  tell(first.tiled)
  expect(told).toBe(2)
  tell(first.items)
  expect(told).toBe(3)
  // The module stops: the docked tab hears it, and the window's Tiling is let go.
  unfollow()
  expect(told).toBe(4)
  expect(first.tiled.heard.size).toBe(0)
  // It starts again on another window: the docked tab hears that one's Tiling.
  const second = windowOf()
  const unfollowAgain = followThreads(second.api)
  expect(told).toBe(5)
  tell(second.tiled)
  expect(told).toBe(6)
  stop()
  tell(second.tiled)
  tell(second.items)
  expect(told).toBe(6)
  unfollowAgain()
})
