import type { ProjectId } from "@banda/contract"
import { sameEach } from "@banda/core"
import type { Listed, PaneState } from "@banda/ui/pane"
import { expect, test } from "vitest"
import { followCalls, newStores, takeLists } from "../calls/stores"
import type { Column, Entry } from "../tiling/model"
import { shownIn } from "../tiling/shows"
import { asListed, groupTasks, tilingShows } from "./shows"

/** What a Pane shows, as the registry's `showsOf` says it of a Thread's
 * Pane; a terminal shows nothing listed. */
const showsOf = (pane: PaneState) =>
  pane.kind === "agents.task" ? (pane.args.thread as string) : null

/** A Thread as Threads lists it, its Agent's own. */
const thread = (id: string, more: Partial<Listed> = {}): Listed => ({
  id,
  title: `Task ${id}`,
  mark: "working",
  changed: 0,
  agent: `agent ${id}`,
  pane: { kind: "agents.task", args: { thread: id } },
  ...more,
})

const p = "p" as ProjectId
const q = "q" as ProjectId

/** A column in `group` of Panes in Project `project`, each the Thread
 * `shown` names, or a terminal for "-". */
function column(
  id: string,
  group: string | undefined,
  project: ProjectId,
  ...shown: string[]
): Column {
  const entries = shown.map((thing, i): Entry => ({
    id: `${id}${i}`,
    project,
    pane:
      thing === "-"
        ? { kind: "terminal.terminal", args: {} }
        : { kind: "agents.task", args: { thread: thing } },
  }))
  return { id, entries, active: 0, ...(group !== undefined && { group }) }
}

test("a Pane that came by its name alone opens as its App lists it, title and all; any other as it is (#4904)", () => {
  const args = { thread: "x", harness: "codex", title: "Told" }
  const lists = { [q]: [thread("x", { pane: { kind: "agents.task", args } })] }
  const namedOf = ({ kind, args }: PaneState): PaneState => ({
    kind,
    args: { thread: args.thread, title: "" },
  })
  const as = (kind: string, args: PaneState["args"], project = q) =>
    asListed(
      lists,
      project,
      { kind, args },
      (one) => one.args.thread as string,
      namedOf
    )
  expect(as("agents.task", { thread: "x", title: "" }).args).toBe(args)
  // One that says more keeps it; one not listed, or of another kind that
  // shows the same Thread, is not that Item's Pane.
  const more = { thread: "x", title: "", at: "m1" }
  expect(as("agents.task", more).args).toBe(more)
  const alone = { thread: "x", title: "" }
  expect(as("agents.task", alone, p).args).toBe(alone)
  expect(as("agents.side", alone).args).toBe(alone)
})

test("the sidebar associates each Group with its first listed owner, including Tasks on other machines", () => {
  const stores = newStores()
  takeLists(stores, {
    [p]: [
      thread("a", { mark: "asking" }),
      thread("b", { mark: "done" }),
      thread("c", { mark: "idle" }),
      // An Item that names no Agent: its Pane shows an Item, and its
      // Group has no owner.
      thread("d", { mark: "asking", agent: undefined }),
    ],
  })
  // Another machine's Thread, which the Window opens there.
  takeLists(stores, { [q]: [thread("x", { mark: "failed" })] }, "arc")
  const columns = [
    // A Thread, and a terminal beside it.
    column("1", "g", p, "a"),
    column("2", "g", p, "-"),
    // A first column with no Thread, then two: the first names the owner.
    column("3", "h", p, "-"),
    column("4", "h", p, "b", "c"),
    // A Thread in no Group.
    column("5", undefined, p, "c"),
    // Another machine's Thread.
    column("6", "k", q, "x"),
    // No owner: a terminal, and a New Thread not listed yet.
    column("7", "n", p, "-", "new"),
    // No owner: an Item that names no Agent.
    column("8", "m", p, "d"),
  ]
  const shows = tilingShows(stores, showsOf)
  expect(groupTasks(stores.items.get(), columns, showsOf)).toEqual(
    new Map([
      ["g", "p:a"],
      ["h", "p:b"],
      ["k", "q:x"],
    ])
  )
  // An entry can show an Item without naming a Group owner.
  const entries = columns.flatMap((one) => one.entries)
  expect(entries.map(shows.item)).toEqual([
    true,
    false,
    false,
    true,
    true,
    true,
    true,
    false,
    false,
    true,
  ])
})

test("the card and Overview read the same selection after a rename, and a new one when a Pane calls", () => {
  const stores = newStores()
  // What calls follows the items, as in the Window.
  const stop = followCalls(stores)
  takeLists(stores, { [p]: [thread("a"), thread("b", { mark: "idle" })] })
  const shows = tilingShows(stores, showsOf)
  // The Thread a and a terminal, a Group; the Thread b in none.
  const columns = [
    column("1", "g", p, "a"),
    column("2", "g", p, "-"),
    column("3", undefined, p, "b"),
  ]
  const entries = columns.flatMap((one) => one.entries)
  const row = shownIn(shows, entries)
  expect(row).toEqual([true, undefined, false, undefined, true, undefined])

  // Neither change affects whether a Pane shows an Item or calls.
  takeLists(stores, {
    [p]: [thread("a", { mark: "idle" }), thread("b", { mark: "idle" })],
  })
  expect(sameEach(shownIn(shows, entries), row)).toBe(true)
  takeLists(stores, {
    [p]: [
      thread("a", { mark: "idle", title: "Renamed" }),
      thread("b", { mark: "idle" }),
    ],
  })
  expect(sameEach(shownIn(shows, entries), row)).toBe(true)

  // The Thread b calls when its work finishes.
  const calls = stores.calls.get()
  takeLists(stores, {
    [p]: [
      thread("a", { mark: "idle", title: "Renamed" }),
      thread("b", { mark: "done" }),
    ],
  })
  expect(stores.calls.get()).not.toBe(calls)
  expect(shownIn(shows, entries)).toEqual([
    true,
    undefined,
    false,
    undefined,
    true,
    "done",
  ])
  stop()
})
