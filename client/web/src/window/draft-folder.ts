/**
 * The folder of a new Task in No Project (ADR 0046, decision 2, as of
 * 2026-12-25): it is made as the first Pane that works in one, a
 * terminal, the Diff or Files, opens beside the draft, not only as its
 * first message goes. The draft's kind makes it and says what the draft
 * keeps of it (`PaneKind.folder`); the Pane then opens in it.
 */
import type { ProjectId } from "@banda/contract"
import type { KeptHosts } from "@banda/core"
import { toast } from "@banda/ui/components/sonner"
import { problem } from "@banda/ui/lib/words"
import { paneHost, type PaneState } from "@banda/ui/pane"
import { kindOf, labelOf, leads } from "../registry"
import { entries, type Entry, focused } from "../tiling/model"
import type { useTiling } from "../tiling/useTiling"

type Args = PaneState["args"]

/** Where a Pane that waited opens: from the Pane it was asked from, or the
 * draft's place where that is gone; with no focus where the Person has
 * left the draft's Group meanwhile, so their keys stay where they are,
 * and one shown there already stays as it is.
 * `sent`, the draft's Task is in its place: it opens beside that, never
 * instead of it. */
export type Where = { from: string; focus?: false; sent?: true }

/** A new Task's Pane something opens beside: as it is when asked; what is
 * in its place `now` that its folder is `made`, as its Task there once its
 * message went, with where the other opens then; and what gives it other
 * args. */
export type Draft = {
  entry: Entry
  now: (made: ProjectId) => (Where & { lead: Entry }) | undefined
  update: (pane: PaneState) => void
}

/** Opens `pane`, asked for in `project` beside `draft`, once the draft
 * has its folder: by `open`, in that folder's Project, or not at all if
 * the draft is gone by then. None where it waits for no folder, so the
 * caller opens it as it was asked. */
export type FolderFirst = (
  project: ProjectId,
  pane: PaneState,
  draft: Draft | undefined,
  open: (project: ProjectId, at: Where) => void
) => Promise<void> | undefined

/** The drafts whose folder is being made for a Pane to open beside them, by
 * their Panes' IDs: none is an empty New meanwhile (`window/one-new.ts`). */
export const making = new Set<string>()

export const folderFirst =
  (
    kept: Pick<
      KeptHosts,
      "machines" | "get" | "sessionOf" | "hostOf" | "paneOn"
    >
  ): FolderFirst =>
  (project, pane, draft, open) => {
    const kind = kindOf(pane.kind)
    if (!draft || (!kind?.inCopy && !kind?.inFolder)) return undefined
    const { entry } = draft
    if (project !== entry.project) return undefined
    // One out of reach too, which refuses, and its words say why.
    const none = [...kept.machines.get(), ...kept.get()].some(
      (one) => one.machine === entry.project
    )
    const make = none ? kindOf(entry.pane.kind)?.folder : undefined
    if (!make) return undefined
    making.add(entry.id)
    return (async () => {
      const engine = kept.sessionOf(entry.project, entry.pane)
      const made = await make(entry.pane.args, engine)
      // Meanwhile its message may have gone, and its Task be there; or its
      // Person closed it, or moved it to a Project.
      const now = draft.now(made.project)
      if (!now) return
      const { lead, ...at } = now
      const there = lead.id === entry.id
      if (!there && lead.project !== made.project) return
      const { kind, args } = lead.pane
      if (made.keeps && there)
        draft.update({ kind, args: { ...args, ...(made.keeps as Args) } })
      // Its machine is known before that machine lists it.
      const host = kept.hostOf(entry.project, paneHost(entry.pane))
      kept.paneOn(made.project, pane, host ?? undefined)
      open(made.project, there ? at : { ...at, sent: true })
    })()
      .catch((error: unknown) => {
        toast.error(`${labelOf(pane).title} did not open`, {
          description: problem(error),
        })
      })
      .finally(() => making.delete(entry.id))
  }

/** The Task the tile `from` is, or the one in focus, else the lead of the
 * Group it stands in, as a draft what opens there may wait for; none in no
 * Group. */
export function draftAt(
  {
    drawnNow,
    update,
  }: Pick<ReturnType<typeof useTiling>, "drawnNow" | "update">,
  from?: string
): Draft | undefined {
  // The Group itself: a workspace gone or come meanwhile numbers the rest
  // anew, so not by `groupOf`, which counts them.
  const columns = () => drawnNow().list.flatMap((one) => one.columns)
  const near = from ?? focused(drawnNow())?.id
  const asked = entries(drawnNow()).find((one) => one.id === near)
  const group =
    asked && columns().find((one) => one.entries.includes(asked))?.group
  if (!asked || group === undefined) return undefined
  const members = () =>
    columns()
      .filter((one) => one.group === group)
      .flatMap((one) => one.entries)
  // Of two Tasks in the Group, the one of its own Project.
  const leadOf = (project: ProjectId) =>
    members().find((one) => leads(one) && one.project === project)
  const entry = leads(asked) ? asked : leadOf(asked.project)
  if (!entry) return undefined
  return {
    entry,
    now: (made) => {
      const all = entries(drawnNow())
      const lead = all.find((one) => one.id === entry.id) ?? leadOf(made)
      if (!lead) return undefined
      // A key's opens from the Task, as the card's + does.
      const there = all.find((one) => one.id === from) ?? lead
      const at = focused(drawnNow())?.id
      // On an empty workspace too, where no Pane has the focus.
      const left = !members().some((one) => one.id === at)
      return { lead, from: there.id, ...(left && { focus: false }) }
    },
    update: (pane) => update(entry.id, pane),
  }
}
