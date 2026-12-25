import type { PersonId, ProjectId } from "@banda/contract"
import type { Listed, Lists } from "@banda/ui/pane"
import { emptyIn, type HostState, shownOf } from "@banda/core"
import { afterEach, expect, test, vi } from "vitest"
import { turnsOn } from "./battery"
import { wokeTold } from "./woke"
import {
  dropHost,
  followCalls,
  itemsOf,
  keptLists,
  listedIn,
  markAway,
  newStores,
  takeLists,
  threadlessIn,
  workingHere,
  workingIn,
} from "./stores"

afterEach(() => {
  vi.useRealTimers()
})

const thread = (id: string, more: Partial<Listed> = {}): Listed => ({
  id,
  title: id,
  mark: "idle",
  changed: 0,
  pane: { kind: "agents.task", args: { thread: id } },
  ...more,
})

const p = "p" as ProjectId
const q = "q" as ProjectId

test("lists said again keep each Listed, and each list, that did not change", () => {
  const was: Lists = { [p]: [thread("a"), thread("b")], [q]: [thread("c")] }
  // A Watch says its whole list again, each thing a new object.
  const again: Lists = {
    [p]: [thread("a"), thread("b")],
    [q]: [thread("c")],
  }
  expect(keptLists(was, again)).toBe(was)

  const changed = keptLists(was, {
    [p]: [thread("a"), thread("b", { mark: "working" })],
    [q]: [thread("c")],
  })
  expect(changed).not.toBe(was)
  expect(changed[p][0]).toBe(was[p][0])
  expect(changed[p][1]).not.toBe(was[p][1])
  expect(changed[p][1].mark).toBe("working")
  expect(changed[q]).toBe(was[q])

  // In a new order, each keeps its object, and the list is new.
  const turned = keptLists(was, { [p]: [thread("b"), thread("a")], [q]: [] })
  expect(turned[p]).toEqual([was[p][1], was[p][0]])
  expect(turned[p][0]).toBe(was[p][1])
  expect(turned[q]).toEqual([])

  // A Project that leaves, and one that comes.
  expect(keptLists(was, { [p]: [thread("a"), thread("b")] })).toEqual({
    [p]: was[p],
  })
  expect(keptLists({}, was)).toEqual(was)
})

test("a nested change, as an answer or a Later, is a change", () => {
  const was: Lists = { [p]: [thread("a", { later: { at: 1, until: 5 } })] }
  const now = keptLists(was, {
    [p]: [thread("a", { later: { at: 1, until: 9 } })],
  })
  expect(now[p][0]).not.toBe(was[p][0])
  expect(keptLists(was, { [p]: [thread("a")] })[p][0].later).toBeUndefined()
})

test("the items tell their readers only when what is listed changed", () => {
  const stores = newStores(0)
  const heard = vi.fn()
  stores.items.subscribe(heard)
  takeLists(stores, { [p]: [thread("a")] })
  takeLists(stores, { [p]: [thread("a")] })
  expect(heard).toHaveBeenCalledTimes(1)
  takeLists(stores, { [p]: [thread("a", { title: "A" })] })
  expect(heard).toHaveBeenCalledTimes(2)
})

test("the calls follow the lists, and a Later that wakes by its time", () => {
  vi.useFakeTimers({ now: 1_000 })
  const stores = newStores(1_000)
  const stop = followCalls(stores)
  expect(stores.calls.get().list).toEqual([])

  takeLists(stores, {
    [p]: [
      thread("a", { mark: "asking" }),
      thread("b", { mark: "done", later: { at: 0, until: 2_000 } }),
    ],
  })
  expect(stores.calls.get().list.map((call) => call.about)).toEqual(["a"])
  const before = stores.calls.get()

  // The clock moves only as the Later wakes.
  vi.advanceTimersByTime(500)
  expect(stores.calls.get()).toBe(before)
  vi.advanceTimersByTime(600)
  expect(stores.calls.get().now).toBeGreaterThanOrEqual(2_000)
  expect(stores.calls.get().list.map((call) => call.about)).toEqual(["a", "b"])

  stop()
  takeLists(stores, { [p]: [] })
  expect(stores.calls.get().list).toHaveLength(2)
})

test("the calls are told of after each change of the items, one that calls none too", () => {
  // The Tiling listens to the calls alone (`Shows`), for both.
  const stores = newStores(0)
  const stop = followCalls(stores)
  const heard = vi.fn()
  stores.calls.subscribe(heard)
  takeLists(stores, { [p]: [thread("a")] })
  takeLists(stores, { [p]: [thread("a", { title: "A" })] })
  expect(stores.calls.get().list).toEqual([])
  expect(heard).toHaveBeenCalledTimes(2)
  stop()
})

test("what watches the lists hears them change, and a Later wake, not a mark", () => {
  vi.useFakeTimers({ now: 1_000 })
  const stores = newStores(1_000)
  const stop = followCalls(stores)
  const heard = vi.fn()
  const unwatch = itemsOf(stores).subscribe(heard)

  takeLists(stores, {
    [p]: [thread("a", { mark: "done", later: { at: 0, until: 1_500 } })],
  })
  expect(heard).toHaveBeenCalledTimes(1)
  vi.advanceTimersByTime(600)
  expect(heard).toHaveBeenCalledTimes(2)

  unwatch()
  stop()
  takeLists(stores, { [p]: [] })
  expect(heard).toHaveBeenCalledTimes(2)
})

test("what the bar reads of the lists: who works, and a Pane's own", () => {
  const lists: Lists = {
    [p]: [thread("a", { mark: "working" }), thread("b", { mark: "asking" })],
    [q]: [thread("c", { mark: "working" }), thread("d", { mark: "done" })],
  }
  expect(workingIn(lists)).toBe(2)
  // One that asks while its sub-agents or its Crew work on still works.
  const asks = (more: Partial<Listed>) => ({
    [p]: [thread("e", { mark: "asking", ...more })],
  })
  expect(workingIn(asks({ subagents: { working: 1, failed: 0 } }))).toBe(1)
  expect(
    workingIn(asks({ crew: { title: "audit", phase: "Fix", done: 1, of: 3 } }))
  ).toBe(1)
  expect(workingIn(asks({ subagents: { working: 0, failed: 1 } }))).toBe(0)

  const shows = (pane: { args?: unknown }) =>
    (pane.args as { thread?: string } | undefined)?.thread ?? null
  const pane = { kind: "agents.task", args: { thread: "c" } }
  expect(listedIn(lists, { project: q, pane }, shows)).toBe(lists[q][0])
  expect(listedIn(lists, { project: p, pane }, shows)).toBeUndefined()
  expect(
    listedIn(lists, { project: q, pane: { kind: "terminal", args: {} } }, shows)
  ).toBeUndefined()
})

const r = "r" as ProjectId

test("each host's lists are kept apart, and the items hold them all, this machine's first", () => {
  const stores = newStores(0)
  const heard = vi.fn()
  stores.items.subscribe(heard)
  takeLists(stores, { [p]: [thread("a", { mark: "working" })] })
  takeLists(stores, { [r]: [thread("b", { mark: "working" })] }, "arc")
  expect(heard).toHaveBeenCalledTimes(2)
  expect(Object.keys(stores.items.get())).toEqual([p, r])

  // A host's new list leaves the other's as it was, each Listed kept.
  const before = stores.items.get()[p]
  takeLists(stores, { [r]: [thread("b", { mark: "done" })] }, "arc")
  expect(heard).toHaveBeenCalledTimes(3)
  expect(stores.items.get()[p]).toBe(before)
  takeLists(stores, { [p]: [thread("a", { mark: "working" })] })
  expect(heard).toHaveBeenCalledTimes(3)

  // Only this machine's Agents are what Quit and a restart stop.
  expect(workingIn(stores.items.get())).toBe(1)
  takeLists(stores, { [r]: [thread("b", { mark: "working" })] }, "arc")
  expect(workingIn(stores.items.get())).toBe(2)
  expect(workingHere(stores)).toBe(1)

  // A Project two hosts list is this machine's.
  takeLists(stores, { [p]: [thread("c")], [r]: [thread("b")] }, "devbox")
  expect(stores.items.get()[p]?.map((one) => one.id)).toEqual(["a"])

  // A host let go of leaves the rest, and tells once.
  dropHost(stores, "devbox")
  heard.mockClear()
  dropHost(stores, "arc")
  expect(heard).toHaveBeenCalledTimes(1)
  expect(Object.keys(stores.items.get())).toEqual([p])
  dropHost(stores, "arc")
  expect(heard).toHaveBeenCalledTimes(1)
})

test("a host stopped there keeps its lists, as one away does: only a host the Window shows no rows of is let go of (#989)", () => {
  const stores = newStores(0)
  takeLists(stores, { [p]: [thread("a")] })
  takeLists(stores, { [r]: [thread("b", { mark: "done" })] }, "arc")
  const arc = { name: "arc", ssh: "arc" }
  const live: HostState = {
    ...arc,
    state: "live",
    build: null,
    version: null,
    own: { build: null, version: null },
  }
  // What the Window's Watches do as the hosts change (`Elsewhere`).
  const told = (...states: HostState[]) => {
    let shown = shownOf(undefined, live, 0)
    for (const [at, state] of states.entries())
      shown = shownOf(shown, state, at + 1)
    for (const name of emptyIn([shown])) dropHost(stores, name)
  }
  told({ ...arc, state: "stopped" })
  told({ ...arc, state: "away", why: "ssh ended" })
  told({ ...arc, state: "stopped" }, { ...arc, state: "connecting" })
  expect(stores.items.get()[r]?.map((one) => [one.id, one.mark])).toEqual([
    ["b", "done"],
  ])
  told({ ...arc, state: "refused", why: "another protocol" })
  expect(stores.items.get()[r]).toBeUndefined()
  expect(Object.keys(stores.items.get())).toEqual([p])
})

test("a host out of reach stands marked away, where it was, until its Watches list again; its Agents at work sleep on the bar's Mark (ADR 0098, decision 18)", () => {
  const stores = newStores(0)
  const stop = followCalls(stores)
  takeLists(stores, { [p]: [thread("a", { mark: "working" })] })
  takeLists(stores, { [r]: [thread("b", { mark: "working" })] }, "arc")
  const heard = vi.fn()
  stores.items.subscribe(heard)
  const marks = () =>
    Object.values(stores.items.get())
      .flat()
      .map((one) => [one.id, one.away ?? false])
  // This machine and a host with no list yet have nothing to mark.
  markAway(stores, ["this", "devbox"])
  expect(heard).not.toHaveBeenCalled()
  markAway(stores, ["arc"])
  expect(heard).toHaveBeenCalledTimes(1)
  expect(marks()).toEqual([
    ["a", false],
    ["b", true],
  ])
  expect(stores.calls.get().attention.mark).toBe("offline")
  // Still away, it is marked once; back, the mark stays until it lists.
  markAway(stores, ["arc"])
  markAway(stores, [])
  expect(heard).toHaveBeenCalledTimes(1)
  takeLists(stores, { [r]: [thread("b", { mark: "done" })] }, "arc")
  expect(marks()).toEqual([
    ["a", false],
    ["b", false],
  ])
  expect(stores.calls.get().attention.mark).toBe("done")
  // Away again, and let go of: nothing of it stays.
  markAway(stores, ["arc"])
  dropHost(stores, "arc")
  expect(stores.away.size).toBe(0)
  stop()
})

test("the bar's Mark is every host's lists' loudest, and their turns in all, put away left out", () => {
  const stores = newStores(0)
  const stop = followCalls(stores)
  takeLists(stores, { [p]: [thread("a", { mark: "done" })] })
  takeLists(
    stores,
    {
      [q]: [
        thread("b", { mark: "asking" }),
        thread("c", { mark: "failed", archived: true }),
      ],
    },
    "arc"
  )
  expect(stores.calls.get().attention).toEqual({ mark: "asking", waiting: 2 })
  // This machine's quiet leaves the host's call.
  takeLists(stores, { [p]: [thread("a")] })
  expect(stores.calls.get().attention).toEqual({ mark: "asking", waiting: 1 })
  dropHost(stores, "arc")
  expect(stores.calls.get().attention).toEqual({ mark: "rest", waiting: 0 })
  stop()
})

test("a Project with no Thread but archived ones at rest counts as having none", () => {
  const archived = thread("gone", { archived: true })
  const r = "r" as ProjectId
  const s = "s" as ProjectId
  expect(
    threadlessIn({
      [p]: [archived],
      [q]: [archived, thread("kept")],
      [r]: [],
      [s]: [thread("works", { archived: true, mark: "working" })],
    })
  ).toEqual([p, r])
})

test("a host's Listed is marked as that host's, its Pane and its answers naming none, so each goes there by its Project, never to this machine's engine", () => {
  const stores = newStores(0)
  const allow = { project: "x", item: "q1", choice: "allow" }
  const answers = [{ label: "Allow", action: "agents.answer", args: allow }]
  takeLists(stores, { [p]: [thread("a", { answers })] })
  takeLists(stores, { [r]: [thread("b", { answers })] }, "arc")
  const [here] = stores.items.get()[p]!
  const [there] = stores.items.get()[r]!
  expect(here!.pane.args).toEqual({ thread: "a" })
  expect(here!.host).toBeUndefined()
  expect(here!.answers).toEqual(answers)
  // The directory places each by its Project (ADR 0106, decision 1).
  expect(there!.pane.args).toEqual({ thread: "b" })
  expect(there!.host).toBe("arc")
  expect(there!.answers).toEqual(answers)
  // The calls, a toast's buttons, carry the mark, for the notice's words.
  const stop = followCalls(stores)
  takeLists(stores, { [r]: [thread("b", { mark: "asking", answers })] }, "arc")
  const call = stores.calls.get().list.find((one) => one.about === "b")
  expect(call?.host).toBe("arc")
  expect(call?.answers?.[0]?.args).toEqual(allow)
  stop()
})

test("what a host lists and calls for, as Alt+U, a toast, the woke notice and the counts pick it, names no host in its Pane: it opens there by its Project", () => {
  const stores = newStores(0)
  const stop = followCalls(stores)
  takeLists(stores, { [p]: [thread("a", { mark: "done" })] })
  takeLists(stores, { [r]: [thread("b", { mark: "asking" })] }, "arc")
  const picked = Object.fromEntries(
    stores.calls
      .get()
      .list.map((call) => [call.about, [call.pane.args, call.host]])
  )
  expect(picked).toEqual({
    a: [{ thread: "a" }, undefined],
    b: [{ thread: "b" }, "arc"],
  })
  const [there] = stores.items.get()[r]!
  expect(wokeTold(r, there!)).toMatchObject({
    buttons: [{ args: { project: r, pane: { args: { thread: "b" } } } }],
  })
  stop()
})

test("a Pane that calls and is no Task calls as one, shows on the bar's Mark, and no list of Tasks nor count takes it (ADR 0161, decisions 1 and 6)", () => {
  const stores = newStores(0)
  const stop = followCalls(stores)
  const terminal = thread("t1", {
    task: false,
    title: "cargo test",
    mark: "failed",
    calls: "exit 101 · ran 2m 14s",
    pane: { kind: "terminal.terminal", args: { terminal: "t1" } },
  })
  takeLists(stores, { [p]: [thread("a", { mark: "done" }), terminal] })
  // The items hold the Tasks alone, as every reader of them expects.
  expect(stores.items.get()[p]!.map((one) => one.id)).toEqual(["a"])
  expect(stores.panes.get()[p]!.map((one) => one.id)).toEqual(["t1"])
  expect(workingHere(stores)).toBe(0)
  const { attention, list } = stores.calls.get()
  expect(attention).toEqual({ mark: "failed", waiting: 1 })
  expect(list.map((call) => [call.about, call.title, call.detail])).toEqual([
    ["a", "a", undefined],
    ["t1", "cargo test", "exit 101 · ran 2m 14s"],
  ])
  // Seen, its engine lists it no more: the Task's call stays.
  takeLists(stores, { [p]: [thread("a", { mark: "done" })] })
  expect(stores.panes.get()).toEqual({})
  expect(stores.calls.get().attention).toEqual({ mark: "done", waiting: 1 })
  // Alone in its Project, it leaves that Project's list empty, not gone.
  takeLists(stores, { [q]: [{ ...terminal, mark: "asking" }] }, "arc")
  expect(stores.items.get()[q]).toEqual([])
  expect(stores.panes.get()[q]![0]).toMatchObject({ host: "arc", id: "t1" })
  expect(stores.calls.get().attention).toEqual({ mark: "asking", waiting: 1 })
  // It is no Agent's Turn on that machine, and with the machine out of
  // reach it calls no one: no look could take its call back.
  expect(turnsOn(stores, "arc")).toBe(0)
  markAway(stores, ["arc"])
  expect(stores.panes.get()[q]).toBeUndefined()
  expect(stores.calls.get().attention).toEqual({ mark: "done", waiting: 1 })
  stop()
})

test("the Arcs' sum is the lists' sums added as the lists are joined, the engines' count and never the window's (ADR 0187, decision 8)", () => {
  const stores = newStores(0)
  const heard = vi.fn()
  stores.arcs.subscribe(heard)
  const arc = (id: string, unread?: number) =>
    thread(id, { arc: { ...(unread ? { unread } : {}) } })
  // The cards' counts add to 1, and the list said 5: an Arc the listing
  // does not keep counts too. The window adds no card.
  takeLists(stores, { [p]: [arc("a", 1)], [q]: [thread("b")] }, "this", {
    [p]: 5,
    [q]: 0,
  })
  expect(stores.arcs.get()).toEqual({ unread: 5, partial: false })
  // Another machine's list is added; a Project two hosts list is this
  // machine's, as its rows are.
  const r = "r" as ProjectId
  takeLists(stores, { [r]: [arc("c", 2)], [p]: [arc("a", 9)] }, "arc", {
    [r]: 2,
    [p]: 9,
  })
  expect(stores.arcs.get()).toEqual({ unread: 7, partial: false })
  // Said again the same, its readers hear nothing.
  heard.mockClear()
  takeLists(stores, { [r]: [arc("c", 2)], [p]: [arc("a", 9)] }, "arc", {
    [r]: 2,
    [p]: 9,
  })
  expect(heard).not.toHaveBeenCalled()
  // Out of reach with an Arc in its list, it may have more by now: at
  // least what it said last. Heard again, the sum is whole.
  markAway(stores, ["arc"])
  expect(stores.arcs.get()).toEqual({ unread: 7, partial: true })
  takeLists(stores, { [r]: [arc("c")] }, "arc", { [r]: 0 })
  expect(stores.arcs.get()).toEqual({ unread: 5, partial: false })
  // A host away whose list holds no Arc, but another member's, leaves the
  // sum whole.
  const theirs = thread("e", { arc: { of: "ann" as PersonId } })
  takeLists(stores, { [r]: [thread("d"), theirs] }, "arc", { [r]: 0 })
  markAway(stores, ["arc"])
  expect(stores.arcs.get()).toEqual({ unread: 5, partial: false })
  // Let go of, its sum goes with its rows.
  dropHost(stores, "arc")
  expect(stores.arcs.get()).toEqual({ unread: 5, partial: false })
})

test("a list of an engine from before says no Arcs' sum, which is not known and never 0", () => {
  // As Banda 0.2697 lists: Tasks, and no word of Arcs.
  const stores = newStores(0)
  takeLists(stores, { [p]: [thread("a")] })
  expect(stores.arcs.get()).toEqual({ unread: 0, partial: true })
  // Beside a machine that says its sum, the whole is at least that.
  takeLists(stores, { [q]: [thread("b")] }, "arc", { [q]: 3 })
  expect(stores.arcs.get()).toEqual({ unread: 3, partial: true })
  // A Project with no Task listed yet, as before its Tasks are read or
  // where only a Pane is listed, has no Arc to miss: the sum is whole.
  const early = newStores(0)
  takeLists(early, { [p]: [], [q]: [{ ...thread("t"), task: false }] })
  expect(early.arcs.get()).toEqual({ unread: 0, partial: false })
})
