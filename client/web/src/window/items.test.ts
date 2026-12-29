import { expect, test, vi } from "vitest"
import type { ProjectId } from "@banda/contract"
import type { Args } from "@banda/ui/module"
import type { Listed, Lists } from "@banda/ui/pane"
import type { Shell } from "./actions"
import {
  actionDoing,
  archiving,
  itemActionsOf,
  rowsOf,
  standRowsOf,
} from "./items"

const S1 = "s1" as ProjectId

const thread = (more: Partial<Listed> = {}): Listed => ({
  id: "t1",
  title: "Fix the list",
  mark: "idle",
  changed: 1,
  pane: { kind: "agents.task", args: { thread: "t1" } },
  ...more,
})

/** A Window whose lists hold `item`, in focus; what it is asked to run,
 * it keeps. */
function fake(item: Listed) {
  const ran: [string, Args | undefined][] = []
  const lists: Lists = { [S1]: [item] }
  const offer = vi.fn()
  const shell = {
    here: {
      get: () => ({ pane: { id: "e1", project: S1, subject: item.id } }),
      subscribe: () => () => undefined,
    },
    items: { get: () => lists, subscribe: () => () => undefined },
    rememberArchive: vi.fn(() => offer),
    run: vi.fn((action: string, args?: Args) => void ran.push([action, args])),
  } as unknown as Shell
  return { shell, ran, offer }
}

test("a Thread's item actions are Threads', then the sidebar list's Archive", () => {
  expect(itemActionsOf(thread()).map((action) => action.id)).toEqual([
    "task.rename",
    "task.suggest-title",
    "agents.previous-title",
    "task.unread",
    "agents.task.unseen",
    "agents.make-project",
    "task.later",
    "task.wake",
    "agents.task.stop-waiting",
    "agents.archive-task",
    "agents.pin-task",
    "agents.place-arc",
    "agents.delete-task",
    "agents.move-task",
    "agents.stop-task",
    "agents.fork-task",
    "agents.side.open",
    "agents.copy-task",
    "sidebar.archive",
  ])
})

test("the Thread menu's rows, as it stands", () => {
  const at = { now: 10 }
  const titles = (listed: Listed, more = {}) =>
    rowsOf(listed, { ...at, ...more }).map(({ row }) =>
      row.off ? `${row.title} (off)` : row.title
    )
  expect(titles(thread())).toEqual([
    "Rename…",
    "Suggest a title",
    "Later…",
    "Move to Project…",
    "Side chat",
    "Archive thread",
  ])
  expect(
    titles(thread({ mark: "asking", seen: true, was: "Before" }), {
      project: { id: S1, scratch: true },
    })
  ).toEqual([
    "Rename…",
    "Suggest a title",
    "Previous title",
    "Mark as unread",
    "Make a Project from it…",
    // Its Person may put off a question; not archive it (ADR 0098,
    // decision 11).
    "Later…",
    "Move to Project…",
    "Side chat",
    "Archive thread (off)",
  ])
  expect(
    titles(thread({ later: { at: 1, until: 20 }, archived: true }))
  ).toEqual(["Rename…", "Suggest a title", "Wake now", "Unarchive thread"])
  // Its Person only reads it: each of them changes it (#4286).
  expect(titles(thread({ manages: false }))).toEqual([])
})

test("the Pane menu offers Later… or Wake now, and Side chat; nothing that is off; the card's + Side chat alone", () => {
  const ids = (listed: Listed, where: "pane" | "beside" = "pane") =>
    standRowsOf(listed, S1, [], where).map(({ id, title, args }) => [
      id,
      title,
      args,
    ])
  const item = { project: S1, item: "t1" }
  const side = ["agents.side.open", "Side chat", item]
  expect(ids(thread())).toEqual([["task.later", "Later…", item], side])
  expect(ids(thread({ later: { at: 1, until: Date.now() + 60_000 } }))).toEqual(
    [["task.wake", "Wake now", item], side]
  )
  expect(ids(thread({ mark: "asking" }))).toEqual([
    ["task.later", "Later…", item],
    side,
  ])
  expect(ids(thread(), "beside")).toEqual([side])
  expect(ids(thread({ archived: true }), "beside")).toEqual([])
})

test("Archive asks the Item's App to archive it on its host, in one command; an archived one, to bring it back", () => {
  const item = { project: S1, item: "t1" }
  // A sleeping one too: its host ends the Later as it archives it.
  const sleeping = thread({ later: { at: 1, until: Date.now() + 60_000 } })
  const first = fake(sleeping)
  archiving.run(first.shell)
  expect(first.ran).toEqual([
    ["agents.archive-task", { ...item, archived: true }],
  ])
  const archived = fake(thread({ archived: true }))
  archiving.run(archived.shell, item)
  expect(archived.ran).toEqual([
    ["agents.archive-task", { ...item, archived: false }],
  ])
})

test.each([true, false])(
  "Alt+S reports the host’s answer to Undo (accepted %s, #5159)",
  (accepted) => {
    const item = thread()
    const { shell, offer } = fake(item)
    archiving.run(shell)
    expect(offer).not.toHaveBeenCalled()
    const reply = vi.mocked(shell.run).mock.calls[0]![3]!
    reply(accepted)
    expect(shell.rememberArchive).toHaveBeenCalledWith(S1, item)
    expect(offer).toHaveBeenCalledWith(accepted)
  }
)

test("a Thread at work is not archived", () => {
  const working = thread({ id: "t2", mark: "working" })
  const { shell, ran } = fake(working)
  archiving.run(shell)
  expect(ran).toEqual([])
})

test("an Item whose App has no archive of its own stays as it is", () => {
  const file = thread({ pane: { kind: "files.file", args: {} } })
  const { shell, ran } = fake(file)
  archiving.run(shell)
  expect(ran).toEqual([])
})

test("with no Item in view, the action that puts one off is the first App's that does; its archive has no key, so the list's own names that", () => {
  expect(actionDoing("later")?.id).toBe("task.later")
  expect(actionDoing("archive")?.id).toBe("agents.archive-task")
})
