/**
 * The section "Arcs" of the sidebar's list, line by line (ADR 0227,
 * decision 6): which Arcs stand in it, in what order, and what each line
 * and the folded head say. Pure, as `inbox.ts`, whose list it begins; its
 * tests go through `sidebarOf`.
 */
import { forYou } from "@banda/ui/lib/for-you"
import { loudest, type MarkState } from "@banda/ui/lib/mark-state"
import { atOf, lookOf, ownArc } from "@banda/ui/status"
import { jumpFor } from "./groups"
import type { Block } from "./inbox"
import { inPlace } from "./place"
import { itemKey, type Row } from "./rows"
import { sectionFolded, sectionKey } from "./sections"

/** A line of the section, under its head. */
export type ArcBlock =
  /** An Arc's line: its one number, the `count` of what waits for its
   * Person, its desk's (`forYou`, #5598); with nothing waiting, `unread`
   * where its Agent wrote them what they have not seen, as its engine
   * counted, which the line says with a dot and no number. */
  | { kind: "arc"; key: string; row: Row; count?: number; unread?: true }
  /** "Other members'", the line after which the Arcs of its other members
   * stand, and how many they are (#5370); folded, with the `calls` of
   * those that call the Person, who wrote in them. */
  | {
      kind: "arc-others"
      key: string
      count: number
      folded: boolean
      calls?: ArcCalls
    }
  /** A new Arc's draft, the last of the Person's own lines while one is
   * open (#2742, row 73): the id of the Pane that holds it. */
  | { kind: "new-arc"; key: string; draft: string }

/** What the section's head says while it is folded, for all that stands
 * under it: how much waits for the Person, or that something is unread,
 * and the calls of other members' Arcs. Nothing while it is open, as each
 * line says its own. */
export type ArcsSay = { count?: number; unread?: true; calls?: ArcCalls }

/** The section as the sidebar is given it: its sum, the lists' added
 * where they are joined (`ArcsSum` of the stores), and the Pane that holds
 * the `draft` of a new Arc, by its id, while one is open. */
export type ArcsHeard = {
  sum?: { unread: number; partial: boolean }
  draft?: string
}

/** The key of the draft's line among the list's stops. */
const NEW_ARC = "arcs:new"

/**
 * The section "Arcs" of `all`: its head, folded with what it says of all
 * under it, then its lines; none where there is nothing to stand in it. A line an Arc, none above
 * another, in the order the Person gave them (`place.ts`). Each says how
 * much waits for its Person, of its own and of the Tasks it leads (`led`,
 * by the Arc's key), and nothing while its machine is out of reach. The
 * head counts no message: unread is a line's, the sum the stores'. All
 * that is of the Person's own Arcs: other members' are no part of the
 * count, and stand after them under one line of their own, folded at
 * first, each member's together, with no count (#5370).
 */
export function arcsOf(
  all: readonly Row[],
  turned: ReadonlySet<string>,
  { sum, draft }: ArcsHeard,
  led: Readonly<Record<string, readonly Row[]>>,
  now: number
): Block[] {
  const own = inPlace(all.filter((row) => ownArc(row.listed)))
  const theirs = inPlace(all.filter((row) => !ownArc(row.listed))).toSorted(
    (a, b) => (a.listed.arc?.of ?? "").localeCompare(b.listed.arc?.of ?? "")
  )
  if (own.length + theirs.length === 0 && !draft) return []
  // What waits for the Person at an Arc, the desk's own count, and
  // whether it wrote them something not seen yet.
  const says = own.map((row) =>
    row.listed.away
      ? { count: 0, unread: false }
      : {
          count: forYou(
            row.listed.needs,
            (led[itemKey(row)] ?? []).map(({ project, listed }) => ({
              project: project.id,
              listed,
            })),
            now
          ).length,
          unread: (row.listed.arc?.unread ?? 0) > 0,
        }
  )
  // Those of theirs that call the Person, who wrote in them.
  const calls = callsOf(
    theirs.filter((row) => jumpFor(row) === "inbox"),
    now
  )
  const head = {
    kind: "section" as const,
    key: sectionKey("arcs"),
    label: "Arcs",
  }
  if (sectionFolded("arcs", turned)) {
    const arcs = {
      ...one({
        count: says.reduce((sum, { count }) => sum + count, 0),
        // A sum not known whole may miss some: no clean head.
        unread:
          own.length > 1
            ? (sum?.unread ?? 0) > 0 || sum?.partial === true
            : says.some(({ unread }) => unread),
      }),
      ...(calls && { calls }),
    }
    return [{ ...head, folded: true, arcs }]
  }
  const line = (row: Row) => ({
    kind: "arc" as const,
    key: itemKey(row),
    row,
  })
  const shut = sectionFolded("others", turned)
  return [
    { ...head, folded: false, arcs: {} },
    ...own.map((row, i) => ({ ...line(row), ...one(says[i]!) })),
    ...(draft ? [{ kind: "new-arc" as const, key: NEW_ARC, draft }] : []),
    ...(theirs.length === 0
      ? []
      : [
          {
            kind: "arc-others" as const,
            key: sectionKey("others"),
            count: theirs.length,
            folded: shut,
            ...(shut && calls && { calls }),
          },
          ...(shut ? [] : theirs.map(line)),
        ]),
  ]
}

/** The one thing said of what waits and what is unread: the number, else
 * the dot, else nothing. */
const one = ({
  count,
  unread,
}: {
  count: number
  unread: boolean
}): Pick<ArcsSay, "count" | "unread"> =>
  count > 0 ? { count } : unread ? { unread: true } : {}

/** What a folded line shows of other members' Arcs that call the Person
 * (#5370): the loudest look, as a folded Project's header shows it, how
 * many, and the one a click on it opens, the loudest, the one that asked
 * first of those. */
export type ArcCalls = { mark: MarkState; count: number; first: Row }

function callsOf(rows: readonly Row[], now: number): ArcCalls | undefined {
  const looks = rows.map((row) => ({ row, look: lookOf(row.listed, now).look }))
  const mark = loudest(looks.map(({ look }) => look))
  // The first that asked of the loudest; where none has its look, as
  // one put off here still, the first of all.
  const oldest = looks.toSorted((a, b) => atOf(a.row) - atOf(b.row))
  const first = oldest.find(({ look }) => look === mark) ?? oldest[0]
  return first && { mark, count: rows.length, first: first.row }
}
