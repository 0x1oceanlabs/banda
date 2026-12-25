/**
 * The Arcs' folder of the sidebar's list, line by line (ADR 0187, decision
 * 6; #2742, rows 73, 77, 78, 90 and 91): which Arcs stand in it, in what
 * order, and what each line says. Pure, as `inbox.ts`, whose list it
 * begins; its tests go through `sidebarOf`.
 */
import { loudest, type MarkState } from "@banda/ui/lib/mark-state"
import { atOf, lookOf, ownArc } from "@banda/ui/status"
import { jumpFor } from "./groups"
import { itemKey, type Row, rowKey } from "./rows"
import { sectionFolded, sectionKey } from "./sections"

/** A line of the folder. */
export type ArcBlock =
  /** An Arc's line in the Arcs' folder, the list's first part where
   * every place stands in one list (ADR 0187, decision 6; #2742, rows 77,
   * 78 and 91): its `count` of unread messages, its card's, as its engine
   * counted them. The folder's first line, the main Arc's, says whether
   * it `folds` where Arcs stand under it; folded, its count is the whole
   * folder's, the lists' sums added, `partial` where that is at least so
   * many. */
  | {
      kind: "arc"
      key: string
      row: Row
      count?: number
      partial?: true
      folds?: boolean
      calls?: ArcCalls
    }
  /** "Other members'", the line of the Arcs' folder after which the Arcs
   * of its other members stand, and how many they are (#5370); folded,
   * with the `calls` of those that call the Person, who wrote in them. */
  | {
      kind: "arc-others"
      key: string
      count: number
      folded: boolean
      calls?: ArcCalls
    }
  /** "New Arc", the last of the Person's own lines in the Arcs' folder
   * (#2742, row 73): the id of the Pane that holds its `draft`, while one
   * is open. With no Arc of theirs listed it is the `first` one's line,
   * "Arc" (#3892). */
  | { kind: "new-arc"; key: string; draft?: string; first?: true }

/** The Arcs' folder as the sidebar is given it: its sum, the lists'
 * added where they are joined (`ArcsSum` of the stores), the Task in
 * focus by its `project:thing` key, and the Pane that holds the `draft`
 * of a new Arc, by its id, while one is open. */
export type ArcsHeard = {
  sum?: { unread: number; partial: boolean }
  focus?: string
  draft?: string
}

/** The key of "New Arc" among the list's stops. */
const NEW_ARC = "arcs:new"

/**
 * The Arcs' folder: a line an Arc, the main one first, the others as the
 * lists have them. Each says its own card's count, and none while its
 * machine is out of reach. Folded, the first line stands for the folder,
 * with the sum the lists said, and under it only the Arc that is open.
 * "New Arc" is the last of the Person's own lines, and while one is a
 * draft it stands in the folded folder too. A Person with no main Arc
 * listed is offered none here: their first Arc is their main one and
 * hears every Project, whatever it was asked to hear. With none of theirs listed, the folder
 * is that first one's line, "Arc", which asks for it as "New Arc" does,
 * with nothing to fold (#3892). It counts no message: a count is a
 * card's, the sum the stores'. All that is of the Person's own Arcs:
 * other members' are no part of its head or its count, and stand after
 * them under one line of their own, folded at first, each member's
 * together, the main one first, with no count (#5370). One that calls
 * the Person, who wrote in it, is among the calls of the folded line, and
 * of the folded folder's head.
 */
export function folderOf(
  all: readonly Row[],
  turned: ReadonlySet<string>,
  { sum, focus, draft }: ArcsHeard,
  none: boolean,
  asking: Readonly<Record<string, readonly Row[]>>,
  now: number
): ArcBlock[] {
  const arcs = all.filter((row) => ownArc(row.listed))
  const theirs = all
    .filter((row) => !ownArc(row.listed))
    .toSorted(
      ({ listed: { arc: a } }, { listed: { arc: b } }) =>
        (a?.of ?? "").localeCompare(b?.of ?? "") ||
        Number(b?.main ?? false) - Number(a?.main ?? false)
    )
  const inFocus = (row: Row) => rowKey(row) === focus
  const main = arcs.find((row) => row.listed.arc?.main)
  const [head, ...under] = main
    ? [main, ...arcs.filter((row) => row !== main)]
    : arcs
  // Its calls are its own; the folded head's, its whole branch's.
  const line = (row: Row, count?: number, calls?: ArcCalls) => ({
    kind: "arc" as const,
    key: itemKey(row),
    row,
    ...(count ? { count } : {}),
    ...(calls ? { calls } : {}),
  })
  const shut = sectionFolded("others", turned)
  // Those of theirs that call the Person, who wrote in them.
  const calling = theirs.filter((row) => jumpFor(row) === "inbox")
  const theirCalls = shut ? callsOf(calling, now) : undefined
  const others: ArcBlock[] =
    theirs.length === 0
      ? []
      : [
          {
            kind: "arc-others",
            key: sectionKey("others"),
            count: theirs.length,
            folded: shut,
            ...(theirCalls && { calls: theirCalls }),
          },
          ...(shut ? theirs.filter(inFocus) : theirs).map((row) => line(row)),
        ]
  const newArc = {
    kind: "new-arc" as const,
    key: NEW_ARC,
    ...(draft ? { draft } : {}),
  }
  // With none of the Person's own listed, archived or not, the first one's
  // line (#3892); with some only archived, none. Others' follow either way.
  if (!head)
    return [...(none ? [{ ...newArc, first: true as const }] : []), ...others]
  const countOf = ({ listed }: Row) =>
    listed.away ? undefined : listed.arc?.unread
  const own = (row: Row) =>
    line(row, countOf(row), callsOf(asking[itemKey(row)] ?? [], now))
  const made: ArcBlock[] = main ? [newArc] : []
  // One Arc alone with nothing under it is no folder to fold.
  if (under.length + made.length + others.length === 0) return [own(head)]
  if (!sectionFolded("arcs", turned))
    return [
      { ...own(head), folds: false },
      ...under.map(own),
      ...made,
      ...others,
    ]
  return [
    {
      // One Arc alone says its own count, folded too; its calls are the
      // whole folder's all the same, other members' among them.
      ...line(
        head,
        under.length === 0 ? countOf(head) : sum?.unread,
        callsOf([...Object.values(asking).flat(), ...calling], now)
      ),
      ...(under.length > 0 && sum?.partial && { partial: true as const }),
      folds: true,
    },
    ...[...under, ...theirs].filter(inFocus).map((row) => line(row)),
    ...(draft ? made : []),
  ]
}

/** What an Arc's line shows of the Tasks it leads that ask the Person
 * while the list hides them (#2742, row 17; #4106): the loudest look,
 * as a folded Project's header shows it, how many, and the one a click
 * on it opens, the loudest, the one that asked first of those. */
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
