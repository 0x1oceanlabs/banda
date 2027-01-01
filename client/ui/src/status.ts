/**
 * Where a Thread stands for its Person, said once (ADR 0098, decision 26):
 * the sidebar, the bar's Mark and counts, `Alt+U`, the notifications and
 * the workspaces' dots all read it here, so they never disagree. Its turn,
 * open, at work, put off until Later, or archived: a Task's as its engine
 * says (ADR 0169), anything else by its mark and the Later clock. Pure,
 * so plain tests cover it.
 */
import type { ProjectId } from "@banda/contract"
import type { DoingKind, Stand, Stands, TaskCan } from "@banda/contract/agents"
import type { Count } from "@banda/contract/sidebar"
import {
  loudest,
  type MarkDoing,
  type MarkState,
  works,
} from "./lib/mark-state"
import { sleeps, wokeOf } from "./lib/later"
import type { Attention, Call, Listed, Lists } from "./pane"
import type { Chime } from "./sound/families"

/**
 * Where a Thread stands:
 * - `turn`: it calls its Person: it asks, it failed, it finished and they
 *   have not seen it, or it woke from Later by itself; or it is held
 *   there, a step of its Plan waiting for them (ADR 0163, decision 6);
 * - `open`: nothing runs in it and nothing calls;
 * - `working`: its Agent is at work;
 * - `waits_on`: its Agent waits on a fact Banda watches for it, a pull
 *   request or another Task's turn, and nothing calls its Person (ADR
 *   0168): Waits on;
 * - `later`: put off, it sleeps, until a time, until its turn is done or
 *   Someday;
 * - `archived`: the Person put it away (ADR 0096).
 */
export type { Stand }

/** Each place's words, as a tab or a heading names it. */
export const STAND_WORDS: Readonly<Record<Stand, string>> = {
  turn: "Your turn",
  open: "Open",
  working: "Working",
  waits_on: "Waits on",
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

/** Where `listed` stands at `now`. A Task stands where its engine says
 * (`Listed.stands`, ADR 0169). What carries no such word, a terminal, a pull
 * request, whatever else an App lists (decision 8), stands by its mark: a
 * Later outranks the rest, as one put off calls no one while it sleeps
 * (ADR 0074); then work; then the archive, which holds only what neither
 * works nor asks. */
export function standOf(listed: Listed, now: number): Stand {
  if (listed.stands) return listed.stands.stand
  if (asleep(listed, now)) return "later"
  if (works(listed.mark)) return "working"
  if (listed.archived) return "archived"
  return calls(listed.mark) || wokeAt(listed, now) !== undefined
    ? "turn"
    : "open"
}

/**
 * When the time `listed` says counts from, where it stands (ADR 0098,
 * decision 8), with when it `woke` by itself (`wokeAt`): one moment for
 * its card in the sidebar and for its Pane's head, so the two say the
 * same time.
 */
export function atOf({
  listed,
  stand,
  woke,
}: {
  listed: Listed
  stand: Stand
  woke?: number | undefined
}): number {
  switch (stand) {
    case "turn":
      // The engine dates the call, including a wake. A steer changes the
      // Task without starting a new call. Older engines give no date.
      return listed.stands?.since ?? Math.max(listed.changed, woke ?? -Infinity)
    case "working":
      return listed.began ?? listed.changed
    case "waits_on":
      // Since it began to wait.
      return listed.waitsOn?.[0]?.since ?? listed.changed
    case "open":
      // One its Person woke by hand changed as it woke.
      return Math.max(listed.changed, listed.later?.woke?.at ?? -Infinity)
    case "later":
      return listed.later?.until ?? listed.later?.at ?? listed.changed
    case "archived":
      // A list that does not say when counts from the last change, the
      // nearest before it: one stays archived only while nothing changes.
      return listed.archivedAt ?? listed.changed
  }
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
  return works(look) ? { look, doing: doesOf(listed).doing } : { look }
}

/** What `listed`'s Mark shows on its Pane's header at `now`: its look,
 * but open and seen it rests, as the logo does, so nothing moves there. */
export function headerLookOf(listed: Listed, now: number): Look {
  const shown = lookOf(listed, now)
  return shown.look === "idle" ? { look: "rest" } : shown
}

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
 * What working `listed`'s Agent does, the first that holds, in the order
 * its card's line 2 says them (spec §2.6): it waits on a usage limit; it
 * said nothing for a while, since its turn last said anything
 * (`stepped`); it compacts the context; else what its turn does now, or,
 * with nothing said yet, the calm series. Which of them holds its engine
 * says, by its own clock (`Listed.shows`, ADR 0169, decision 3).
 */
export function doesOf(listed: Listed): Does {
  const { limitUntil, stepped, doing, shows } = listed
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

/** Whether `a` and `b` say the same: a card's words change only as what
 * its Agent does, or what on, does. */
export function sameDoes(a: Does, b: Does): boolean {
  return (
    a.doing === b.doing && a.kind === b.kind && a.on === b.on && a.at === b.at
  )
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
 * The mark of a Task that stands as `stands` says (ADR 0169, decision 1):
 * at work, or what calls its Person aloud. Held by its Plan, woken, put
 * off, archived, waiting on a fact or open, its mark rests, and its look
 * says the rest (`lookOf`). None said, as by an engine older than the
 * word: it rests.
 */
export function markSaid(stands: Stands | undefined): MarkState {
  if (!stands) return "rest"
  if (stands.stand === "working") return "working"
  // Put off, it works or asks all the same (`Stands.does`).
  if (stands.stand === "later") return stands.does ?? "rest"
  const { calls } = stands
  return calls === "asking" || calls === "failed" || calls === "done"
    ? calls
    : "rest"
}

/** Whether a step of `listed`'s Plan holds it in Your turn, as its
 * engine says. */
function heldOf(listed: Listed): boolean {
  return listed.stands?.calls === "held"
}

function lookIn(listed: Listed, stand: Stand, now: number): MarkState {
  if (stand === "later" || stand === "archived") return "later"
  // Awake, it watches what it waits on: Banda wakes its Agent (ADR 0168).
  if (stand === "waits_on") return "waits_on"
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

/** Whether `listed` is an Arc, and the Person's own: no other member's
 * (#5370). */
export const ownArc = ({ arc }: Pick<Listed, "arc">): boolean =>
  arc !== undefined && arc.of === undefined

/** Whether no Arc of the Person's is listed on any machine, but in the
 * Archive: then the Arc offered is their first (#3892), which its engine
 * tells of every Task from its start (ADR 0227, decision 4). */
export function noArcYet(lists: Lists): boolean {
  return !Object.values(lists).some((items) =>
    items?.some((one) => ownArc(one) && !one.archived)
  )
}

/** Whether no Arc of the Person's is listed at all, one in the Archive
 * neither: then the first run may offer its draft unasked (#3892), which
 * the last Arc's archive must not. */
export const noArcEver = (lists: Lists): boolean =>
  !Object.values(lists).some((items) => items?.some(ownArc))

/** Whether no Task or Arc of the Person's listed on any machine has done a
 * piece of work yet, seen or not, nor is put away: then New says what an
 * Arc and a Task are (#5896). Another member's Arc is none of theirs. */
export const nothingDone = (lists: Lists): boolean =>
  !Object.values(lists).some((items) =>
    items?.some(
      (one) =>
        one.task !== false &&
        (one.arc === undefined || ownArc(one)) &&
        (one.finished || one.archived)
    )
  )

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

/** What each of the bar's counts takes (ADR 0035), a Thread or a Project's
 * card in Your turn, by where it stands and its mark: the Person's turn,
 * whole or by what asks or failed and what is done, or what works. */
const TAKES: Record<Count, (stand: Stand, mark: MarkState) => boolean> = {
  asking: (stand, mark) =>
    stand === "turn" && (mark === "asking" || mark === "failed"),
  done: (stand, mark) => stand === "turn" && mark === "done",
  waiting: (stand) => stand === "turn",
  working: (stand) => stand === "working",
}

/** Whether the bar's `count` takes what stands at `stand` with `mark`.
 * What is put away no count takes: its caller leaves it out (`isAway`). */
export function takes(count: Count, stand: Stand, mark: MarkState): boolean {
  return TAKES[count](stand, mark)
}

/** Whether `listed` is at rest: not at work, not asking. Only what is at
 * rest stays archived (ADR 0096, decision 4). */
export function atRest({ mark }: Pick<Listed, "mark">): boolean {
  return !works(mark) && mark !== "asking"
}

/** Whether the Person may `act` on `listed`, archive, delete or pin it, as
 * its engine says (`can`, P1-11). An engine from before says nothing:
 * then what the window offered before it, an archive of what is at
 * rest. */
export function may(
  listed: Pick<Listed, "can" | "mark">,
  act: keyof TaskCan
): boolean {
  if (listed.can) return listed.can[act] ?? false
  // Close and Reopen are only an engine's that says them (#3425).
  if (act === "close" || act === "reopen") return false
  return act !== "archive" || atRest(listed)
}

/** Whether the Person may change `listed` at all: a viewer of its machine
 * reads it, and each command that puts it off, names or moves it is
 * refused them (#4286). An engine from before says nothing: then yes. */
export const mayChange = (listed: Pick<Listed, "manages">): boolean =>
  listed.manages !== false

/** The bar's Mark over every list at `now`: the loudest look of what is
 * not put away, so a Thread that woke counts too (ADR 0099, decision 9),
 * and how many are the Person's turn. */
export function attentionOf(lists: Lists, now: number): Attention {
  const looks: MarkState[] = []
  let waiting = 0
  for (const listed of Object.values(lists).flat()) {
    const stand = standOf(listed, now)
    // One that calls its reader for nothing is left out (#4574).
    if (isAway(stand) || listed.stands?.quiet) continue
    looks.push(lookIn(listed, stand, now))
    if (stand === "turn") waiting++
  }
  return { mark: loudest(looks), waiting }
}

/** The thing that calls, whichever of its calls `call` is: the key of its
 * one call, and what each of its Questions' begins with. */
export const thingOf = ({ project, about }: Pick<Call, "project" | "about">) =>
  `${project}:${about}`

/** The things in the lists that call their Person now, each a Call (ADR
 * 0011): those whose turn it is by their mark. One put off or archived
 * calls no one, nor one its engine says calls them for nothing, as it
 * does to one who wrote in a Task before the one it calls (#4574). */
export function callsOf(lists: Lists, now = Date.now()): Call[] {
  return Object.entries(lists).flatMap(([project, listed]) =>
    (listed ?? []).flatMap((thing): Call[] => {
      const chime = CHIMES[thing.mark]
      if (!chime || standOf(thing, now) !== "turn" || thing.stands?.quiet)
        return []
      const of = { project: project as ProjectId, about: thing.id }
      const itself = {
        key: thingOf(of),
        ...of,
        chime,
        title: thing.title,
        pane: thing.pane,
        ...(thing.host !== undefined && { host: thing.host }),
        since: thing.changed,
        ...(thing.stands && { byEngine: true as const }),
      }
      const detail = thing.calls ?? thing.said
      const by = thing.stands?.by
      return [
        {
          ...itself,
          ...(detail ? { detail } : {}),
          ...(thing.asker ? { asker: thing.asker } : {}),
          ...(thing.heldMessage ? { heldMessage: true as const } : {}),
          ...(thing.answers?.length ? { answers: thing.answers } : {}),
          ...(by !== undefined && { by }),
          // An engine from before tells of the thing alone.
          ...(by !== undefined &&
            thing.asks && {
              asks: thing.asks.map(({ calls, ...one }) => {
                const detail = calls || thing.said
                return {
                  ...itself,
                  ...one,
                  key: `${itself.key}:${one.by}`,
                  ...(detail ? { detail } : {}),
                }
              }),
            }),
        },
      ]
    })
  )
}
