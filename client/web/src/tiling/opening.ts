/**
 * What opens a Pane, and where it is (ADR 0110): the window says what is
 * wanted, a Pane of a Project and where the Person is, and the engine
 * says where it goes (decision 3). Each function here works out one step
 * for the workspaces' one queue (`Change`), from the workspaces as they
 * are drawn; none decides a place the engine would.
 *
 *   in    the workspaces, a Project and its Pane, and `Placing`, how the
 *         Person works the Panes, as the Window lists the Projects
 *   gives `placed`, the one way a Pane the engine places opens; `opening`,
 *         at a place its caller named; `openingFrom`, as a tile asks;
 *         `apart`, in sight beside the tile that asks;
 *         `bringing`, beside the Pane in focus; `picking`, to the Pane a
 *         pick names
 *         `closing` and `closingShown`, which take a Pane away;
 *         `reopening`, which brings back the one a Group closed last
 *         `focusedIn` and `strayedIn`, what the sidebar list reads of
 *         where the Panes are
 *         `sayRefused`, the words of a move the engine refused
 */
import type { JsonValue, ProjectId, ProjectSummary } from "@banda/contract"
import type { Flow, Via } from "@banda/contract/workspaces"
import { toast } from "@banda/ui/components/sonner"
import type { Args } from "@banda/ui/module"
import type { PaneState, Place } from "@banda/ui/pane"
import {
  groupedOf,
  homeOf,
  identityOf,
  leads,
  namedOf,
  showsOf,
} from "../registry"
import {
  asking,
  moved,
  opened,
  type Plan,
  refusable,
  type Step,
} from "./arrange"
import { besideIn, cardOf, closedIn, tabMoved } from "./card"
import type { RowRefusal } from "./engine"
import {
  bring,
  current,
  type Entry,
  entries,
  find,
  focusEntry,
  focused,
  open,
  type Opening,
  refusalOf,
  samePane,
  showing,
  type Workspaces,
} from "./model"
import { factsOf } from "./useTiling"

/** How the Person works the Panes: the Flow, and whether a Project is a
 * scratch one, of no Project (ADR 0046). */
export type Placing = { flow: Flow; scratch: (project: ProjectId) => boolean }

/** How the Person works the Panes in `flow`, with `none` of no Project,
 * as the Window lists them. */
export function placingOf(flow: Flow, none: readonly ProjectId[]): Placing {
  return { flow, scratch: (project) => none.includes(project) }
}

/** Those of no Project, the Projects as they are now: the scratch ones,
 * and a draft in the `machine`'s own ID, as a new one in No Project
 * starts. None of them owns a workspace (ADR 0102, decision 1). */
export function noProjectOf(
  projects: readonly ProjectSummary[],
  machine?: ProjectId
): ProjectId[] {
  const scratch = projects.filter((one) => one.scratch).map((one) => one.id)
  return machine ? [machine, ...scratch] : scratch
}

/** The toast a refused move shows: one, however long the key is held. */
const REFUSED = "workspace-refused"

/** Words a move the engine refused onto another Project's workspace:
 * whose it is, and where a Pane that moves as its Project can go, by
 * `projectOf`, or as one of no Project when `scratch` says so
 * (`refusalOf`). The workspace is numbered as before the move, as the bar
 * shows it. `along`, its Group took the Pane along. */
export function sayRefused(
  { at, owner, moving }: RowRefusal,
  along: boolean,
  projectOf: (project: ProjectId) => ProjectSummary | undefined,
  scratch: Placing["scratch"]
) {
  const { title, description } = refusalOf({
    to: at,
    owner: projectOf(owner),
    as: projectOf(moving),
    scratch: scratch(moving),
    along,
  })
  toast(title, { id: REFUSED, description })
}

/** Shows a Pane of a Project and focuses it at the place its caller
 * named, as `how` says; a new column's width is the engine's to give, by
 * its kind (`placing::Facts::width`). A Pane is the one
 * shown as its kind names it, so a Project has one Diff. With no place, as
 * a Pane's own `open` leaves it out, it takes the place of the one of its
 * kind on the opener's workspace, or goes right of the opener. */
export function opening(
  workspaces: Workspaces,
  project: ProjectId,
  pane: PaneState,
  how: Omit<Opening, "width"> = {}
): Step {
  const next = open(workspaces, project, pane, {
    identity: identityOf,
    ...how,
  })
  // Into the Group of the Pane it opens from, as the engine names it.
  const from = how.from ?? focused(workspaces)?.id
  const plan = opened(workspaces, next, {
    place:
      how.place === "group" && from ? { to: "group", pane: from } : undefined,
    grouped: groupedOf(pane),
  })
  if (!plan) return next
  return how.focus === false ? { ...plan, focus: false } : plan
}

/** How a Pane the engine places opens (`placed`): as `Opening`, and with
 * `update`, one already shown takes these args; `agents`, it is opened
 * for an Agent, as the tab a browser opens for one. */
type Placed = Omit<Opening, "width" | "identity" | "keep"> & {
  update?: true
  agents?: boolean
  via?: Via
}

/**
 * Shows a Pane of a Project and focuses it, as `how` says. Where it goes
 * is the engine's to say (ADR 0110, decision 3): the window sends the Pane
 * and where the Person is (`asking`), and names a place only where its
 * caller named one (`how.place`, `opening`). One already shown, as its
 * kind names it, gets the focus instead, unless it opens `again`; with
 * `update` it takes these args first, as a file's Pane the line a link
 * names.
 */
export function placed(
  workspaces: Workspaces,
  project: ProjectId,
  pane: PaneState,
  placing: Placing,
  { update, agents, via = "key", ...how }: Placed = {}
): Step {
  const wanted = { project, pane }
  const shown = how.again
    ? undefined
    : entries(workspaces).find((entry) => samePane(entry, wanted, identityOf))
  if (shown) return toShown(workspaces, shown, wanted, update, how.focus)
  if (how.place !== undefined) return opening(workspaces, project, pane, how)
  const plan = asking(workspaces, wanted, {
    ...saidOf(project, pane, placing),
    from: how.from,
    agents,
    via,
  })
  return how.focus === false ? { ...plan, focus: false } : plan
}

/** To a Pane already `shown`: with `update`, it takes the args wanted
 * first, as a file's Pane the line a link names; else it gets the focus,
 * unless `focus` is false. */
function toShown(
  workspaces: Workspaces,
  shown: Entry,
  wanted: { project: ProjectId; pane: PaneState },
  update?: true,
  focus?: boolean
): Step {
  if (update && !samePane(shown, wanted))
    return {
      command: {
        method: "workspaces.update",
        params: { pane: shown.id, args: wanted.pane.args },
      },
      want: shown.id,
    }
  return focus === false ? undefined : focusEntry(workspaces, shown.id)
}

/** What the window says of a Pane the engine places, beside where the
 * Person is: its kind's Group, and whether its Project is of no Project,
 * which the engine takes of another machine's alone. */
function saidOf(project: ProjectId, pane: PaneState, placing: Placing) {
  return {
    grouped: groupedOf(pane),
    scratch: placing.scratch(project),
  }
}

/** Shows a Pane here, right of the focused one; one
 * another workspace shows moves here. Onto another Project's workspace,
 * in the row and solo, the engine refuses it as it does a move, and as
 * `Alt+Shift+N` the window says why, by `projectOf` (ADR 0102, decision
 * 6). */
export function bringing(
  workspaces: Workspaces,
  project: ProjectId,
  pane: PaneState,
  placing: Placing,
  projectOf: (project: ProjectId) => ProjectSummary | undefined
): Step {
  const next = bring(workspaces, project, pane, {
    place: "right",
    identity: identityOf,
  })
  const away = entries(workspaces).find(
    (entry) =>
      samePane(entry, { project, pane }, identityOf) &&
      !current(workspaces).columns.some((c) => c.entries.includes(entry))
  )
  // The one that moved here shows anew in `next`, under another ID.
  const was = new Set(entries(workspaces).map((entry) => entry.id))
  const here = entries(next).find((entry) => !was.has(entry.id))
  const moves = away !== undefined && here !== undefined
  const plan = moves
    ? moved(next, away.id, here.id)
    : opened(workspaces, next, { grouped: groupedOf(pane), brought: true })
  if (!plan) return moves ? undefined : next
  return refusable(workspaces, plan, factsOf(placing.flow), (refused) =>
    sayRefused(refused, false, projectOf, placing.scratch)
  )
}

/**
 * Goes to the Pane picked (`pane.pick`, ADR 0087, decision 7): to the one
 * a workspace shows, on any workspace, by the thing it shows (`shows`),
 * else by what makes it that Pane; else opens it where the engine places
 * it (`placed`).
 */
export function picking(
  workspaces: Workspaces,
  project: ProjectId,
  pane: PaneState,
  placing: Placing
): Step {
  const about = showsOf(pane)
  const entry =
    about === null
      ? undefined
      : showing(workspaces, { project, about }, showsOf)
  return entry
    ? focusEntry(workspaces, entry.id)
    : placed(workspaces, project, pane, placing)
}

/** What a click's open does with the Pane, by default one that may be
 * shown: `update`, that one takes these args; `focus` false, the focus
 * stays where it is; `again`, one more opens beside one shown. */
type Shown = Pick<Placed, "update" | "focus" | "again">

/**
 * Opens a Pane as a tile asks (`Frame.open`), by a click in the tile
 * `from`: at the place it names, right of `from`, under it or instead of
 * it; else where the engine places it, into the Group of the Thread
 * `from` is or stands with (ADR 0134, decision 1). One already shown
 * gets the focus, and these args as its kind names it. One in place of
 * `from` that shows what `from` showed, in
 * another Project, as a draft the Person moves to another Project or to
 * none, says so and names no place: the engine has it take that place, or,
 * in the row on a workspace that is not its Project's, open where the Flow
 * says while `from` leaves (ADR 0102, decision 3). A draft that became its
 * Thread with its first message shows another thing, and stays.
 */
export function openingFrom(
  workspaces: Workspaces,
  project: ProjectId,
  pane: PaneState,
  placing: Placing,
  from: string,
  place?: Place,
  shown: Shown = { update: true }
): Step {
  if (place === undefined || place === "group")
    return placed(workspaces, project, pane, placing, {
      from,
      via: "click",
      ...shown,
    })
  const was = entries(workspaces).find((entry) => entry.id === from)
  const moved =
    place === "instead" &&
    was !== undefined &&
    was.project !== project &&
    showsOf(was.pane) === showsOf(pane)
  if (!moved) return opening(workspaces, project, pane, { from, place })
  const said = saidOf(project, pane, placing)
  return asking(workspaces, { project, pane }, { ...said, instead: from })
}

/**
 * As `openingFrom`, in the new window's card (#3245; Roma, 2026-12-15): a
 * Pane its kind shows once, as a Project's one Diff, is the one in this
 * Task's Group where it has one; one only in another Task's Group opens
 * again in this one, beside its Agent. The card has no row to show the
 * Person going there, so going would read as "+ took me to another
 * Task". Two Tasks in one folder share that Diff; each in a Copy of its
 * own has its own. A Task is the one there is, wherever it stands: it
 * leads its own Group and is never shown twice. The Group's road alone, as
 * the card's +, a Thread's opens and what a click in it runs take it; a
 * Pane in no Group opens as `openingFrom`.
 */
export function openingHere(
  workspaces: Workspaces,
  project: ProjectId,
  pane: PaneState,
  placing: Placing,
  from: string,
  place?: Place,
  how: Shown = { update: true }
): Step {
  const group = groupOf(workspaces, from)
  // From a tab of the side panel, in its own tile, so a click never
  // splits the panel (#2742, row 40); from the Thread, beside it.
  const opener = entries(workspaces).find((entry) => entry.id === from)
  const under = opener !== undefined && !leads(opener)
  const away =
    (place !== undefined && place !== "group" && place !== "below") ||
    group === undefined ||
    groupedOf(pane)
  if (away)
    return openingFrom(workspaces, project, pane, placing, from, place, how)
  const wanted = { project, pane }
  const shown = entries(workspaces).filter((entry) =>
    samePane(entry, wanted, identityOf)
  )
  const mine =
    !how.again && shown.find((entry) => groupOf(workspaces, entry.id) === group)
  if (mine) return toShown(workspaces, mine, wanted, how.update, how.focus)
  if (under)
    return opening(workspaces, project, pane, {
      from,
      place: "below",
      again: true,
      focus: how.focus,
    })
  return placed(workspaces, project, pane, placing, {
    from,
    via: "click",
    ...how,
    ...(shown.length > 0 && { again: true }),
  })
}

/**
 * Shows a Pane in the tile of the card's side panel that the Pane `from`
 * is not in, so both are in sight, as Files' Follow its file (#4635;
 * Roma, 2026-12-21). One that shows the same takes its args, and from
 * `from`'s own tile goes over; else one of its kind there does, the one in
 * front first; else one opens there, the panel split for it. It comes to
 * the front, never over the Pane the Person is in, and the focus stays
 * where it is.
 *
 * Only a Pane of the card's own Task is taken. While `from` is not in
 * sight itself, behind another tab or in a panel hidden, or the card draws
 * no two `sides`, one there takes its args still, and nothing else moves;
 * so it is for a Pane on no tile of the card (`apartThere`).
 *
 * One step at a time: asked again of what it drew, it gives the next one,
 * and none once it stands so.
 */
export function apart(
  workspaces: Workspaces,
  project: ProjectId,
  pane: PaneState,
  from: string,
  sides: boolean
): Step {
  const { workspace, ...shown } = besideIn(workspaces, leads)
  const card = cardOf(workspace, leads, false, shown)
  const own = card?.tiles.findIndex(({ panes }) =>
    panes.some((entry) => entry.id === from)
  )
  if (!card?.thread || own === undefined || own < 0)
    return apartThere(workspaces, project, pane, from)
  const wanted = { project, pane }
  const same = (entry: Entry) => samePane(entry, wanted, identityOf)
  const mine = card.tiles[own]
  const other = card.tiles[1 - own]
  const front = other?.panes[other.front]
  const here = mine.panes.find(same)
  const there =
    other?.panes.find(same) ??
    here ??
    [front, ...(other?.panes ?? [])].find((entry) => kin(entry, wanted))
  const taken = there && taking(there, wanted)
  if (taken) return taken
  if (!sides || card.whole === "agent" || mine.panes[mine.front]?.id !== from)
    return undefined
  if (there && there === here) {
    const spot = other ? { tile: 1 - own, at: other.panes.length } : "below"
    const plan = tabMoved(workspaces, leads, here.id, spot)
    return plan && { command: plan.command, focus: false }
  }
  if (there) {
    const focus = focused(workspaces)
    if (there === front || !focus || other?.panes.includes(focus))
      return undefined
    return focusEntry(focusEntry(workspaces, there.id), focus.id)
  }
  const last = other?.panes.findLast((entry) => entry !== card.beside)
  // Not `again`, so the same file two windows follow opens once; but one
  // another Task shows is no one's to take.
  const again = entries(workspaces).some((entry) => samePane(entry, wanted))
  return {
    command: {
      method: "workspaces.open",
      params: {
        project,
        kind: pane.kind,
        args: pane.args,
        // The Group's column after the upper tile's, or a first one there:
        // what is put beside a Group's last stands in none.
        place:
          own > 0 && last
            ? { to: "beside", pane: last.id, side: "below" }
            : { to: "group", pane: from },
        ...(again && { again }),
      },
    },
    focus: false,
  }
}

/** As `apart`, where there are no such tiles, as in the old window or a
 * Task's own: beside `from`, in its Group or its workspace's Panes in
 * none, the Pane that shows the same takes its args, else the last of its
 * kind, and with none nothing opens. */
export function apartThere(
  workspaces: Workspaces,
  project: ProjectId,
  pane: PaneState,
  from: string
): Plan | undefined {
  const wanted = { project, pane }
  const spot = find(workspaces, from)
  const columns = spot ? workspaces.list[spot.workspace].columns : []
  const group = spot && columns[spot.column].group
  const beside = columns
    .filter((column) => column.group === group)
    .flatMap((column) => column.entries)
  const there =
    beside.find((entry) => samePane(entry, wanted, identityOf)) ??
    beside.findLast((entry) => kin(entry, wanted))
  return there && taking(there, wanted)
}

/** Whether `entry` is of the wanted Pane's Project and kind. */
const kin = (
  entry: Entry | undefined,
  { project, pane }: { project: ProjectId; pane: PaneState }
): entry is Entry => entry?.project === project && entry.pane.kind === pane.kind

/** `there` takes the wanted Pane's args over its own, the focus left where
 * it is; none where it shows them. */
function taking(
  there: Entry,
  { project, pane }: { project: ProjectId; pane: PaneState }
): Plan | undefined {
  const args = { ...there.pane.args, ...pane.args }
  if (samePane(there, { project, pane: { ...pane, args } })) return undefined
  return {
    command: { method: "workspaces.update", params: { pane: there.id, args } },
    focus: false,
  }
}

/** The Group a Pane stands in, by its workspace; none alone. */
export function groupOf(
  workspaces: Workspaces,
  entry: string
): string | undefined {
  const spot = find(workspaces, entry)
  const group =
    spot && workspaces.list[spot.workspace]?.columns[spot.column]?.group
  return spot && group !== undefined ? `${spot.workspace} ${group}` : undefined
}

/** What `pane.pick` is asked: a Project, and the Pane to open in it, its
 * kind and args, as an Item carries it; none when its args are not that. */
export function pickOf(
  args: Args | undefined
): { project: ProjectId; pane: PaneState } | undefined {
  const { project, pane } = args ?? {}
  if (typeof project !== "string" || !isArgs(pane)) return undefined
  const { kind, args: shown } = pane
  if (typeof kind !== "string" || !isArgs(shown)) return undefined
  return { project: project as ProjectId, pane: { kind, args: shown } }
}

/** What of `args` ({@link pickOf}) goes from a Pane to another machine's
 * Project: that Project, and the Pane by the ID of what it shows
 * (`namedOf`). None for a Pane that is not named so. */
export function nameAlone(args: Args): Args | undefined {
  const picked = pickOf(args)
  const pane = picked && namedOf(picked.pane)
  return pane && { project: picked.project, pane }
}

/** Whether `value` is an object of JSON values, as a Pane's args are. */
function isArgs(value: JsonValue | undefined): value is Args {
  return typeof value === "object" && value !== null && !Array.isArray(value)
}

/** Closes a Pane; the focus goes back to the Pane that had it before
 * (`view::look`; ADR 0135, decision 7). */
export function closing(pane: string): Plan {
  return { command: { method: "workspaces.close", params: { pane } } }
}

/**
 * Closes a Pane that shows the thing, on any workspace, as a Thread the
 * Person archives leaves them (ADR 0008, decision 4); nothing when none
 * shows it.
 */
export function closingShown(
  workspaces: Workspaces,
  thing: { project: ProjectId; about: string }
): Plan | undefined {
  const entry = showing(workspaces, thing, showsOf)
  return entry && closing(entry.id)
}

/** Brings back what the Group in focus closed last, as a new Pane of
 * it, which takes the focus; nothing while there is none (`closedIn`). */
export function reopening(workspaces: Workspaces): Plan | undefined {
  const kept = closedIn(workspaces, identityOf)
  return (
    kept && {
      command: { method: "workspaces.reopen", params: { group: kept.group } },
    }
  )
}

/** Whether a Pane is the focused one of `workspaces`, by all its args. */
export function focusedIn(workspaces: Workspaces) {
  const entry = focused(workspaces)
  return (project: ProjectId, pane: PaneState) =>
    entry !== undefined && samePane(entry, { project, pane }, identityOf)
}

/** What the Threads away from their Project's workspace show, on a free
 * one or another Project's, in the row and solo: their sidebar rows say so
 * (ADR 0102, decision 6). A Project with no workspace yet, as every one
 * after the Flow free, has none of its Threads away. */
export function strayedIn(
  workspaces: Workspaces,
  { flow, scratch }: Placing
): ReadonlySet<string> {
  if (flow === "free") return new Set()
  const owned = new Set(workspaces.list.map((workspace) => workspace.project))
  return new Set(
    workspaces.list
      .flatMap((workspace) =>
        workspace.columns
          .flatMap((c) => c.entries)
          .filter((entry) => entry.project !== workspace.project)
      )
      .filter(
        (entry) =>
          owned.has(entry.project) &&
          !scratch(entry.project) &&
          homeOf(entry.pane) === "project"
      )
      .flatMap((entry) => showsOf(entry.pane) ?? [])
  )
}
