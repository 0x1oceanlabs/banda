/**
 * What is lost as an Arc goes (ADR 0227, decisions 2 and 8), and the words
 * that say it: the Tasks it leads, and that it alone hears of every Task, as
 * far as its Projects go. Archive and Turn back ask where one of them is;
 * Delete says the first. Pure, from the lists of every machine, which the
 * window alone has.
 */
import type { ProjectId } from "@banda/contract"
import { type Started, startedBy } from "../hooks/use-item"
import type { Listed, Lists } from "../pane"
import { ownArc } from "../status"
import { byPlace } from "./arc-place"
import { named } from "./words"

/** An Item, and the Project that lists it. */
export type Found = Started

/** What goes with an Arc: the Tasks it leads, and what it alone hears of,
 * every Task or those of the Projects it names; none where another hears of
 * as much. */
export type Leaves = { leads: readonly Found[]; hears?: Hearing }

/** The Projects an Arc is told of every Task in; "all" for every one. */
type Hearing = "all" | readonly ProjectId[]

const all = (lists: Lists): Found[] =>
  Object.entries(lists).flatMap(([project, items]) =>
    (items ?? []).map((listed) => ({ project: project as ProjectId, listed }))
  )

/** The Projects an Arc hears: those it names, and its own always. */
const heardBy = ({ project, listed: { arc } }: Found): Hearing =>
  arc?.hears ? [...new Set([...arc.hears, project])] : "all"

/** What it is told of every Task in; none for one that did not ask. */
const hearingOf = (found: Found): Hearing | undefined =>
  found.listed.arc?.every ? heardBy(found) : undefined

/** Whether `one` is told of all that `other` is. */
const covers = (one: Hearing | undefined, other: Hearing): boolean =>
  one === "all" ||
  (one !== undefined &&
    other !== "all" &&
    other.every((project) => one.includes(project)))

/** Whether a Project is trusted: nothing wakes an Arc of one that is not. */
export type Trusted = (project: ProjectId) => boolean

/** It, by the Projects of `machines`, this one's among them. */
export const trustedOn =
  (
    machines: readonly {
      projects: readonly { id: ProjectId; trusted: boolean }[]
    }[]
  ): Trusted =>
  (id) =>
    // Those of no folder, or whose folder is gone, no machine lists.
    machines.every(({ projects }) =>
      projects.every((project) => project.id !== id || project.trusted)
    )

/** Whether it goes on: one its Person put in the Archive for themselves alone
 * does (#5370). */
const goesOn = ({ archived }: Listed): boolean =>
  !archived || archived === "mine"

/** Whether an Arc hears at all: not in the Archive, nor in a Project not
 * trusted. */
const awake = ({ project, listed }: Found, trusted: Trusted): boolean =>
  goesOn(listed) && trusted(project)

/** The Person's Arcs beside `arc` that hear. */
const besides = (lists: Lists, arc: Listed, trusted: Trusted): Found[] =>
  all(lists).filter(
    (found) =>
      ownArc(found.listed) &&
      found.listed.id !== arc.id &&
      awake(found, trusted)
  )

/** Those of them its work may go to, so none in the Archive, as they stand. */
export const otherArcs = (
  lists: Lists,
  arc: Listed,
  trusted: Trusted
): Found[] =>
  besides(lists, arc, trusted)
    .filter(({ listed }) => !listed.archived)
    .toSorted((a, b) => byPlace(a.listed, b.listed))

/** What is lost as `arc`, the Person's own, goes. One that hears nothing
 * already loses only what it leads. */
export function leavesOf(lists: Lists, found: Found, trusted: Trusted): Leaves {
  const arc = found.listed
  const leads = (startedBy(lists, arc.id) ?? []).filter(
    ({ listed }) => goesOn(listed) && !listed.arc
  )
  const hears = awake(found, trusted) ? hearingOf(found) : undefined
  const alone =
    hears !== undefined &&
    !besides(lists, arc, trusted).some((other) =>
      covers(hearingOf(other), hears)
    )
  return { leads, ...(alone && { hears }) }
}

/** What is lost as `arc` goes, and the Arcs that may take it, whose machine
 * may be away: by `machines`, this one's among them. */
export function workOf(
  lists: Lists,
  machines: Parameters<typeof trustedOn>[0],
  arc: Found
) {
  const trusted = trustedOn(machines)
  return {
    leaves: leavesOf(lists, arc, trusted),
    others: otherArcs(lists, arc.listed, trusted),
  }
}

/** Whether anything is lost. */
export const loses = ({ leads, hears }: Leaves): boolean =>
  leads.length > 0 || hears !== undefined

/** "Site", "Site and Docs", "Site, Docs and 2 more". */
function some(
  projects: readonly ProjectId[],
  nameOf: (project: ProjectId) => string | undefined
): string {
  const names = projects.map(nameOf).filter((name) => name !== undefined)
  const more = projects.length - Math.min(names.length, 2)
  const shown = names.slice(0, 2)
  if (more > 0) shown.push(`${more} ${shown.length ? "more" : "Projects"}`)
  return named(shown)
}

/**
 * What `leaves` is, and what becomes of it: with `to`, the Arc its work is
 * handed on to, which hears what it did before of the Projects it names; with
 * none, that no Arc takes it.
 */
export function leavingWords(
  { leads, hears }: Leaves,
  to: Found | undefined,
  nameOf: (project: ProjectId) => string | undefined
): string {
  const tasks = leads.length === 1 ? "1 Task" : `${leads.length} Tasks`
  if (hears === undefined) {
    const [they, them] =
      leads.length === 1 ? ["It goes", "it"] : ["They go", "them"]
    return `It leads ${tasks}. ${they} on, ${
      to ? `and ${to.listed.title} leads` : "but no Arc leads"
    } ${them}.`
  }
  const own = to && heardBy(to)
  // What the Arc picked will not hear of, as it names its Projects.
  const less =
    own && own !== "all" && !covers(own, hears) ? some(own, nameOf) : undefined
  const those = hears === "all" ? undefined : `all in ${some(hears, nameOf)}`
  if (leads.length === 0) {
    if (!to)
      return `It is the only Arc that hears of ${those ?? "all your Tasks"}.`
    return `${to.listed.title} will hear of ${
      less ? `those in ${less}` : (own !== "all" && those) || "all your Tasks"
    }.`
  }
  const end = !to
    ? "but no Arc hears of them all"
    : `and ${to.listed.title} hears of ${less ? `those in ${less}` : "them"}`
  return `It leads ${tasks} and hears of ${those ?? "all the others"}. They go on, ${end}.`
}
