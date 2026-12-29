/**
 * The section "Arcs" of the sidebar's list, line by line (ADR 0227,
 * decision 6): which Arcs stand in it, in what order, and what each line
 * and the folded head say. Pure, as `inbox.ts`, whose list it begins; its
 * tests go through `sidebarOf`.
 */
import { callWords, loudest, type MarkState } from "@banda/ui/lib/mark-state"
import { callColor } from "@banda/ui/components/banda-mark"
import { atOf, type Look, lookOf, ownArc } from "@banda/ui/status"
import { jumpFor } from "./groups"
import type { Block } from "./inbox"
import { inPlace } from "./place"
import { itemKey, type Row } from "./rows"
import { sectionFolded, sectionKey } from "./sections"

/** What an Arc's line says, as a Task's row does (Roma, 2026-12-29): its
 * face's `look`, and whether it `calls` the Person, which its name's
 * weight says. */
export type ArcLine = { row: Row; look: Look; calls: boolean }

/** A line of the section, under its head. */
export type ArcBlock =
  /** An Arc's line. */
  | ({ kind: "arc"; key: string } & ArcLine)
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

/** The Arcs that call the Person from under a fold, the loudest first,
 * whose face the folded line shows; at least one. */
export type ArcCalls = readonly [ArcLine, ...ArcLine[]]

/** What the section's head has: those that `calls` while it is folded, as
 * open each line says its own; and the Pane that holds a new one's
 * `draft`, which "+" goes back to. */
export type ArcsSay = { calls?: ArcCalls; draft?: string }

/** The key of the draft's line among the list's stops. */
const NEW_ARC = "arcs:new"

/**
 * The section "Arcs" of `all`: its head, folded with those under it that
 * call the Person, then its lines; none where there is nothing to stand in
 * it. A line an Arc, none above another, in the order the Person gave them
 * (`place.ts`), and last of theirs the `draft` of a new one, by the Pane
 * that holds it. Other members' stand after them under one line of their
 * own, folded at first, each member's together (#5370). An Arc speaks for
 * the Tasks it leads that the list hides (`hidden`, by the Arc's key), as
 * nothing else in the list would.
 */
export function arcsOf(
  all: readonly Row[],
  turned: ReadonlySet<string>,
  draft: string | undefined,
  hidden: Readonly<Record<string, readonly Row[]>>,
  now: number
): Block[] {
  const own = inPlace(all.filter((row) => ownArc(row.listed)))
  const theirs = inPlace(all.filter((row) => !ownArc(row.listed))).toSorted(
    (a, b) => (a.listed.arc?.of ?? "").localeCompare(b.listed.arc?.of ?? "")
  )
  if (own.length + theirs.length === 0 && !draft) return []
  const line = (row: Row) => ({
    kind: "arc" as const,
    key: itemKey(row),
    ...lineOf(row, hidden[itemKey(row)] ?? [], now),
  })
  const lines = own.map(line)
  const others = theirs.map(line)
  const head = {
    kind: "section" as const,
    key: sectionKey("arcs"),
    label: "Arcs",
  }
  const drafted = draft ? { draft } : {}
  if (sectionFolded("arcs", turned)) {
    const arcs = { ...drafted, ...callsOf([...lines, ...others]) }
    return [{ ...head, folded: true, arcs }]
  }
  const shut = sectionFolded("others", turned)
  return [
    { ...head, folded: false, arcs: drafted },
    ...lines,
    ...(draft ? [{ kind: "new-arc" as const, key: NEW_ARC, draft }] : []),
    ...(others.length === 0
      ? []
      : [
          {
            kind: "arc-others" as const,
            key: sectionKey("others"),
            count: others.length,
            folded: shut,
            ...(shut && callsOf(others)),
          },
          ...(shut ? [] : others),
        ]),
  ]
}

/** What the line of `row` says. It calls as a Task does, in its place and
 * where the bar counts it (`jumpFor`), and also while its Agent, at work
 * again, wrote the Person what they have not seen; put off, it calls no
 * one. Where a Task it leads
 * calls and is `hidden`, it calls with the loudest look of them all. */
function lineOf(row: Row, hidden: readonly Row[], now: number): ArcLine {
  const own = lookOf(row.listed, now)
  const loud = loudestCall([
    own.look,
    ...hidden.map(({ listed }) => lookOf(listed, now).look),
  ])
  return {
    row,
    look: hidden.length === 0 || loud === own.look ? own : { look: loud },
    calls:
      hidden.length > 0 ||
      jumpFor(row) === "inbox" ||
      (ownArc(row.listed) &&
        row.stand !== "later" &&
        (row.listed.arc?.unread ?? 0) > 0),
  }
}

/** The loudest of `looks` that call the Person; at rest where none does.
 * One asleep on a machine out of reach is louder than a call (`loudest`),
 * and calls no one. */
const loudestCall = (looks: readonly MarkState[]): MarkState =>
  loudest(looks.filter((look) => callColor(look)))

/** Those of `lines` that call the Person, the loudest first, and of those
 * the one that called first, then the rest by when; none where none calls. */
function callsOf(lines: readonly ArcLine[]): ArcsSay {
  const calling = lines
    .filter(({ calls }) => calls)
    .toSorted((a, b) => atOf(a.row) - atOf(b.row))
  const loud = loudestCall(calling.map(({ look }) => look.look))
  const first = calling.find(({ look }) => look.look === loud) ?? calling[0]
  return first
    ? { calls: [first, ...calling.filter((one) => one !== first)] }
    : {}
}

/** The word of an Arc that calls, for its tip and a screen reader: its
 * call's, as a Task's, or that it wrote what its Person has not seen. */
export const callSaid = ({ row, look: { look } }: ArcLine): string =>
  callColor(look) ? callWords(look, row.listed.heldMessage) : "Unread"
