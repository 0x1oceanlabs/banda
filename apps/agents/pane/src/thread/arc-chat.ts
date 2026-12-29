/**
 * The order of an Arc's chat (#5597; ADR 0187): a talk with an assistant.
 * What it says comes first, and what it did for that is one line after its
 * words, with the files it changed inside. Pure, so plain tests cover it.
 */
import type { Item } from "@banda/contract/agents"
import {
  isPersons,
  isReply,
  running,
  type Said,
  type ThreadState,
} from "./state"
import { isToSee, type Line, turnOf, type Wake } from "./timeline"

/** Whether the Thread whose Agent is `self` said `item` itself: another Task's
 * message is one of its chat too, and none of its words. */
export function isOwn(item: Item, self?: string): boolean {
  return isReply(item) && (self === undefined || item.author.id === self)
}

/** What an Arc said that no fold hides, by the entries' IDs: first after
 * each message its Person wrote into a turn that ran, as it answers them
 * there though it worked on after, and last in each turn, though another
 * Task's message came after. One that ended silent has no last word: what
 * it said is of its work (#5390). */
export function staysOf(
  lines: readonly Line[],
  turns: ThreadState["turns"],
  self?: string
): string[] {
  const silent = new Set<string | undefined>(
    turns.filter((turn) => turn.silent).map((turn) => turn.id)
  )
  const asked = new Set<string | undefined>()
  const last = new Map<string | undefined, string>()
  const answers = lines.flatMap((line) => {
    if (line.kind !== "item") return []
    const { item } = line
    if (isPersons(item)) asked.add(item.turn)
    if (!isOwn(item, self)) return []
    if (!silent.has(item.turn)) last.set(item.turn, item.id)
    return asked.delete(item.turn) ? [item.id] : []
  })
  return [...answers, ...last.values()]
}

/**
 * `lines` with each fold after the words its work led to: its turn's last
 * reply, or the last before its Person wrote into the turn again. One that
 * led to no words stays where it is. The files a turn changed go into its
 * last fold in an `arc`'s talk, and are a card
 * before that fold in a Task's (#5716). `self` is the Thread's own Agent; a turn with no fold keeps their
 * card. What it made before it said
 * a word of it stands right under the first (#5644).
 */
export function asTalk(
  lines: readonly Line[],
  self?: string,
  arc = false
): Line[] {
  const placed = lines.map((line, at) => ({ line, at }))
  // Each turn's last fold so far, and whether its words may still come.
  const folds = new Map<string, { its: (typeof placed)[0]; open: boolean }>()
  const inside = new Set<number>()
  // A Task's cards of changed files, each with its turn's last fold.
  const cards: { card: (typeof placed)[0]; fold: (typeof placed)[0] }[] = []
  // What each turn made with no words of it yet; none once it has them.
  const made = new Map<string, typeof placed | undefined>()
  for (const [at, line] of lines.entries()) {
    const turn = turnOf(line)
    if (turn === undefined) continue
    if (line.kind === "item" && isMade(line.item)) {
      if (!made.has(turn)) made.set(turn, [])
      made.get(turn)?.push(placed[at]!)
    } else if (line.kind === "item" && isPersons(line.item)) made.delete(turn)
    else if (line.kind === "item" && isOwn(line.item, self)) {
      // Before its line of work, which comes after the words too.
      for (const thing of made.get(turn) ?? []) thing.at = at + 0.25
      made.set(turn, undefined)
    }
    if (line.kind === "fold") folds.set(turn, { its: placed[at]!, open: true })
    const fold = folds.get(turn)
    if (!fold) continue
    const { its } = fold
    if (line.kind === "changes" && its.line.kind === "fold") {
      if (!arc) cards.push({ card: placed[at]!, fold: its })
      else {
        its.line = { ...its.line, lines: [...its.line.lines, line] }
        inside.add(at)
      }
    } else if (line.kind === "item" && isPersons(line.item)) fold.open = false
    else if (
      fold.open &&
      (line.kind === "plan" || (line.kind === "item" && isOwn(line.item, self)))
    )
      // Right after it, before the line that followed it.
      its.at = at + 0.5
  }
  // Under the words, before the line of the work that made them.
  for (const { card, fold } of cards) card.at = fold.at - 0.125
  return placed
    .filter((_, at) => !inside.has(at))
    .sort((a, b) => a.at - b.at)
    .map(({ line }) => line)
}

/** Whether `item` is a thing the Arc made for its Person to look at. */
function isMade({ body }: Item): boolean {
  return body.kind === "visual" || body.kind === "issue"
}

/** The messages a Person wrote into the turn that runs with nothing of the
 * Arc's, whose Agent is `self`, after them yet, by their IDs: it reads them
 * after the step it is at (#5644). */
export function unreadOf(
  state: ThreadState,
  self?: string
): ReadonlySet<string> {
  const turn = running(state)
  const unread = new Set<string>()
  if (!turn) return unread
  for (let at = state.items.length - 1; at >= 0; at--) {
    const item = state.items[at]!
    if (item.turn !== turn.id || isLetter(item, self)) continue
    if (!isPersons(item) || item.id === turn.message) break
    unread.add(item.id)
  }
  return unread
}

/** Whether `item` is a message of another Task's Agent to the Arc whose
 * Agent is `self`. */
function isLetter(item: Item, self?: string): item is Said {
  return isReply(item) && !isOwn(item, self)
}

/**
 * `lines` with what has no voice in a talk made quiet (#5644): what another
 * Task wrote is a line that folds it, and turns in a row that left the
 * Person nothing, as the engine says of each (`TurnView.silent`), are one,
 * which holds all that came of them. One with a thing for them to see is as
 * any other.
 */
export function quiet(
  lines: readonly Line[],
  { turns, earlier }: Pick<ThreadState, "turns" | "earlier">,
  self?: string
): Line[] {
  const opened = new Map(turns.map((turn) => [turn.message, turn]))
  const seen = new Set(
    lines.flatMap((line) =>
      line.kind === "item" && isToSee(line.item) ? [line.item.turn] : []
    )
  )
  const wakes = new Map<string, Wake>(
    turns
      // One its Person opened keeps their words in sight.
      .filter((turn) => turn.silent && !turn.by_person && !seen.has(turn.id))
      .map((turn) => [turn.id, { turn, lines: [] }])
  )
  for (const line of lines) {
    if (line.kind !== "item") continue
    const wake = wakes.get(opened.get(line.item.id)?.id ?? "")
    if (wake) wake.opener = line.item
  }
  const silent = [...wakes.values()]
  // The wake whose news waited as Banda said `item` too: it joined it, as
  // news of a Task or with words for the Agent alone. Any other line is the
  // Person's to see. One said as the turn ran, its Agent has yet to read.
  const joined = (item: Item) =>
    item.body.kind === "notice" &&
    (item.body.agent ?? item.body.task) !== undefined &&
    item.turn === undefined
      ? silent.find(
          ({ turn, opener }) =>
            opener &&
            opener.at <= item.at &&
            item.at <= (turn.started ?? -Infinity)
        )
      : undefined
  const out: Line[] = []
  const placed = new Set<Wake>()
  for (const line of lines) {
    const item = line.kind === "item" ? line.item : undefined
    const opens = item && opened.get(item.id)
    const said: Line =
      item && isLetter(item, self)
        ? { kind: "letter", item, came: !!opens && !opens.by_person }
        : line
    const wake = wakes.get(opens?.id ?? turnOf(line) ?? "")
    if (!wake) {
      const its = item && !opens && joined(item)
      ;(its ? its.lines : out).push(said)
      continue
    }
    // Its work stands open there: one click shows it.
    if (said.kind === "fold") wake.lines.push(...said.lines)
    else if (!opens) wake.lines.push(said)
    if (placed.has(wake)) continue
    placed.add(wake)
    const row = out.at(-1)
    if (row?.kind === "looked") row.wakes.push(wake)
    else
      out.push({
        kind: "looked",
        id: `looked-${wake.turn.id}`,
        wakes: [wake],
        more: out.length === 0 && earlier !== undefined,
      })
  }
  return out
}
