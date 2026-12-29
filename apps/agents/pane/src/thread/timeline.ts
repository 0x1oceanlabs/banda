/**
 * The Thread's lines as T3 Code shows them (ADR 0010, decision 1): the
 * Agent's tool calls and thoughts in a row are one line of work, a turn
 * that ended folds its work away behind how long it took and what it did,
 * and the turn that runs says, at its end, how long it has and what it
 * does now (ADR 0058, decisions 4 and 5). Sub-agents that outlive their
 * turn keep a live line at the Thread's end (ADR 0103, decision 19). Pure,
 * so plain tests cover it.
 */
import type {
  Crew,
  Item,
  Subagent,
  ToolKind,
  TurnState,
  TurnView,
} from "@banda/contract/agents"
import { duration } from "@banda/ui/lib/words"
import {
  outcome,
  said,
  sawScreen,
  sends,
  type Said as Words,
} from "../entries/parts/calls"
import { isWorkKind, staysKind } from "../entries/kinds"
import { PICTURE } from "../entries/parts/messageText"
import {
  changes,
  type FileChange,
  merged,
  total,
} from "../entries/parts/changes"
import { askedByLane } from "./facts"
import { afterCrew, duringCrew, endedWords } from "./crew"
import {
  afterWords,
  direct,
  duringWords,
  labelOf,
  siblingsOf,
} from "./subagents"
import { asTalk, quiet, staysOf } from "./arc-chat"
import { byApp, byOther, isOpenAsk, type QuestionBody } from "./asks"
import {
  isPersons,
  isReply,
  pointsAt,
  planOf,
  type Row,
  rows,
  running,
  type Said,
  type ThreadState,
  type Tool,
} from "./state"

/** At the live edge of a Task card the turn's work carries the clock. */
export type Live = { turn: TurnView; doing?: Doing }

export type Line =
  | Row
  /** Calls and thoughts in a row. */
  | { kind: "work"; id: string; turn?: string; items: Item[] }
  /** Two or more sub-agents in a row, started in one turn, with nothing
   * between them: their anchors (ADR 0103, decision 14). */
  | { kind: "subagents"; id: string; turn?: string; items: Item[] }
  /** What a turn that ended did before its last reply, its lines of work
   * opened into their calls: one list. */
  | {
      kind: "fold"
      id: string
      turn: TurnView
      lines: Line[]
      /** How long it took, where that is known: the turn, or the part of
       * it between what its Person sent into it. */
      took?: number
      /** Its Person stopped the turn here. */
      stopped: boolean
      /** Its turn still runs: all it did so far, under its last words,
       * with the clock; the fold takes this line's place and key as the
       * turn ends, so one opened stays open (#5716). */
      live?: Live
    }
  /** The turn that runs, after what it has done: what it does now. */
  | ({ kind: "working" } & Live)
  /** No turn runs and sub-agents still work: the live line, with no
   * clock, at the Thread's end (ADR 0103, decision 19). `then` is muted
   * after `words`. */
  | { kind: "at-work"; words: string; then: string }
  /** A Crew or a sub-agent that ended after its turn had: "↩ Crew
   * audit-routes finished · 14m", then, muted, "Claude went on by
   * itself", in the place of that turn's notice (ADR 0103, decision 19). */
  | { kind: "back"; id: string; words: string; then?: string }
  /** The reply a turn in plan mode ended with: the plan it proposed. */
  | { kind: "plan"; turn: TurnView; item: Said }
  /** The files a turn that ended changed, after what it wrote. */
  | { kind: "changes"; turn: TurnView; files: FileChange[] }
  /** In an Arc's chat, turns in a row that came by themselves and left its
   * Person nothing (#5644). `more`: the row may go on above, on a page
   * not read yet. */
  | { kind: "looked"; id: string; wakes: Wake[]; more: boolean }
  /** In an Arc's chat, what another Task wrote to it (#5644); `came`
   * where that opened a turn. */
  | { kind: "letter"; item: Said; came: boolean }

/** One turn of a row that `looked`: what opened it, where that is read,
 * and all it did. */
export type Wake = { turn: TurnView; opener?: Item; lines: Line[] }

/** The Thread's lines, from the rows {@link rows} gives. `short` is its
 * Harness's short name, "Claude", who goes on after its sub-agents.
 * Each Question that waits stands where it was asked, to be
 * answered there (#3805): none in a fold, and a sub-agent's too. They
 * are in the order of a talk ({@link asTalk}). `self` is the
 * Thread's own Agent, whose words alone are its own. In an `arc`'s, what
 * it does by itself, its letters and the turns it looked in, is made quiet
 * ({@link quiet}). */
export function timeline(
  state: ThreadState,
  short: string,
  { self, arc = false }: { self?: string | undefined; arc?: boolean } = {}
): Line[] {
  const turn = running(state)
  const grouped = group(sentApart(answeredOnce(rows(state))))
  const folded = changed(
    fold(grouped, state.turns, {
      inChat: true,
      stay: staysOf(grouped, state.turns, self),
      sentFolds: true,
    }),
    state
  )
  const ordered = asTalk(folded, self, arc)
  const talk = arc && self ? quiet(ordered, state, self) : ordered
  const came = cameBack(talk, state, short)
  const lines = withLanesAsks(came, state)
  return turn
    ? working(lines, turn, doing(state, turn))
    : stillAtWork(lines, state, short)
}

/**
 * A sub-agent's lines in its own Pane (ADR 0103, decision 21): its work
 * and replies as a turn's are, `state` holding its lane as a turn for each
 * time it was set to work (`delegations`), each folding its own. It has
 * no clock, as the Thread's live line is its one (decision 20), and no
 * line of how it ended, which its status bar says. A call it still runs
 * comes last, a line of its own that shimmers ("Reading card.ts"), as its
 * row opened in place shows it. One stopped is not a turn its Person
 * stopped, which folds as "You stopped": its work stays open, as one cut
 * short does.
 */
export function laneTimeline(state: ThreadState): Line[] {
  const folds = state.turns.filter((turn) => turn.state !== "stopped")
  const lines = fold(group(rows(state)), folds).filter(
    (line) => line.kind !== "ended"
  )
  const turn = running(state)
  return turn ? callsLast(lines, turn.state) : lines
}

/** `input` without the calls that sent another Task a message, done, as
 * many in each turn as its entries show what was sent (ADR 0166, decision
 * 11): those say it. One that failed stays, as no entry shows it; and so
 * do those of a turn Banda showed none of, as one before it did. */
function sentApart(input: Row[]): Row[] {
  const shown = new Map<string | undefined, number>()
  for (const row of input)
    if (row.kind === "item" && row.item.body.kind === "sent")
      shown.set(row.item.turn, (shown.get(row.item.turn) ?? 0) + 1)
  if (shown.size === 0) return input
  return input.filter((row) => {
    if (row.kind !== "item" || row.item.body.kind !== "tool") return true
    if (row.item.body.status !== "done" || !sends(row.item.body)) return true
    const left = shown.get(row.item.turn) ?? 0
    if (left === 0) return true
    shown.set(row.item.turn, left - 1)
    return false
  })
}

/** `lines` with the Questions its sub-agents wait on, each before the
 * first line that came later. They join the lines once those are grouped,
 * so one parts no line of work and no sub-agents' group; answered, it is
 * its sub-agent's row's again (ADR 0103, decision 28). */
function withLanesAsks(lines: Line[], state: ThreadState): Line[] {
  let out = lines
  for (const item of state.items) {
    if (!isOpenAsk(item) || !askedByLane(item)) continue
    const later = out.findIndex((line) => (atOf(line) ?? -Infinity) > item.at)
    const line: Line = { kind: "item", item }
    out = out.toSpliced(later < 0 ? out.length : later, 0, line)
  }
  return out
}

/** Whether `item` is a call that still runs, or waits for its Person, in
 * a turn that is `turn`. */
export function going(item: Item, turn?: TurnState): boolean {
  if (item.body.kind !== "tool") return false
  const now = outcome(item.body, turn)
  return now === "running" || now === "waiting"
}

/** `lines` with the calls that still run taken out of their lines of work
 * and put at the end, each a line of its own. */
function callsLast(lines: Line[], turn: TurnState): Line[] {
  const last: Item[] = []
  const kept = lines.flatMap((line): Line[] => {
    if (line.kind === "item" && going(line.item, turn)) {
      last.push(line.item)
      return []
    }
    if (line.kind !== "work") return [line]
    const rest: Item[] = []
    for (const item of line.items) (going(item, turn) ? last : rest).push(item)
    if (rest.length === line.items.length) return [line]
    if (rest.length > 1) return [{ ...line, items: rest }]
    return rest.map((item) => ({ kind: "item", item }))
  })
  return [...kept, ...last.map((item): Line => ({ kind: "item", item }))]
}

/** Whether `row` is work: a tool call or a thought. */
function isWork(line: Line): line is Extract<Row, { kind: "item" }> {
  return line.kind === "item" && isWorkKind(line.item.body.kind)
}

/** Whether `item` is a picture its Agent took of the screen: it is no
 * line of work and stays out of its turn's fold, so its Person sees what
 * the Agent saw without a click (ADR 0155, decision 5). */
function shows(item: Item): boolean {
  return item.body.kind === "tool" && sawScreen(item.body)
}

/** Code in a reply, fenced or in a line: a picture named there is words.
 * `\x60` is the backtick, which the check of the Pane's words reads as a
 * string's start. */
const CODE = /\x60{3}[\s\S]*?(?:\x60{3}|$)|\x60[^\x60\n]*\x60/g

/** Whether `item` is a reply that shows a picture: the Agent showed it to
 * be seen, as it shows a Visual, so it stays out of its turn's fold where
 * the turn's last reply does not hold it (#2361). */
function pictures(item: Item): boolean {
  // Few replies hold one: the cheap look first, as this runs on each fact.
  if (!isReply(item) || !item.body.text.includes("![")) return false
  return PICTURE.test(item.body.text.replace(CODE, ""))
}

/** Whether `item` is a message to another Task that its machine or Person
 * holds, or that came to nothing: its Person may have to act. */
function isStuck({ body }: Item): boolean {
  return (
    body.kind === "sent" &&
    (body.state === "held" ||
      body.state === "refused" ||
      body.state === "undelivered")
  )
}

/** Whether `item` is for its Person to see, though its turn ended silent
 * (#5644). */
export function isToSee(item: Item): boolean {
  return isStuck(item) || shows(item) || pictures(item)
}

/** Whether a Question of the Thread's Agent stands out of its turn's
 * fold: its own with a form, or an App's once answered (#2361, #3439). */
function standsOut(body: QuestionBody): boolean {
  if (byOther(body)) return false
  return byApp(body) ? body.state !== "open" : !!body.form
}

/**
 * The Person's message that only told an Agent their answer, where its
 * Question's line stands in the chat: that line says the answer, once
 * (#3439). One an older engine wrote names no Question, and one the
 * Person changed names none either: each reads as before. One whose
 * Question folds stays, so no fold hides an answer.
 */
function answeredOnce(input: Row[]): Row[] {
  const asked = new Set(
    input.flatMap((row) =>
      row.kind === "item" &&
      row.item.body.kind === "question" &&
      standsOut(row.item.body)
        ? [row.item.id]
        : []
    )
  )
  return input.filter(
    (row) =>
      row.kind !== "item" ||
      row.item.body.kind !== "message" ||
      row.item.body.question === undefined ||
      !asked.has(row.item.body.question)
  )
}

/**
 * What the Agent asked its Person to choose, and what it said before it
 * asked: each Question of its own with a form and its turn's last reply
 * before it, whatever calls lie between, as the one a Harness asks with
 * does, and an App's in its Task (an `ask`, a move) once answered. They
 * stay out of the turn's fold, so what was chosen reads after what it was
 * chosen from (#2361), and once answered its line stands in the chat
 * (#3439). A permission is work's, and a sub-agent's Question its row's.
 * With `inChat` every one that waits stays out, whoever asks, as it is
 * answered in its place.
 */
function asks(lines: Line[], inChat: boolean): Set<string> {
  const ids = new Set<string>()
  const said = new Map<string | undefined, string>()
  for (const line of lines) {
    if (line.kind !== "item") continue
    const { item } = line
    if (isReply(item)) said.set(item.turn, item.id)
    if (inChat && isOpenAsk(item)) ids.add(item.id)
    if (item.body.kind !== "question" || !standsOut(item.body)) continue
    ids.add(item.id)
    // An App's is no answer to what was said before it.
    const before = byApp(item.body) ? undefined : said.get(item.turn)
    if (before !== undefined) ids.add(before)
  }
  return ids
}

/** Whether `line` is an entry that stays out of its turn's fold, or the
 * sub-agents its anchors start. `asked` is what {@link asks} gives. */
function staysOut(line: Line, asked: Set<string>): boolean {
  return (
    line.kind === "subagents" ||
    (line.kind === "item" &&
      (staysKind(line.item.body.kind) ||
        pointsAt(line.item) ||
        shows(line.item) ||
        pictures(line.item) ||
        // What a Person sent into a turn that ran, by Steer: they wrote it
        // to be read (ADR 0170).
        isPersons(line.item) ||
        asked.has(line.item.id)))
  )
}

/** The turn a line belongs to, if any. */
export function turnOf(line: Line): string | undefined {
  switch (line.kind) {
    case "item":
      return line.item.turn
    case "work":
    case "subagents":
      return line.turn
    case "letter":
      return line.item.turn
    case "at-work":
    case "back":
    case "looked":
      return undefined
    default:
      return line.turn.id
  }
}

/** What a run of rows makes once it has two: a line of work, or the
 * sub-agents' group. */
type Run = "work" | "subagents"

function runOf(item: Item): Run | undefined {
  if (shows(item)) return undefined
  if (isWorkKind(item.body.kind)) return "work"
  if (item.body.kind === "subagent") return "subagents"
  return undefined
}

/** A live call and the group it grows into keep the first item's key,
 * so a list opened while the call ran stays open. */
function groupOf(kind: Run, items: Item[]) {
  const first = items[0]
  return { kind, id: `${kind}-${first.id}`, turn: first.turn, items }
}

/** Calls and thoughts in a row from one turn make one line of work, and
 * sub-agents in a row from one turn one group; one alone stays itself. */
function group(input: Row[]): Line[] {
  const lines: Line[] = []
  let run: Item[] = []
  let kind: Run = "work"
  const flush = () => {
    if (run.length === 1) lines.push({ kind: "item", item: run[0] })
    else if (run.length > 1) lines.push(groupOf(kind, run))
    run = []
  }
  for (const row of input) {
    const next = row.kind === "item" ? runOf(row.item) : undefined
    if (row.kind !== "item" || next === undefined) {
      flush()
      lines.push(row)
      continue
    }
    if (run.length > 0 && (next !== kind || run[0].turn !== row.item.turn))
      flush()
    kind = next
    run.push(row.item)
  }
  flush()
  return lines
}

/** A turn folds once it is done or a Person stopped it. One that failed
 * stays open, so its Person sees what went wrong. One stopped says so in
 * its fold, and only there, unless its end says why. */
const FOLDS: ReadonlySet<TurnView["state"]> = new Set(["done", "stopped"])

function fold(
  lines: Line[],
  turns: TurnView[],
  {
    inChat = false,
    stay = [],
    sentFolds = false,
  }: {
    inChat?: boolean
    /** The entries that stay out of it besides, by their IDs. */
    stay?: readonly string[]
    /** What it sent another Task is work of its own (#5644). */
    sentFolds?: boolean
  } = {}
): Line[] {
  const starts = new Map<number, Line>()
  const plans = new Map<number, Line>()
  const gone = new Set<number>()
  const asked = new Set([...asks(lines, inChat), ...stay])
  const isSent = (line: Line) =>
    sentFolds &&
    line.kind === "item" &&
    line.item.body.kind === "sent" &&
    !isStuck(line.item)
  for (const turn of turns) {
    if (!FOLDS.has(turn.state)) continue
    const its = lines.flatMap((line, at) =>
      turnOf(line) === turn.id &&
      line.kind !== "ended" &&
      !(line.kind === "item" && line.item.id === turn.message)
        ? [at]
        : []
    )
    // A Visual stays out, as the turn's message does: the Agent showed it
    // to be seen (ADR 0037), as T3 Code keeps its pages out of a fold.
    const own = its.filter(
      (at) => isSent(lines[at]) || !staysOut(lines[at], asked)
    )
    // The last reply, though it stays out itself, as one with a picture. One
    // that ended silent has none: what it said is of its work (#5390).
    const reply = its.findLast((at) => {
      const line = lines[at]
      return !turn.silent && line.kind === "item" && isReply(line.item)
    })
    // The turn's plan stays out of the fold; one in a reply is a card of
    // its own (ADR 0010, decision 6).
    const items = its.flatMap((at) => {
      const line = lines[at]
      return line.kind === "item" ? [line.item] : []
    })
    const plan = planOf(turn, items)
    const planned = its.find((at) => {
      const line = lines[at]
      return line.kind === "item" && line.item === plan
    })
    if (planned !== undefined && plan && isReply(plan))
      plans.set(planned, { kind: "plan", turn, item: plan })
    const folded = own.filter(
      (at) => (reply === undefined || at < reply) && at !== planned
    )
    // What its Person sent into it parts the fold, so each part reads where
    // it was done: before the message or after it (ADR 0170). One sent
    // after the last reply parts nothing: no work folds there.
    const cuts: { at: number; when: number; id: string }[] = []
    for (const at of its) {
      const line = lines[at]
      if (line.kind !== "item" || !isPersons(line.item)) continue
      if (reply !== undefined && at > reply) continue
      // One that waited before it was sent now keeps when it was written,
      // so its time is held between the cut before it and the turn's end.
      const after = cuts.at(-1)?.when ?? turn.started ?? 0
      const when = Math.min(
        Math.max(line.item.at, after),
        turn.ended ?? Infinity
      )
      cuts.push({ at, when, id: line.item.id })
    }
    const parts = [undefined, ...cuts]
      .map((from, n) => {
        const to = cuts.at(n)
        return {
          from,
          to,
          rows: folded.filter(
            (at) => (!from || at > from.at) && (!to || at < to.at)
          ),
        }
      })
      .filter(({ rows }) =>
        rows.some(
          (at) =>
            lines[at].kind === "work" || isWork(lines[at]) || isSent(lines[at])
        )
      )
    if (parts.length === 0) continue
    for (const [n, { from, to, rows }] of parts.entries()) {
      const started = from?.when ?? turn.started
      const until = to?.when ?? turn.ended
      starts.set(rows[0], {
        kind: "fold",
        id: foldId(turn, from?.id),
        turn,
        lines: rows.flatMap((at) => opened(lines[at])),
        ...(started !== undefined &&
          until !== undefined && { took: until - started }),
        // Only the last part says how the turn ended.
        stopped: turn.state === "stopped" && n === parts.length - 1,
      })
      for (const at of rows) gone.add(at)
    }
    // Its fold says it stopped; what the engine said of why stays in sight
    // under it, as a plan its Person did not approve (#4744).
    if (turn.state === "stopped" && !turn.reason) {
      const ended = lines.findIndex(
        (line) => line.kind === "ended" && line.turn.id === turn.id
      )
      if (ended >= 0) gone.add(ended)
    }
  }
  return lines.flatMap((line, at) => {
    const start = starts.get(at)
    if (start) return [start]
    return gone.has(at) ? [] : [plans.get(at) ?? line]
  })
}

/** A turn that no longer runs or waits, and changed files, says which
 * after the last thing it wrote: its own and its sub-agents' (ADR 0103,
 * decision 8). */
function changed(lines: Line[], state: ThreadState): Line[] {
  const after = new Map<number, Line>()
  const byTurn = new Map<string | undefined, Item[]>()
  for (const item of merged(state.items, state.edits)) {
    const own = byTurn.get(item.turn)
    if (own) own.push(item)
    else byTurn.set(item.turn, [item])
  }
  for (const turn of state.turns) {
    if (turn.state === "running" || turn.state === "queued") continue
    const files = changes(byTurn.get(turn.id) ?? [], turn.id)
    if (files.length === 0) continue
    const last = lines.findLastIndex(
      (line) => line.kind !== "ended" && turnOf(line) === turn.id
    )
    if (last >= 0) after.set(last, { kind: "changes", turn, files })
  }
  return lines.flatMap((line, at) => {
    const card = after.get(at)
    return card ? [line, card] : [line]
  })
}

/** A line of work as a fold lists it: each of its calls and thoughts. */
function opened(line: Line): Line[] {
  return line.kind === "work"
    ? line.items.map((item) => ({ kind: "item", item }))
    : [line]
}

/** What a line of work opens to. A running turn's lone running command
 * with nothing else to show opens directly. Keep the list for output,
 * even when a page left that output for the call to read as it opens. */
export function workDetails(
  line: Extract<Line, { kind: "work" | "fold" }>
): Line[] | string {
  if (line.kind === "work") return opened(line)
  const call = line.live?.doing
  const only = line.lines.length === 1 ? line.lines[0] : undefined
  const tool = only?.kind === "item" ? only.item.body : undefined
  if (
    call?.kind === "calling" &&
    tool?.kind === "tool" &&
    tool.tool === "execute" &&
    !tool.output &&
    !tool.more &&
    tool.content.length === 0
  ) {
    const command = call.said.command ?? call.said.subject
    if (command) return command
  }
  return line.lines
}

/** The key of a turn's fold, or of the part of it after `from`, what its
 * Person sent into it: its live line has the last part's. */
const foldId = (turn: TurnView, from?: string) =>
  from ? `fold-${turn.id}-${from}` : `fold-${turn.id}`

/** The turn that runs says so at its live edge, after the last thing of
 * it in sight, or else the message that asked for it. All its work so
 * far, from the first step, is in that one line, in the order it
 * happened: no row of work stands over or between its words, so nothing
 * over the last words moves as it ends (#5716). A picture, a Question or
 * a card keeps its own place. */
function working(
  input: Line[],
  turn: TurnView,
  now: Doing | undefined
): Line[] {
  const works = (line: Line) =>
    turnOf(line) === turn.id &&
    (line.kind === "work" ||
      (line.kind === "item" && runOf(line.item) === "work"))
  const steps: Line[] = []
  const lines: Line[] = []
  for (const line of input)
    if (works(line)) steps.push(...opened(line))
    else lines.push(line)
  const last = lines.findLastIndex((line) => turnOf(line) === turn.id)
  const message = lines.findIndex(
    (line) =>
      (line.kind === "item" || line.kind === "letter") &&
      line.item.id === turn.message
  )
  const after = Math.max(last, message)
  const at = after >= 0 ? after + 1 : lines.length
  const live: Live = { turn, ...(now && { doing: now }) }
  // What its Person sent into it before its last words parts its fold at
  // the end (`fold`): the live line has the key of the last part, which
  // takes its place.
  const mine = (line: Line): line is Extract<Line, { kind: "item" }> =>
    line.kind === "item" && line.item.turn === turn.id
  const reply = lines.findLastIndex((line) => mine(line) && isReply(line.item))
  const cut = lines.findLast(
    (line, index): line is Extract<Line, { kind: "item" }> =>
      mine(line) &&
      isPersons(line.item) &&
      line.item.id !== turn.message &&
      (reply < 0 || index < reply)
  )
  const row: Line =
    steps.length > 0
      ? {
          kind: "fold",
          id: foldId(turn, cut?.item.id),
          turn,
          lines: steps,
          stopped: false,
          live,
        }
      : { kind: "working", ...live }
  return lines.toSpliced(at, 0, row)
}

/** Sub-agents or a Crew at work with no turn that runs say so at the
 * Thread's end, with no clock (ADR 0103, decision 19): the Crew first. */
function stillAtWork(lines: Line[], state: ThreadState, short: string): Line[] {
  const crew = afterCrew(state.crews, short)
  if (crew) return [...lines, { kind: "at-work", ...crew }]
  const after = afterWords(state.subagents, short)
  return after ? [...lines, { kind: "at-work", ...after }] : lines
}

/** When a line's first entry came, where that is known. */
function atOf(line: Line): number | undefined {
  switch (line.kind) {
    case "item":
    case "plan":
    case "letter":
      return line.item.at
    case "looked":
      return line.wakes[0]?.opener?.at ?? line.wakes[0]?.turn.started
    case "work":
    case "subagents":
      return line.items[0]?.at
    case "fold":
      return line.lines[0] && atOf(line.lines[0])
    case "ended":
      return line.turn.ended
    default:
      return undefined
  }
}

/**
 * A Crew, or a direct sub-agent, that ended after its turn had says so
 * where it ended (ADR 0103, decision 19): a Crew Claude went on with in
 * the place of that turn's "went on by itself", which the line says
 * after it; else before the first line that came later. One that ended
 * within its turn says it on its card or its row alone.
 */
function cameBack(lines: Line[], state: ThreadState, short: string): Line[] {
  const turns = new Map(state.turns.map((turn) => [turn.id, turn]))
  // A turn on no page read yet ended before what is (#5307).
  const read = state.earlier === undefined ? undefined : state.items[0]?.at
  const after = (turn: string, ended: number | undefined) => {
    const its = turns.has(turn) ? turns.get(turn)?.ended : read
    return ended !== undefined && its !== undefined && its < ended
  }
  const backs: { at: number; line: Line; replaces?: string }[] = []
  for (const crew of state.crews) {
    // A Lost one says so on its card, which offers to go on: Claude
    // goes on with nothing by itself.
    if (!CREW_BACK.has(crew.state) || !after(crew.turn, crew.ended)) continue
    const said = endedWords(crew, short)
    const went =
      crew.went_on === undefined ? undefined : turns.get(crew.went_on)
    backs.push({
      at: crew.ended!,
      line: { kind: "back", id: `back-${crew.id}`, ...said },
      ...(went && { replaces: went.message }),
    })
  }
  for (const lane of direct(state.subagents)) {
    if (!BACK[lane.state] || !after(lane.turn, lane.ended)) continue
    const words = `${labelOf(lane, siblingsOf(lane, state.subagents))} ${BACK[lane.state]}`
    backs.push({
      at: lane.ended!,
      line: { kind: "back", id: `back-${lane.id}`, words },
    })
  }
  if (backs.length === 0) return lines
  let out = lines
  for (const back of backs.sort((a, b) => a.at - b.at)) {
    const at = back.replaces
      ? out.findIndex(
          (line) => line.kind === "item" && line.item.id === back.replaces
        )
      : -1
    if (at >= 0) {
      out = out.toSpliced(at, 1, back.line)
      continue
    }
    const later = out.findIndex((line) => (atOf(line) ?? -Infinity) > back.at)
    out = out.toSpliced(later < 0 ? out.length : later, 0, back.line)
  }
  return out
}

/** How a sub-agent that ended after its turn says it did; a Lost one
 * says it on its row alone. */
const BACK: Partial<Record<Subagent["state"], string>> = {
  done: "finished",
  failed: "failed",
  stopped: "stopped",
}

/** The ends of a Crew that come back after its turn. */
const CREW_BACK: ReadonlySet<Crew["state"]> = new Set(["done", "failed"])

/** What the turn that runs does now, as its live line says after how
 * long it has worked. */
export type Doing =
  /** A Question of it waits for the Person. */
  | { kind: "asking" }
  /** Its sub-agents work: "3 sub-agents at work", "Waiting on Explore". */
  | { kind: "subagents"; words: string }
  /** A call runs, since `since` (ms since the epoch). */
  | { kind: "calling"; said: Words; since: number }
  | { kind: "thinking" }

/** What `turn` does now: it waits on its Person while a Question of it is
 * open, or else on the sub-agents it started, whatever it called itself,
 * as Codex's `wait` (ADR 0103, decision 19), or else what it did last,
 * while that still goes. Sub-agents an earlier turn left at work are not
 * its: the Harness takes a new turn while they work on. Nor is a
 * sub-agent's Question: the sub-agent's row says what it asks (decision
 * 28). */
export function doing(state: ThreadState, turn: TurnView): Doing | undefined {
  const own = state.items.filter(
    (item) => item.turn === turn.id && !askedByLane(item)
  )
  if (own.some(isOpenAsk)) return { kind: "asking" }
  const words =
    duringWords(state.subagents.filter((lane) => lane.turn === turn.id)) ??
    duringCrew(state.crews, turn.id)
  if (words) return { kind: "subagents", words }
  const last = own.at(-1)
  if (last?.body.kind === "thought") return { kind: "thinking" }
  if (last?.body.kind !== "tool") return undefined
  const now = outcome(last.body, turn.state)
  return now === "running"
    ? { kind: "calling", said: said(last.body, now), since: last.at }
    : undefined
}

/** The tool calls that wait for their Person: in each turn with a
 * Question of the Agent's own open, its latest call that has not started.
 * A sub-agent's Question waits on a call of its own lane. */
export function awaiting(state: ThreadState): Set<string> {
  const asking = new Set(
    state.items.flatMap((item) =>
      isOpenAsk(item) && item.body.sub === undefined ? [item.turn] : []
    )
  )
  const calls = new Map<string | undefined, string>()
  for (const item of state.items)
    if (
      asking.has(item.turn) &&
      item.body.kind === "tool" &&
      item.body.status === "pending"
    )
      calls.set(item.turn, item.id)
  return new Set(calls.values())
}

/** How long each thought took, in ms, where that is known: until the next
 * thing its turn did, or until the turn ended. */
export function thoughtTimes(state: ThreadState): Map<string, number> {
  const ends = new Map(
    state.turns.flatMap((turn) =>
      turn.ended === undefined ? [] : [[turn.id, turn.ended] as const]
    )
  )
  const took = new Map<string, number>()
  // From the end, so each item knows when the next of its turn began.
  const next = new Map<string, number>()
  for (const item of state.items.toReversed()) {
    if (item.turn === undefined) continue
    if (item.body.kind === "thought") {
      const end = next.get(item.turn) ?? ends.get(item.turn)
      if (end !== undefined) took.set(item.id, Math.max(0, end - item.at))
    }
    next.set(item.turn, item.at)
  }
  return took
}

/** What a run of work did, as a Person reads it (ADR 0058, decision 4):
 * "ran 3 commands (1 failed), edited 2 files", and the lines it changed. */
export type Did = {
  /** Each kind of thing it did, in words, and how many of those failed. */
  kinds: { words: string; failed: number }[]
  added: number
  removed: number
}

/**
 * What `items` did in a turn that is `turn`: every kind of call that acts,
 * commands, edits, deletes and moves; or else the two it did most of those
 * that look; or else that it thought. In the turn that runs, a call counts
 * once it has ended: the live line says what goes on.
 */
export function did(items: Item[], turn?: TurnState): Did {
  const counts = new Map<Kind, { count: number; failed: number }>()
  const edited = new Set<string>()
  const add = (kind: Kind, failed: boolean, by = 1) => {
    const was = counts.get(kind) ?? { count: 0, failed: 0 }
    counts.set(kind, {
      count: was.count + by,
      failed: was.failed + (failed ? 1 : 0),
    })
  }
  const ended: Item[] = []
  for (const item of items) {
    if (item.body.kind === "thought") add("think", false)
    if (item.body.kind !== "tool") continue
    if (turn === "running" && going(item, turn)) continue
    ended.push(item)
    const kind = item.body.tool
    const failed = outcome(item.body, turn) === "failed"
    add(kind, failed, kind === "edit" ? fresh(item.body, edited) : 1)
  }
  const acts = ACTS.filter((kind) => counts.has(kind))
  // The most first; a tie keeps the order the Agent did them in.
  const looks = [...counts.keys()]
    .filter((kind) => LOOKS.includes(kind))
    .sort((a, b) => counts.get(b)!.count - counts.get(a)!.count)
    .slice(0, 2)
  const named: readonly Kind[] =
    acts.length > 0
      ? acts
      : looks.length > 0
        ? looks
        : counts.has("think")
          ? ["think"]
          : []
  // The lines changed, as the turn's changed files count them.
  const own = ended[0]?.turn
  return {
    kinds: named.map((kind) => {
      const { count, failed } = counts.get(kind)!
      return { words: DID[kind](count), failed }
    }),
    ...total(own === undefined ? [] : changes(ended, own)),
  }
}

/** How many files an edit changed that no edit before it did; one, when
 * it says none. */
function fresh(tool: Tool, edited: Set<string>): number {
  const paths = tool.content.flatMap((part) =>
    part.kind === "diff" ? [part.path] : []
  )
  if (paths.length === 0) return 1
  const added = paths.filter((path) => !edited.has(path))
  for (const path of added) edited.add(path)
  return added.length
}

/** "Ran 3 commands (1 failed), edited 2 files": a run of work's kinds as
 * one plain sentence, as a screen reader or a test reads it. */
export function didWords({ kinds }: Did): string {
  return kinds
    .map(({ words, failed }) =>
      failed ? `${words} (${failed} failed)` : words
    )
    .join(", ")
}

type Kind = ToolKind

/** Calls that change something, each named. */
const ACTS: readonly Kind[] = ["execute", "edit", "delete", "move"]
/** Calls that look, named when none acted. */
const LOOKS: readonly Kind[] = ["read", "search", "fetch", "other"]

const DID: Record<Kind, (count: number) => string> = {
  execute: (n) => (n === 1 ? "ran a command" : `ran ${n} commands`),
  read: (n) => (n === 1 ? "read a file" : `read ${n} files`),
  edit: (n) => (n === 1 ? "edited a file" : `edited ${n} files`),
  delete: (n) => (n === 1 ? "deleted a file" : `deleted ${n} files`),
  move: (n) => (n === 1 ? "moved a file" : `moved ${n} files`),
  search: (n) => (n === 1 ? "searched once" : `searched ${n} times`),
  fetch: (n) => (n === 1 ? "fetched a page" : `fetched ${n} pages`),
  think: (n) => (n === 1 ? "thought" : `thought ${n} times`),
  other: (n) => (n === 1 ? "used a tool" : `used ${n} tools`),
}

/** The items a fold or a line of work holds, its calls and thoughts. */
export function workOf(lines: Line[]): Item[] {
  return lines.flatMap((line) =>
    line.kind === "work" ? line.items : isWork(line) ? [line.item] : []
  )
}

/** What a folded turn says about itself. One whose end says why it
 * stopped may not be its Person's Stop, as a plan they did not approve
 * (#4744): it says only that it stopped, and its end the rest, also of a
 * Stop its Harness did not answer in time. */
export function foldTitle({
  took,
  stopped,
  turn,
}: Pick<Line & { kind: "fold" }, "took" | "stopped"> & {
  turn?: Pick<TurnView, "reason">
}): string {
  const time = took === undefined ? undefined : duration(took)
  if (stopped && turn?.reason) return time ? `Stopped after ${time}` : "Stopped"
  if (stopped) return time ? `You stopped after ${time}` : "You stopped it"
  return time ? `Worked for ${time}` : "Worked"
}
