/**
 * What the Person can do to one Item, by its item actions (ADR 0087,
 * decision 12): its App's, found by the first word of its Pane kind, in
 * their order, then the sidebar list's own, Archive. The Thread menu, the
 * Pane menu, the Banda menu's Tab, the title's field and the Later's
 * picker draw their rows, and run them as any action, by id: none of them
 * knows what an App does to its Items.
 */
import type { ProjectId, ProjectSummary } from "@banda/contract"
import {
  type ItemAction,
  type ItemAt,
  type ItemRow,
  itemArgs,
  itemOf,
} from "@banda/ui/module"
import type { Listed } from "@banda/ui/pane"
import { ArchiveIcon, ArchiveRestoreIcon } from "lucide-react"
import { itemsOf, kinds } from "../registry"
import type { StandRow } from "../tiling/PaneMenu"
import type { Shell } from "./actions"
import { may, mayChange } from "@banda/ui/status"
import { toggled } from "./archived"

/**
 * Archive thread, or Unarchive thread (ADR 0069; ADR 0008, decision 4):
 * the sidebar list's own row and key. The Item's host keeps the mark (ADR
 * 0096), so its App's own archive sends it there, in one command, which
 * ends a put-off Thread's Later too; archived, the Item is put away at
 * once, without waiting for its host's answer: every Pane that shows it
 * closes, on any workspace (#974). An Item whose App has none stays as it
 * is.
 */
export const archiving: ItemAction<Shell> = {
  id: "sidebar.archive",
  section: "Tasks",
  title: "Archive the Task you look at, or bring it back",
  keys: [{ code: "KeyS", mod: true }],
  args: itemArgs(),
  group: "other",
  does: "archive",
  offered: ["menu"],
  row: (item) =>
    item.archived === "closed"
      ? null
      : item.archived
        ? { title: "Unarchive thread", icon: ArchiveRestoreIcon }
        : {
            title: "Archive thread",
            icon: ArchiveIcon,
            // Where its engine says it may not be.
            ...(may(item, "archive") ? {} : { off: true }),
          },
  run: (shell, args) => {
    const at = itemOf(shell, args)
    if (!at) return
    const { project, listed } = at
    const archived = toggled(shell.items.get(), project, listed.id)
    if (archived === undefined) return
    const owner = itemActionOf(listed, "archive")
    if (!owner || owner === archiving) return
    const target = { project, item: listed.id, archived }
    // Remember the card before it goes. Only an accepted archive
    // offers Undo. Bringing it back cancels a late offer (#5159).
    const reply = shell.rememberArchive(project, listed)
    shell.run(owner.id, target, undefined, reply)
  },
}

/** The item actions of `listed`: its App's, in their order, then the
 * sidebar list's. */
export function itemActionsOf(listed: Listed): readonly ItemAction<Shell>[] {
  return [...itemsOf(listed.pane.kind), archiving]
}

/** The item action of `listed` that does `does`, as the title's field
 * renames by its App's; none where its App has none. */
export function itemActionOf(
  listed: Listed,
  does: NonNullable<ItemAction["does"]>
): ItemAction<Shell> | undefined {
  return doing(itemActionsOf(listed), does)
}

/** Of `actions`, the first that does `does`. */
const doing = (
  actions: readonly ItemAction<Shell>[],
  does: NonNullable<ItemAction["does"]>
) => actions.find((action) => action.does === does)

/** The item action that does `does` of the first App with one: what
 * words name the key of where no Item is in view, as an empty Later's
 * do. */
export function actionDoing(
  does: NonNullable<ItemAction["does"]>
): ItemAction<Shell> | undefined {
  return doing(
    kinds.flatMap(({ kind }) => itemsOf(kind)),
    does
  )
}

/** An item action with its row for one Item. */
export type Shown = { action: ItemAction<Shell>; row: ItemRow }

/** The rows of `listed` that apply `at`, in their order: each changes it,
 * so none where its Person only reads it. */
export function rowsOf(listed: Listed, at: ItemAt): Shown[] {
  if (!mayChange(listed)) return []
  return itemActionsOf(listed).flatMap((action) => {
    const row = action.row(listed, at)
    return row ? [{ action, row }] : []
  })
}

/** The rows of `listed` offered `where`, the Pane menu, the Banda menu's
 * Tab or the card's +: those on, as a row that is off is left out there. */
export function offeredOf(
  listed: Listed,
  at: ItemAt,
  where: "pane" | "menu" | "beside"
): Shown[] {
  return rowsOf(listed, at).filter(
    ({ action, row }) => action.offered?.includes(where) && !row.off
  )
}

/** The rows for `listed`, the Item a Pane of `project` shows, of the Pane
 * menu or of the card's + (`where`): those its item actions offer there
 * now, each with what runs it. */
export function standRowsOf(
  listed: Listed,
  project: ProjectId,
  projects: readonly ProjectSummary[],
  where: "pane" | "beside"
): StandRow[] {
  const at: ItemAt = {
    project: projects.find((one) => one.id === project),
    now: Date.now(),
  }
  return offeredOf(listed, at, where).map(({ action, row }) => ({
    id: action.id,
    title: row.title,
    icon: row.icon,
    args: { project, item: listed.id },
  }))
}
