/**
 * Where a Thread stands for its Person, said once (ADR 0098, decision 26):
 * the sidebar, the bar's Mark and counts, `Alt+U`, the notifications and
 * the workspaces' dots all read it here, so they never disagree. Its turn,
 * open, at work, put off until Later, or archived. Pure, read against the
 * Later clock, so plain tests cover it.
 */
import type { ProjectId } from "@banda/contract"
import type { DoingKind, Shows, Stands } from "@banda/contract/agents"
import type { Count } from "@banda/contract/sidebar"
import {
  loudest,
  type MarkDoing,
  type MarkState,
  works,
} from "./lib/mark-state"
import { sleeps, wokeOf } from "./lib/later"
import { MINUTE } from "./lib/words"
import type { Attention, Call, Listed, Lists } from "./pane"
import type { Chime } from "./sound/families"

/**
 * Where a Thread stands:
 * - `turn`: it calls its Person: it asks, it failed, it finished and they
 *   have not seen it, or it woke from Later by itself; or it is held
 *   there, a step of its Plan waiting for them (ADR 0163, decision 6);
 * - `open`: nothing runs in it and nothing calls;
 * - `working`: its Agent is at work;
 * - `waits`: its Agent waits on a fact Banda watches for it, a pull
 *   request or another Task's turn, and nothing calls its Person (ADR
 *   0168): Waits on;
 * - `later`: put off, it sleeps, until a time, until its turn is done or
 *   Someday;
 * - `archived`: the Person put it away (ADR 0096).
 */
export type Stand = "turn" | "open" | "working" | "waits" | "later" | "archived"

/** Each place's words, as a tab or a heading names it. */
export const STAND_WORDS: Readonly<Record<Stand, string>> = {
  turn: "Your turn",
  open: "Open",
  working: "Working",
  waits: "Waits on",
  later: "Later",
  archived: "Archive",
}

/** The marks that call their Person, and their calls (ADR 0011): with a
 * Thread that woke by itself, what "waiting" means. */
const CHIMES: Partial<Record<MarkState, Chime>> = {
  done: "done",
  asking: "asking",
  failed: "failed",
}

/** Whether `mark` calls its Person to look or act. */
export function calls(mark: MarkState): boolean {
  return CHIMES[mark] !== undefined
}

/** Whether `listed` sleeps at `now`, put off until Later (ADR 0074). */
export function asleep(listed: Listed, now: number): boolean {
  return sleeps(listed.later, now)
}

/** When `listed` woke from Later by itself, while its Person has not seen
 * it; none otherwise. `banda status` reads it alike (`woke_at` in the
 * engine's counts.rs), so both count the same Threads. */
export function wokeAt(listed: Listed, now: number): number | undefined {
  return listed.later?.wokeSeen ? undefined : wokeOf(listed.later, now)
}

/** Where `listed` stands at `now`. A Later outranks the rest: one put off
 * calls no one while it sleeps (ADR 0074); then work; then the archive,
 * which holds only what neither works nor asks. */
export function standOf(listed: Listed, now: number): Stand {
  const said = saidOf(listed)
  // The engine's word for Waits on is its own (ADR 0168).
  if (said) return said.stand === "waits_on" ? "waits" : said.stand
  if (asleep(listed, now)) return "later"
  if (works(listed.mark)) return "working"
  if (listed.archived) return "archived"
  if (calls(listed.mark) || wokeAt(listed, now) !== undefined || listed.held)
    return "turn"
  // Nothing calls, and its Agent waits on a fact (ADR 0168).
  return listed.waitsOn ? "waits" : "open"
}

/** A Mark's look, and for one at work what its Agent does. */
export type Look = { look: MarkState; doing?: MarkDoing }

/**
 * What `listed`'s Mark shows at `now` (ADR 0099, decisions 1, 2 and 12),
 * the one place the sidebar, the bar, a Pane's header and the
 * notifications take it from:
 * - put off, it sleeps as `later`, and an archived one sleeps so too, as
 *   the approved mocks draw the Archive's cards;
 * - back from Later by itself, it rings as `woke` (`wokeRings`);
 * - open, seen and done with, it is awake and looks around: `idle`;
 * - held in Your turn by a step of its Plan that waits, it asks;
 * - at work on a machine out of reach (`Listed.away`), it sleeps as
 *   `offline`, where it stands;
 * - else its mark says it: what asks, failed or is done, or what works,
 *   with what it does (`doesOf`).
 */
export function lookOf(listed: Listed, now: number): Look {
  const look = lookIn(listed, standOf(listed, now), now)
  return works(look) ? { look, doing: doesOf(listed, now).doing } : { look }
}

/** What `listed`'s Mark shows on its Pane's header at `now`: its look,
 * but open and seen it rests, as the logo does, so nothing moves there. */
export function headerLookOf(listed: Listed, now: number): Look {
  const shown = lookOf(listed, now)
  return shown.look === "idle" ? { look: "rest" } : shown
}

/** How long a working Thread says nothing before its Mark shows it stuck
 * (ADR 0099, decision 2), in ms. */
export const STUCK = 3 * MINUTE

/** How a working Mark draws each kind of what its turn does: a deletion
 * and a move as an edit, as `marks-final.html` draws them. */
const DOES: Readonly<Record<DoingKind, MarkDoing>> = {
  read: "read",
  edit: "edit",
  delete: "edit",
  move: "edit",
  search: "search",
  execute: "execute",
  think: "think",
  fetch: "fetch",
  other: "other",
  reply: "reply",
}

/**
 * What a working Thread's Agent does (ADR 0099, decision 2): `doing`, as
 * its Mark draws it; and for its card's words (spec §2.6), the kind of
 * what its turn does and what on, or, `at`, until when a usage limit
 * holds it or since when it said nothing.
 */
export type Does = {
  doing: MarkDoing
  kind?: DoingKind
  on?: string
  at?: number
}

/**
 * What working `listed`'s Agent does at `now`, the first that holds, in
 * the order its card's line 2 says them (spec §2.6): it waits on a usage
 * limit; it said nothing for `STUCK`, by when its turn last said anything
 * (`stepped`); it compacts the context; else what its turn does now, or,
 * with nothing said yet, the calm series. Which of them holds its engine
 * says, by its own clock (`Listed.shows`, ADR 0169); `showsOf` works it
 * out for one that does not.
 */
export function doesOf(listed: Listed, now: number): Does {
  const { limitUntil, stepped, doing } = listed
  const shows = listed.shows ?? showsOf(listed, now)
  if (shows === "limit") return { doing: "limit", at: limitUntil }
  if (shows === "stuck") return { doing: "stuck", at: stepped }
  if (shows === "compacting") return { doing: "compacting" }
  if (!doing) return { doing: "other" }
  return {
    doing: DOES[doing.what],
    kind: doing.what,
    ...(doing.title ? { on: doing.title } : {}),
  }
}

/** What working `listed` shows at `now`, for an engine that does not
 * say it: as `shows` in the engine's doing.rs has it. It goes with the
 * window's rule (ADR 0169, step 6). */
function showsOf(listed: Listed, now: number): Shows {
  const { limitUntil, stepped } = listed
  if (limitUntil !== undefined) return "limit"
  if (stepped !== undefined && now - stepped >= STUCK) return "stuck"
  return listed.compacting ? "compacting" : "doing"
}

/** Whether `a` and `b` say the same: a card's words change only as what
 * its Agent does, or what on, does. */
export function sameDoes(a: Does, b: Does): boolean {
  return (
    a.doing === b.doing && a.kind === b.kind && a.on === b.on && a.at === b.at
  )
}

/** When the first Thread of `lists` at work that says nothing gets stuck,
 * after `now`: the moment the clock that reads them moves to next, so one
 * timer serves every Mark (ADR 0099, decision 2). None when none would,
 * and one whose engine says what it shows has that engine's clock (ADR
 * 0169, decision 3). */
export function nextStuck(lists: Lists, now: number): number | undefined {
  let next: number | undefined
  for (const listed of Object.values(lists).flat()) {
    if (!works(listed.mark) || listed.stepped === undefined) continue
    if (listed.shows) continue
    const at = listed.stepped + STUCK
    if (at > now) next = Math.min(next ?? at, at)
  }
  return next
}

/** How long a working Mark shows what its Agent does, at least (ADR 0099,
 * decision 2), in ms. */
export const HOLD = 1500

/** What a working Mark shows its Agent doing, and since when it shows it,
 * by the clock it is read by: as the Mark draws it, or as its card says
 * it too (`Does`). */
export type Held<T = MarkDoing | undefined> = { doing: T; since: number }

/**
 * What a working Mark shows at `now`, after it showed `prev`, as its Agent
 * now does `next` (ADR 0099, decision 2): the same as before until that
 * showed `HOLD`, then `next`, so each doing holds at least that long, and
 * one shorter that another replaced is never shown. The same doing again,
 * by `same`, changes nothing. A first, with nothing shown before, shows
 * at once. Its caller asks again at `since + HOLD` while `next` waits.
 * Pure: a card holds its words and its Mark by it (`sameDoes`), which
 * then never disagree.
 */
export function heldDoing<T = MarkDoing | undefined>(
  prev: Held<T> | undefined,
  next: T,
  now: number,
  same: (a: T, b: T) => boolean = Object.is
): Held<T> {
  if (prev === undefined) return { doing: next, since: now }
  if (same(prev.doing, next) || now - prev.since < HOLD) return prev
  return { doing: next, since: now }
}

/**
 * Where `listed`'s engine says it stands (ADR 0169), where that word is
 * to be read: for a thing at rest, and of one at rest. The engine says it
 * a moment after the facts the mark follows, and another module may put a
 * louder mark on the row (`folded`), so:
 * - a mark that works or calls is newer than any word, and says where
 *   the thing stands itself;
 * - a word of work, or of a call the mark no longer makes, is older than
 *   the mark: the thing's own rule serves until the engine says.
 *
 * What is left is what no mark says: held by its Plan, woken, waiting on
 * a fact, put off, archived or open, by the settings and the clock of
 * the machine the thing is on.
 */
export function saidOf(
  listed: Pick<Listed, "stands" | "mark">
): Stands | undefined {
  const { stands, mark } = listed
  if (!stands || mark !== "rest" || stands.stand === "working") return
  const { calls } = stands
  return calls === undefined || calls === "woke" || calls === "held"
    ? stands
    : undefined
}

/** Whether a step of `listed`'s Plan holds it in Your turn: as its
 * engine says, or as its list worked out where that word is not read. */
function heldOf(listed: Listed): boolean {
  const said = saidOf(listed)
  return said ? said.calls === "held" : listed.held === true
}

function lookIn(listed: Listed, stand: Stand, now: number): MarkState {
  // What waits on a fact sleeps as one put off does: Banda wakes its
  // Agent (ADR 0168).
  if (stand === "later" || stand === "archived" || stand === "waits")
    return "later"
  if (stand === "turn" && wokeRings(listed, now)) return "woke"
  if (stand === "open" && listed.mark === "rest") return "idle"
  // Held in Your turn by a step that waits, seen and at rest, it asks:
  // the look of a Question, with no call of one.
  if (stand === "turn" && heldOf(listed) && !calls(listed.mark)) return "asking"
  // At work on a machine out of reach, it is not known to work: it sleeps
  // and snores, as the logo does while no engine answers (ADR 0098,
  // decision 18). It still stands in Working, where it was.
  if (stand === "working" && listed.away) return "offline"
  return listed.mark
}

/**
 * The other machines out of the Window's reach whose Agents were at work
 * as they were last heard, each by its key in `hosts.toml` with how many
 * (ADR 0098, decision 18): what the bar's logo says it sleeps for, as
 * their cards do. One put off is left out, as the bar leaves it out.
 */
export function awayAtWork(
  lists: Lists,
  now: number
): ReadonlyMap<string, number> {
  const away = new Map<string, number>()
  for (const listed of Object.values(lists).flat()) {
    const { host } = listed
    if (host !== undefined && listed.away && standOf(listed, now) === "working")
      away.set(host, (away.get(host) ?? 0) + 1)
  }
  return away
}

/** The other machines whose Threads stand as last heard in `lists`
 * (`Listed.away`), by their keys. */
export function hostsAway(lists: Lists): ReadonlySet<string> {
  const away = new Set<string>()
  for (const listed of Object.values(lists).flat())
    if (listed.away && listed.host !== undefined) away.add(listed.host)
  return away
}

/**
 * Whether `listed` shows that it woke from Later at `now`: it woke by
 * itself, as its time came, or it calls for nothing else. So one put off
 * while it asked comes back as Woke with the same question (ADR 0098,
 * decision 11), and one that a new question, a failure or its turn's end
 * woke early shows that call.
 */
function wokeRings(listed: Listed, now: number): boolean {
  if (wokeAt(listed, now) === undefined) return false
  const by = listed.later?.woke?.by
  return by === undefined || by === "time" || !calls(listed.mark)
}

/** Whether a Thread that stands at `stand` is put away, Later or
 * archived: what the bar's Mark, its counts and dots leave out. */
export function isAway(stand: Stand): boolean {
  return stand === "later" || stand === "archived"
}

/** Which Threads each of the bar's counts takes (ADR 0035), by where they
 * stand and their mark: the Person's turn, whole or by what asks or failed
 * and what is done, or what works. */
const TAKES: Record<Count, (stand: Stand, mark: MarkState) => boolean> = {
  asking: (stand, mark) =>
    stand === "turn" && (mark === "asking" || mark === "failed"),
  done: (stand, mark) => stand === "turn" && mark === "done",
  waiting: (stand) => stand === "turn",
  working: (stand) => stand === "working",
}

/** Whether the bar's `count` takes a Thread that stands at `stand` with
 * `mark`. What is put away no count takes: its caller leaves it out
 * (`isAway`). */
export function takes(count: Count, stand: Stand, mark: MarkState): boolean {
  return TAKES[count](stand, mark)
}

/** Whether the Person may archive `listed`: not at work, not asking. */
export function mayArchive({ mark }: Pick<Listed, "mark">): boolean {
  return !works(mark) && mark !== "asking"
}

/** The bar's Mark over every list at `now`: the loudest look of what is
 * not put away, so a Thread that woke counts too (ADR 0099, decision 9),
 * and how many are the Person's turn. */
export function attentionOf(lists: Lists, now: number): Attention {
  const looks: MarkState[] = []
  let waiting = 0
  for (const listed of Object.values(lists).flat()) {
    const stand = standOf(listed, now)
    if (isAway(stand)) continue
    looks.push(lookIn(listed, stand, now))
    if (stand === "turn") waiting++
  }
  return { mark: loudest(looks), waiting }
}

/** The things in the lists that call their Person now, each a Call (ADR
 * 0011): those whose turn it is by their mark. One put off or archived
 * calls no one. */
export function callsOf(lists: Lists, now = Date.now()): Call[] {
  return Object.entries(lists).flatMap(([project, listed]) =>
    (listed ?? []).flatMap((thing): Call[] => {
      const chime = CHIMES[thing.mark]
      if (!chime || standOf(thing, now) !== "turn") return []
      const detail = thing.calls ?? thing.said
      return [
        {
          key: `${project}:${thing.id}`,
          project: project as ProjectId,
          about: thing.id,
          chime,
          title: thing.title,
          ...(detail ? { detail } : {}),
          ...(thing.asker ? { asker: thing.asker } : {}),
          pane: thing.pane,
          ...(thing.host !== undefined && { host: thing.host }),
          since: thing.changed,
          ...(thing.answers?.length ? { answers: thing.answers } : {}),
        },
      ]
    })
  )
}
