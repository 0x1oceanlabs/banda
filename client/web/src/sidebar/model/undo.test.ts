import type { ProjectId } from "@banda/contract"
import { HOUR } from "@banda/ui/lib/words"
import type { Listed } from "@banda/ui/pane"
import { afterEach, beforeEach, expect, test, vi } from "vitest"
import { archivedOf, archiveReply, toldArchived } from "./undo"

// Each step runs its Thread's App's item action, found by what it does.
vi.mock("../../window/items", () => ({
  itemActionOf: (_listed: Listed, does: string) => ({ id: `agents.${does}` }),
}))

const shown = vi.hoisted(() => Object.assign(vi.fn(), { dismiss: vi.fn() }))
vi.mock("@banda/ui/components/sonner", () => ({ toast: shown }))

const NOW = 1_000_000_000
const S1 = "s1" as ProjectId

const thread = (more: Partial<Listed> = {}): Listed => ({
  id: "t1",
  title: "Fix the list",
  mark: "done",
  changed: NOW - HOUR,
  pane: { kind: "agents.task", args: { thread: "t1" } },
  ...more,
})

const gone = () => undefined

/** What takes back the archive of `listed`, its steps alone. */
const stepsOf = (listed: Listed) => archivedOf(S1, listed, NOW).steps

test("an archive is taken back by bringing the Thread back", () => {
  expect(stepsOf(thread())).toEqual([
    { does: "archive", args: { archived: false } },
  ])
})

test("an archive of a Thread that slept puts it back to sleep as it slept, as archiving ended its Later", () => {
  const until = NOW + 2 * HOUR
  const asleep = (later: Listed["later"]) =>
    stepsOf(thread({ mark: "idle", later }))
  expect(asleep({ at: NOW - HOUR, until })).toEqual([
    { does: "archive", args: { archived: false } },
    { does: "later", args: { until, restore: true } },
  ])
  expect(asleep({ at: NOW - HOUR, until, resume: "u1" })).toEqual([
    { does: "archive", args: { archived: false } },
    { does: "later", args: { until, resumeTurn: "u1", restore: true } },
  ])
  expect(asleep({ at: NOW - HOUR, someday: true })).toEqual([
    { does: "archive", args: { archived: false } },
    { does: "later", args: { someday: true, restore: true } },
  ])
  // Till its turn's end: a Later with no time.
  expect(asleep({ at: NOW - HOUR })).toEqual([
    { does: "archive", args: { archived: false } },
    { does: "later", args: { done: true, restore: true } },
  ])
  // One that woke already sleeps no more: it is only brought back.
  expect(
    asleep({
      at: NOW - HOUR,
      until: NOW - 1,
      woke: { at: NOW - 1, by: "time" },
    })
  ).toEqual([{ does: "archive", args: { archived: false } }])
  expect(asleep({ at: NOW - 2 * HOUR, until: NOW - HOUR })).toEqual([
    { does: "archive", args: { archived: false } },
  ])
})

test("an archive of a pinned Thread pins it again, as archiving took its pin off (#3773)", () => {
  expect(stepsOf(thread({ pinned: NOW - HOUR }))).toEqual([
    { does: "archive", args: { archived: false } },
    { does: "pin", args: { pinned: true } },
  ])
})

/** What takes back an archive of the Thread `id`. */
const archived = (id: string) => archivedOf(S1, thread({ id }), NOW)

/** The options of the toast shown last. */
const lastToast = () => shown.mock.lastCall?.[1]
const lastId = () => shown.mock.results.at(-1)?.value

beforeEach(() => {
  let next = 1
  shown.mockClear()
  shown.dismiss.mockClear()
  shown.mockImplementation((_title, options) => options?.id ?? next++)
})
afterEach(() => {
  // The toast goes: it tells of none any more.
  lastToast()?.onAutoClose?.()
})

test("an archive is told in the one toast, which more archives add to; its Undo takes them all back (spec §2.6)", () => {
  const run = vi.fn()
  toldArchived(run, [archived("t1")], gone)
  const first = lastId()
  expect(shown).toHaveBeenLastCalledWith(
    "Archived",
    expect.objectContaining({ duration: 6000 })
  )
  expect(lastToast().action.label).toBe("Undo")
  toldArchived(run, [archived("t2")], gone)
  toldArchived(run, [archived("t3")], gone)
  expect(shown).toHaveBeenLastCalledWith(
    "Archived 3",
    expect.objectContaining({ id: first })
  )
  lastToast().action.onClick()
  expect(run.mock.calls).toEqual(
    ["t1", "t2", "t3"].map((item) => [
      "agents.archive",
      { project: S1, item, archived: false },
      expect.any(Function),
    ])
  )
  // Taken back, the next archive starts a toast of its own.
  toldArchived(run, [archived("t4")], gone)
  expect(shown).toHaveBeenLastCalledWith("Archived", expect.anything())
  expect(lastId()).not.toBe(first)
})

test("archiving one Task again replaces its earlier Undo and keeps another Project's Task (#5159)", () => {
  const run = vi.fn()
  const other = "s2" as ProjectId
  const listed = thread()
  archiveReply(run, S1, { ...listed, pinned: 1 }, true, gone)!(true)
  archiveReply(run, other, listed, false, gone)!(true)
  archiveReply(run, S1, listed, false, gone)!(true)
  expect(shown).toHaveBeenLastCalledWith("Archived 2", expect.anything())
  lastToast().action.onClick()
  expect(run.mock.calls.map(([, { project }]) => project)).toEqual([other, S1])
  for (const [, , reply] of [...run.mock.calls]) reply(true)
  expect(run).toHaveBeenCalledTimes(2)
})

test("a refused archive or one undone from the list before its reply offers nothing (#5159)", () => {
  const run = vi.fn()
  const ask = () => archiveReply(run, S1, thread(), true, gone)!
  ask()(false)
  const second = ask()
  expect(
    archiveReply(run, S1, thread({ archived: true }), false, gone)
  ).toBeUndefined()
  second(true)
  expect(shown).not.toHaveBeenCalled()
})

test.each([true, false])(
  "a late Archive answer leaves a newer Close alone (dismissed %s, #5159)",
  (dismissed) => {
    const run = vi.fn()
    const listed = thread()
    const current = () => thread({ archived: "closed", closeId: "last" })
    const answer = archiveReply(run, S1, listed, true, current)!
    archiveReply(run, S1, listed, true, current, "last")!(true)
    if (dismissed) lastToast().onDismiss()
    answer(true)
    expect(shown).toHaveBeenCalledExactlyOnceWith(
      "Closed for everyone",
      expect.anything()
    )
    if (dismissed) return
    lastToast().action.onClick()
    expect(run.mock.calls[0]?.[1]).toMatchObject({
      scope: "everyone",
      closeId: "last",
    })
  }
)

test("returning a Task retires the first Undo while a new archive is on its way (#5159)", () => {
  const run = vi.fn()
  archiveReply(run, S1, thread({ pinned: 1 }), true, gone)!(true)
  const first = lastToast()
  const id = lastId()
  archiveReply(run, S1, thread({ archived: true }), false, gone)
  const next = archiveReply(run, S1, thread(), false, gone)!
  first.action.onClick()
  expect(run).not.toHaveBeenCalled()
  expect(shown.dismiss).toHaveBeenCalledWith(id)
  next(true)
  first.onDismiss()
  lastToast().action.onClick()
  expect(run).toHaveBeenCalledTimes(1)
  run.mock.calls[0]![2](true)
  expect(run).toHaveBeenCalledTimes(1)
})

test("a manual Unarchive leaves the other Task in the toast and its Undo (#5159)", () => {
  const run = vi.fn()
  toldArchived(run, [archived("one"), archived("two")], gone)
  const toast = lastToast()
  const id = lastId()
  archiveReply(run, S1, thread({ id: "one", archived: true }), false, gone)
  expect(shown).toHaveBeenLastCalledWith(
    "Archived",
    expect.objectContaining({ id })
  )
  toast.action.onClick()
  expect(run.mock.calls.map(([, args]) => args.item)).toEqual(["two"])
})

test("Undo keeps the order of the gestures when the archives answer in reverse (#5159)", () => {
  const run = vi.fn()
  const at = (id: string) =>
    thread({ id, pane: { kind: "agents.task", args: { thread: id } } })
  const answer = archiveReply(run, S1, at("a"), true, gone)!
  archiveReply(run, S1, at("b"), true, gone)!(true)
  answer(true)
  lastToast().action.onClick()
  for (const [, , reply] of [...run.mock.calls]) reply(true)
  expect(
    run.mock.calls
      .filter(([id]) => id === "pane.pick")
      .map(([, args]) => args.pane.args.thread)
  ).toEqual(["b", "a"])
})

test("the first Undo and its delayed dismissal leave the next archive alone (#5111)", () => {
  const run = vi.fn()
  toldArchived(run, [archived("a")], gone)
  const first = lastToast()
  first.action.onClick()
  run.mockClear()
  toldArchived(run, [archived("b")], gone)
  first.action.onClick()
  first.onDismiss()
  expect(run).not.toHaveBeenCalled()
  lastToast().action.onClick()
  expect(run.mock.calls).toEqual([
    [
      "agents.archive",
      { project: S1, item: "b", archived: false },
      expect.any(Function),
    ],
  ])
})

test("a toast that went tells of no archive: the next one starts again at one", () => {
  const run = vi.fn()
  toldArchived(run, [archived("t1")], gone)
  toldArchived(run, [archived("t2")], gone)
  lastToast().onAutoClose()
  toldArchived(run, [archived("t3")], gone)
  expect(shown).toHaveBeenLastCalledWith("Archived", expect.anything())
})

test("in the new window the Undo of the Task whose card was in front opens its card again, with its Group, after its marks, as its row's click does (#4281, #4312)", () => {
  const run = vi.fn()
  toldArchived(
    run,
    [
      archivedOf(S1, thread({ id: "t1" }), NOW),
      archivedOf(
        S1,
        thread({
          id: "t2",
          pane: { kind: "agents.task", args: { thread: "t2" } },
        }),
        NOW,
        true
      ),
    ],
    gone
  )
  lastToast().action.onClick()
  expect(run).toHaveBeenCalledTimes(2)
  run.mock.calls[0]![2](true)
  run.mock.calls[1]![2](true)
  expect(run.mock.calls).toEqual([
    [
      "agents.archive",
      { project: S1, item: "t1", archived: false },
      expect.any(Function),
    ],
    [
      "agents.archive",
      { project: S1, item: "t2", archived: false },
      expect.any(Function),
    ],
    [
      "pane.pick",
      {
        project: S1,
        pane: { kind: "agents.task", args: { thread: "t2" } },
        group: true,
      },
    ],
  ])
})

test("an archive that was not in front opens no Pane on its Undo", () => {
  const run = vi.fn()
  toldArchived(run, [archived("t1"), archived("t2")], gone)
  lastToast().action.onClick()
  expect(run.mock.calls.map(([action]) => action)).toEqual([
    "agents.archive",
    "agents.archive",
  ])
})

test("one Undo names each kind and remembers whose archive to take back (#3425)", () => {
  const can = { archive: true, pin: true, delete: false, close: true }
  const run = vi.fn()
  toldArchived(run, [archivedOf(S1, thread({ id: "a", can }), NOW)], gone)
  expect(shown.mock.lastCall?.[0]).toBe("Archived for you")
  toldArchived(
    run,
    [archivedOf(S1, thread({ id: "b", can }), NOW, false, "close")],
    (_, item) =>
      item === "b"
        ? thread({ archived: "closed", closeId: "close" })
        : undefined
  )
  expect(shown.mock.lastCall?.[0]).toBe(
    "Archived for you · Closed for everyone"
  )
  lastToast().action.onClick()
  expect(run.mock.calls).toEqual([
    [
      "agents.archive",
      { project: S1, item: "a", archived: false, scope: "mine" },
      expect.any(Function),
    ],
    [
      "agents.archive",
      {
        project: S1,
        item: "b",
        archived: false,
        scope: "everyone",
        closeId: "close",
      },
      expect.any(Function),
    ],
  ])
})

test("a later Close invalidates the first Undo, including its pin, Later and card, while other archives still come back (#5081)", () => {
  const run = vi.fn()
  const before = thread({ pinned: 1, later: { at: NOW - HOUR, someday: true } })
  const close = archivedOf(S1, before, NOW, true, "one")
  const latest = thread({ archived: "closed", closeId: "two" })
  toldArchived(run, [close, archived("other")], (_, item) =>
    item === before.id ? latest : undefined
  )
  lastToast().action.onClick()
  expect(run.mock.calls).toEqual([
    [
      "agents.archive",
      { project: S1, item: "other", archived: false },
      expect.any(Function),
    ],
  ])
  expect(shown).toHaveBeenLastCalledWith(
    "This Task has changed since you closed it."
  )
})

test("after somebody else closes a Task, Undo of a personal archive only clears the personal mark (#3425)", () => {
  const run = vi.fn()
  const can = { archive: true, pin: true, delete: false, close: true }
  const mine = archivedOf(S1, thread({ can, pinned: 1 }), NOW, true)
  toldArchived(run, [mine], () => thread({ archived: "closed" }))
  lastToast().action.onClick()
  expect(run.mock.calls).toEqual([
    [
      "agents.archive",
      { project: S1, item: "t1", archived: false, scope: "mine" },
      expect.any(Function),
    ],
  ])
})

test("an Undo still valid in this window waits for the host before it restores the card, Later or pin (#5081)", () => {
  const run = vi.fn()
  const before = thread({ pinned: 1, later: { at: NOW - HOUR, someday: true } })
  const close = archivedOf(S1, before, NOW, true, "one")
  toldArchived(run, [close], () =>
    thread({ archived: "closed", closeId: "one" })
  )
  lastToast().action.onClick()
  expect(run.mock.calls.map(([id]) => id)).toEqual(["agents.archive"])
  // The host alone confirms it. Nothing else runs on refusal.
  run.mock.calls[0]![2](true)
  expect(run.mock.calls[1]![1]).toMatchObject({ someday: true, restore: true })
  expect(run.mock.calls.map(([id]) => id)).toEqual([
    "agents.archive",
    "agents.later",
    "agents.pin",
    "pane.pick",
  ])
})

test.each([
  { close: false, scope: "plain" },
  { close: true, scope: "mine" },
  { close: undefined, scope: undefined },
])(
  "Undo of Archive (scope $scope) restores nothing on refusal (#5081)",
  ({ close, scope }) => {
    const run = vi.fn()
    const before = thread({
      can: { archive: true, pin: true, delete: false, close },
      pinned: 1,
      later: { at: NOW - HOUR, someday: true },
    })
    toldArchived(run, [archivedOf(S1, before, NOW, true)], () =>
      thread({ ...before, archived: close ? "mine" : true })
    )
    lastToast().action.onClick()
    expect(run.mock.calls).toEqual([
      [
        "agents.archive",
        { project: S1, item: "t1", archived: false, ...(scope && { scope }) },
        expect.any(Function),
      ],
    ])
    run.mock.calls[0]![2](false)
    expect(run).toHaveBeenCalledTimes(1)
  }
)

test("an Undo puts the first card back in front across delayed and refused Closes (#3425)", () => {
  const run = vi.fn()
  const front = (id: string, closeId?: string) =>
    archivedOf(
      S1,
      thread({ id, pane: { kind: "agents.task", args: { thread: id } } }),
      NOW,
      true,
      closeId
    )
  const opens = () =>
    run.mock.calls
      .filter(([id]) => id === "pane.pick")
      .map(([, args]) => args.pane.args.thread)
  const now = (_project: ProjectId, item: string) =>
    item === "first"
      ? undefined
      : thread({ id: item, archived: "closed", closeId: item })
  toldArchived(run, [front("first")], gone)
  toldArchived(
    run,
    [
      front("second", "second"),
      front("third", "third"),
      front("fourth", "fourth"),
    ],
    now
  )
  lastToast().action.onClick()
  const replies = new Map(
    run.mock.calls
      .filter(([id]) => id === "agents.archive")
      .map(([, args, reply]) => [args.item, reply])
  )
  replies.get("first")(true)
  replies.get("second")(true)
  replies.get("fourth")(false)
  expect(opens()).toEqual([])
  replies.get("third")(true)
  expect(opens()).toEqual(["third", "second", "first"])
})
