/** A Thread's transcript: its entries and lines, in the scroller that
 * follows the live edge (ADR 0058, ADR 0091). A sub-agent's Pane draws its
 * lane with it (ADR 0103, decision 21). */
import {
  type CSSProperties,
  useCallback,
  useEffect,
  useMemo,
  useRef,
} from "react"
import type { Item, Subagent, SubagentId } from "@banda/contract/agents"
import {
  MessageScroller,
  MessageScrollerButton,
  MessageScrollerContent,
  MessageScrollerItem,
  MessageScrollerProvider,
  MessageScrollerViewport,
} from "@banda/ui/components/message-scroller"
import { Spinner } from "@banda/ui/components/spinner"
import { useNow } from "@banda/ui/hooks/use-now"
import {
  Trace,
  TraceIcon,
  TraceLine,
  TraceTitle,
} from "@banda/ui/components/trace"
import { type Known, NOTHING_KNOWN } from "@banda/ui/lib/prompt"
import { cn } from "@banda/ui/lib/utils"
import { ArrowDownIcon, ClockIcon } from "lucide-react"
import { ArcAway, useAway } from "./ArcAway"
import { CHAT } from "./chat-layout"
import { isOpenAsk } from "./asks"
import {
  isCut,
  isPersons,
  pointsAt,
  type Listing,
  threadOf,
  working,
} from "./state"
import { isOwn } from "./arc-chat"
import { type QueueActions, steerable, type Waiting } from "./queued"
import { isWorkKind } from "../entries/kinds"
import type { Asker } from "../entries/parts/Brief"
import { Writer } from "../entries/parts/Messages"
import { namesSubagent } from "../entries/parts/messageText"
import type { EntryFacts, SubagentRow } from "../entries/types"
import { modelNow } from "../composer/picker"
import type { Lanes } from "./findIn"
import type { Followed } from "./live-thread"
import { askerOf, byId, byLabel, rowOf } from "./subagents"
import { laneTimeline, type Line, timeline, turnOf } from "./timeline"
import {
  cameOf,
  factsOf,
  type Known as KnownFacts,
  knownOf,
} from "./entry-facts"
import { key, LineOf } from "../lines"
import type { LineFacts } from "../lines/types"
import { Queue } from "./Queue"
import { PEEK, ScrollPlace } from "./ScrollPlace"
import { Minimap } from "./Minimap"
import { useThreadAround } from "./context"
import { Earlier } from "./Earlier"
import type { Moves } from "./moves"

/** A row a step of the Plan led to (`place.ts`, its `data-marked`): a
 * faint fill, which fades as the mark goes. The scroller contains each
 * row's paint. Leave room for the first letter, the actions just outside
 * the text column and their focus rings. */
const MARKED =
  "rounded-control [overflow-clip-margin:var(--chat-gutter)] transition-colors duration-500 data-marked:bg-foreground/5 motion-reduce:transition-none"

/** A Listing with no other Thread, as a sub-agent's Pane has: its
 * messages are its own. */
const NO_WRITERS: Listing = { threads: new Map() }

/** No messages that wait, as in a sub-agent's Pane. */
const NO_WAITS: Waiting[] = []

/** A queue there is none of: a sub-agent's Pane sends nothing. */
const NO_QUEUE: QueueActions = {
  onSendNow: () => {},
  onEdit: async () => false,
  onRemove: () => {},
  onContinue: () => {},
  onEditing: () => {},
}

/** A Thread's transcript; a sub-agent's Pane, which sends nothing and
 * finds nothing, gives none of what it may leave out. */
export function Transcript({
  discussion,
  forYou = false,
  finding = "",
  state,
  waits = NO_WAITS,
  name,
  short,
  queue = NO_QUEUE,
  writers = NO_WRITERS,
  answering = false,
  escStops = false,
  moves,
  whenBack,
  lane,
  folder,
  said = NOTHING_KNOWN,
}: {
  /** The commands and skills its Harness has, which a Person's message
   * shows as chips. */
  said?: Known
  /** The Threads whose Agents wrote to it. */
  writers?: Listing
  /** Whether a command is on its way; what acts waits for it. */
  answering?: boolean
  /** The composer's Esc stops its turn, for the turn's line to say. */
  escStops?: boolean
  /** The Thread waits for its Person: a Question, or a plan. */
  forYou?: boolean
  /** What an empty discussion of the pinned Question says. */
  discussion?: string
  /** What the Person looks for in it, if anything. */
  finding?: string
  state: Followed
  /** The messages that wait, from {@link waiting}. */
  waits?: Waiting[]
  name: string
  /** Its Harness's short name, "Claude", who sets its sub-agents to work. */
  short: string
  queue?: QueueActions
  /** Where the Thread may move, for a limit's card. */
  moves?: Moves
  /** The messages that wait for its machine, last (ADR 0105). */
  whenBack?: React.ReactNode
  /** A sub-agent's lane, read only in its own Pane, `state` holding it as
   * a turn for each time it was set to work (ADR 0103, decisions 21 and
   * 25): its brief first, its lines with no clock, its own place to come
   * back to, nothing to fork or edit, and the rows of the sub-agents it
   * started, set to work by it, `short`. What its parent wrote to it
   * after the brief shows under `wrote`'s words (decision 25). */
  lane?: { id: SubagentId; brief: React.ReactNode; wrote?: Asker }
  /** The folder it works in, whole, its files named from: its Copy's or
   * its Project's (`useWorkFolder`). */
  folder?: string | undefined
}) {
  const { arc, project, host, thread, reader, acts, clock } = useThreadAround()
  const gone = useAway(project, host)
  const away = arc ? gone : undefined
  // What is looked for is looked for in the whole Thread: what comes
  // before the entries held is read, in one read (P4-1), and with it the
  // calls a page cut (P4-1a-2).
  const { readEarlier } = acts
  const unread =
    finding !== "" && (state.earlier !== undefined || state.items.some(isCut))
  useEffect(() => {
    if (unread) void readEarlier?.(true)
  }, [unread, readEarlier])
  // Its Later, to put it off until a usage limit's reset (ADR 0074).
  const later = writers.own?.later
  // Its own words are its Agent's: another Task's message is none of them.
  const { self } = writers
  const turn = working(state)
  const ofLane = lane !== undefined
  // In the new window each Question stands where it was asked (ADR 0199).
  const lines = useMemo(
    () =>
      ofLane ? laneTimeline(state) : timeline(state, short, { self, arc }),
    [state, short, ofLane, self, arc]
  )
  const last = state.items.at(-1)
  // Its sub-agents, and the model it runs on, which their rows name only
  // when theirs is another (ADR 0103, decision 15).
  const model = useMemo(
    () => modelNow(state.settings, state.offer.options),
    [state.settings, state.offer.options]
  )
  const lanes = useMemo<Lanes>(
    () => ({ byId: byId(state.subagents), model }),
    [state.subagents, model]
  )
  // A working row's time moves by the minute, as the sidebar's ages do;
  // only the live line counts the seconds (ADR 0103, decision 20).
  const now = useNow(
    MINUTE,
    state.subagents.some((lane) => !lane.ended)
  )
  const top = lane?.id
  const rows = useMemo(
    () => rowsOf(state, lanes, short, now, top),
    [state, lanes, short, now, top]
  )
  // The sub-agents a Person's message names as chips (ADR 0103, decision
  // 25).
  const about = useMemo(() => byLabel(state.subagents), [state.subagents])
  // What a Person's message's words are chips of, read again only when a
  // label or what the Harness has changes, not as a sub-agent works.
  const labels = [...about.keys()].join("\n")
  const told = useMemo(
    () => ({ ...said, subagents: new Set(labels ? labels.split("\n") : []) }),
    [said, labels]
  )
  // A message to a sub-agent after its brief: in its own Pane who wrote
  // it, elsewhere the label of the one it went to. A Question names who
  // asked, as its card does.
  const subagentFacts = useCallback(
    (
      item: Item
    ): Pick<EntryFacts, "about" | "known" | "to" | "wrote" | "agent"> => {
      const { body } = item
      if (body.kind === "question") return { agent: short }
      if (body.kind === "message")
        return item.author.kind !== "person"
          ? {}
          : namesSubagent(body.text)
            ? { known: told, about }
            : { known: told }
      if (body.kind !== "messaged") return {}
      if (lane && body.subagent === lane.id) return { wrote: lane.wrote }
      const to = askerOf(body.subagent, state.subagents)
      return to === undefined ? {} : { to }
    },
    [about, told, lane, state.subagents, short]
  )
  // What the Thread knows that its lines show (ADR 0091, decision 3).
  const known = useMemo(() => knownOf(state, self), [state, self])
  const crews = useMemo(
    () => new Map(state.crews.map((crew) => [crew.id, crew])),
    [state.crews]
  )
  const of = useMemo(
    () => factsOf(known, writers, rows, subagentFacts, crews),
    [known, writers, rows, subagentFacts, crews]
  )
  // Kept while the lines are: a time's words cost more than its row, and a
  // Thread hidden or shown with its lines as they were asks for none (#5785).
  const besides = useMemo(
    () =>
      lines.map((line, index) =>
        besideTime(lines[index - 1], line, known, clock)
      ),
    [lines, known, clock]
  )
  // An Arc's fold with little in it, by its place among the lines.
  const brief = (index: number) =>
    arc && isShort(lines[index]!, lines[index - 1], self)
  const facts: LineFacts = {
    of,
    turnState: known.turnState,
    finding,
    lanes,
    name,
    harness: state.harness,
    closed: writers.closed !== undefined,
    answering,
    escStops,
    later,
    moves,
    folder,
  }
  const forkedFrom = useMemo(
    () => state.forkedFrom && threadOf(writers, state.forkedFrom),
    [writers, state.forkedFrom]
  )
  const viewport = useRef<HTMLDivElement>(null)
  const messages = lines.flatMap((line) =>
    line.kind === "item" && isPersons(line.item) && line.item.body.text
      ? [{ id: line.item.id, text: line.item.body.text }]
      : []
  )
  // Rows come after the lines: the last line is then not the last row.
  // Said here, not asked of the page with `:has`: every row was asked
  // again at each row a Thread gained (#2448).
  const lastRow =
    turn?.state === "queued" || waits.length > 0 || Boolean(whenBack) || away
      ? undefined
      : lines.at(-1)
  return (
    <MessageScrollerProvider
      autoScroll
      defaultScrollPosition="end"
      scrollPreviousItemPeek={PEEK}
    >
      <MessageScroller overlay>
        <MessageScrollerViewport
          ref={viewport}
          aria-label={ofLane ? `Sub-agent ${short}` : `Task with ${name}`}
        >
          <MessageScrollerContent
            data-chat="talk"
            className={cn(
              CHAT.log,
              // The composer has the Thread's whole width. Here the
              // scrollbar already takes part of the right gutter, zero
              // for an overlay scrollbar. Keep both text edges aligned.
              "max-w-[calc(var(--chat-column)-var(--chat-scrollbar))] pr-[calc(var(--chat-gutter)-var(--chat-scrollbar))] [--chat-scrollbar:calc(100cqw_-_100%)]"
            )}
          >
            {state.earlier !== undefined && (
              <MessageScrollerItem key="earlier">
                <Earlier before={state.earlier} />
              </MessageScrollerItem>
            )}
            {lane?.brief && (
              <MessageScrollerItem key="brief">
                {lane.brief}
              </MessageScrollerItem>
            )}
            {state.sideOf !== undefined &&
              state.earlier === undefined &&
              (!discussion || !state.turns.length) && (
                <MessageScrollerItem key="side-of">
                  <p className="text-center text-meta text-balance text-muted-foreground">
                    {discussion ??
                      "Knows the Task up to here. What you say here stays out of the main chat."}
                  </p>
                </MessageScrollerItem>
              )}
            {forkedFrom && state.earlier === undefined && (
              <MessageScrollerItem key="forked-from">
                <Writer
                  thread={forkedFrom}
                  says="Forked from"
                  onOpen={acts.openThread}
                />
              </MessageScrollerItem>
            )}
            {lines.map((line, index) => (
              <MessageScrollerItem
                key={key(line)}
                messageId={
                  line.kind === "item" || line.kind === "letter"
                    ? line.item.id
                    : undefined
                }
                // A message the Person sends moves near the top, and the
                // reply grows below it, as in T3 Code. A Question asked for
                // them from a terminal and a request for a draft are
                // actions. Keep the discussion above the draft in view.
                scrollAnchor={
                  line.kind === "item" &&
                  line.item.author.kind === "person" &&
                  line.item.body.kind !== "question" &&
                  !(line.item.body.kind === "message" && line.item.body.draft)
                }
                style={besides[index]}
                className={cn(
                  // The row a step of the Plan leads to is marked a moment
                  // (`place.ts`).
                  MARKED,
                  // A Question's card lights itself.
                  line.kind === "item" &&
                    isOpenAsk(line.item) &&
                    "data-marked:bg-transparent",
                  besides[index] &&
                    cn(BESIDE_ACTIONS, acts.reply ? LEAVES_ALL : LEAVES_TWO),
                  brief(index) && SHORT,
                  line !== lastRow &&
                    talkRoom(line, lines[index + 1], known, brief(index))
                )}
              >
                <LineOf line={line} facts={facts} />
              </MessageScrollerItem>
            ))}
            {turn?.state === "queued" && (
              <MessageScrollerItem key="getting-ready">
                <Trace>
                  {state.now === "restarts" ? (
                    // The engine drains before a restart: the turn waits,
                    // and nothing gets ready (ADR 0086, decision 6).
                    <TraceLine status="pending">
                      <TraceIcon>
                        <ClockIcon />
                      </TraceIcon>
                      <TraceTitle>Waits for the restart</TraceTitle>
                    </TraceLine>
                  ) : (
                    <TraceLine status="running">
                      <TraceIcon>
                        <Spinner className="motion-reduce:animate-none" />
                      </TraceIcon>
                      <TraceTitle>{`${name} is getting ready…`}</TraceTitle>
                    </TraceLine>
                  )}
                </Trace>
              </MessageScrollerItem>
            )}
            {away && (
              <MessageScrollerItem key="away">
                <ArcAway
                  name={writers.own?.title ?? name}
                  since={away.since}
                  project={project}
                  thread={thread}
                />
              </MessageScrollerItem>
            )}
            {waits.length > 0 && (
              <MessageScrollerItem key="waiting">
                <Queue
                  waiting={waits}
                  held={state.held}
                  steerable={steerable(state)}
                  now={state.now}
                  name={name}
                  busy={answering}
                  reader={reader}
                  writers={writers}
                  onOpenThread={acts.openThread}
                  {...queue}
                />
              </MessageScrollerItem>
            )}
            {whenBack && (
              <MessageScrollerItem key="when-back">
                {whenBack}
              </MessageScrollerItem>
            )}
          </MessageScrollerContent>
        </MessageScrollerViewport>
        {/* Match the composer even when the Plan shifts the column left. */}
        <div className={CHAT.end}>
          <ScrollToEnd queued={waits.length} forYou={forYou} />
        </div>
        <Minimap messages={messages} viewport={viewport} />
        <ScrollPlace
          thread={lane?.id ?? thread}
          viewport={viewport}
          last={last?.id}
          earlier={
            state.earlier !== undefined && readEarlier
              ? { before: state.earlier, read: readEarlier }
              : undefined
          }
        />
      </MessageScroller>
    </MessageScrollerProvider>
  )
}

/** A line of a turn that closes on its reply (its fold, and any
 * other line of the turn after a reply) stands in the row the reply's
 * actions take, which are at that row's end (#5597): only its words, its
 * list and what it has to press, as a call's pictures, take the pointer.
 * Its words leave that row's end to the actions, however narrow the Task. */
const BESIDE_ACTIONS =
  "pointer-events-none [&_[data-slot*=collapsible-]]:pointer-events-auto [&_:is(a,button)]:pointer-events-auto"
/** That end's width beside the gutters: the time (`--time`), copy and
 * fork; with several people, reply and react too. */
const LEAVES_TWO =
  "[&_[data-quiet-words]]:max-w-[calc(100cqw-var(--spacing)*32-var(--time))]"
const LEAVES_ALL =
  "[&_[data-quiet-words]]:max-w-[calc(100cqw-var(--spacing)*46-var(--time))]"

/** Work under a minute that changed no file, in ms (#5644). */
const BRIEF = 60_000

/** Whether `line` is an Arc's fold with so little in it that it shows only
 * beside its words' actions, which come as it does. */
function isShort(line: Line, before: Line | undefined, self?: string) {
  return (
    line.kind === "fold" &&
    !line.stopped &&
    line.took !== undefined &&
    line.took < BRIEF &&
    !line.lines.some((one) => one.kind === "changes") &&
    before?.kind === "item" &&
    isOwn(before.item, self)
  )
}

/** A line in its place, seen as the actions of the words before it are:
 * with the pointer or the focus there, always on a touch screen, and while
 * it is open. */
const SHORT =
  "opacity-0 transition-opacity focus-within:opacity-100 hover:opacity-100 has-[[aria-expanded=true]]:opacity-100 pointer-coarse:opacity-100 motion-reduce:transition-none [:focus-within+&]:opacity-100 [:hover+&]:opacity-100"

/** The room after a line of the talk, which keeps two gaps (#5698):
 * 8 px between the lines of one turn, so a grey line stands close to the
 * reply it belongs to, above it as what opened its turn and below it as
 * its fold ({@link asTalk}); and 24 px between turns, whoever speaks, a
 * message of its Person's being a turn of their own; and 12 px under a
 * card, whatever of its turn comes next. A message's row ends
 * with the room of its actions, 24 px, which counts in its gap. A `short`
 * fold shows only under the pointer and takes no room: it appears inside
 * the 24 px after its words. */
function talkRoom(
  line: Line,
  next: Line | undefined,
  known: KnownFacts,
  short: boolean
) {
  const { live } = known
  const close = arcClose(line, next, known)
  if (line.kind === "item" && line.item.body.kind === "message") {
    // Under a reply still written, its turn's line stands where its fold
    // will, 8 px under the words: nothing moves as the turn ends.
    if (line.item === live && close && next && grey(next)) return "-mb-4"
    // A Question's own words have no actions, nor has a reply still
    // written; what follows a Question's in its turn stands 16 px off.
    if (pointsAt(line.item)) return persons(next) ? undefined : "-mb-2"
    if (line.item === live) return undefined
    // Asking for a draft answer is a line with no actions, over its reply.
    if (line.item.body.draft) return "-mb-4"
    // A grey line that closes on it stands in its actions' row, at the
    // row's start, the actions at its end, drawn 4 px down so that their
    // middles are one ({@link besideActions}): in the layout they end with
    // the line, so nothing moves as the turn ends. What else follows it in
    // its turn, as more words or a card, keeps that row clear.
    return close && next && grey(next)
      ? "-mb-10 [&_[data-slot=message-meta]]:translate-y-1 [&_[data-slot=message-meta]]:self-end"
      : "-mb-6"
  }
  // A Question's card is no line of its fold: it stands a turn's gap off.
  const asksNext =
    line.kind === "fold" && next?.kind === "item" && isOpenAsk(next.item)
  if (short) return "-mb-6"
  if (!close || asksNext) return undefined
  return isCard(line) ? "-mb-3" : "-mb-4"
}

/** Whether `line`, no message, is a card: a thing in the talk with a fill
 * of its own. */
const isCard = (line: Line) =>
  line.kind === "plan" ||
  line.kind === "changes" ||
  (line.kind === "item" && !grey(line) && line.item.body.kind !== "notice")

type Said = Extract<Line, { kind: "item" }>

/** Whether `line` is words someone said. */
const said = (line: Line | undefined): line is Said =>
  line?.kind === "item" &&
  line.item.body.kind === "message" &&
  !pointsAt(line.item)

/** Whether `line` is words of the Thread's Person. */
const persons = (line: Line | undefined) => said(line) && isPersons(line.item)

/** Whether `line` and `next` are lines of one turn, which
 * stand 8 px apart: what opened a turn and its first words, or two
 * lines of the turn; never across a message of its Person's. */
function arcClose(line: Line, next: Line | undefined, known: KnownFacts) {
  const turn = turnOf(line)
  const opened =
    (line.kind === "letter" && line.came) ||
    (line.kind === "item" && cameOf(known, line.item))
  return (
    !persons(line) &&
    !persons(next) &&
    (opened
      ? said(next)
      : turn !== undefined && next !== undefined && turn === turnOf(next))
  )
}

/** Whether `line` is one of the grey lines of a turn's work: words
 * at the talk's left edge, which take the pointer only on themselves. */
const grey = (line: Line) =>
  line.kind === "fold" ||
  line.kind === "work" ||
  line.kind === "working" ||
  line.kind === "at-work" ||
  line.kind === "back" ||
  (line.kind === "item" &&
    (isWorkKind(line.item.body.kind) || line.item.body.kind === "sent"))

/** Whether `line` stands in the row of the actions of `before`, a
 * finished reply of its turn ({@link talkRoom} draws it 8 px under the
 * reply's words). */
function besideActions(before: Said, line: Line, known: KnownFacts) {
  return (
    grey(line) && before.item !== known.live && arcClose(before, line, known)
  )
}

/** How wide the time is that ends the actions of the reply `before`, where
 * `line` stands in their row ({@link BESIDE_ACTIONS}); else none. */
const besideTime = (
  before: Line | undefined,
  line: Line,
  known: KnownFacts,
  clock: (at: number) => string
): CSSProperties | undefined =>
  said(before) && besideActions(before, line, known)
    ? ({ "--time": `${clock(before.item.at).length}ch` } as CSSProperties)
    : undefined

const MINUTE = 60_000

/** Each row as it was last drawn, by its sub-agent's record: a row that
 * says the same keeps its object, so only one that changed draws again
 * (ADR 0088, decision 9). */
const drawn = new WeakMap<Subagent, SubagentRow>()

/** What a row says, to tell whether it says something else. */
const wording = (row: SubagentRow) => JSON.stringify([row.said, row.asker])

/** The row of each sub-agent the Thread shows, the ones no sub-agent
 * started (ADR 0103, decision 16), or in a sub-agent's Pane the ones `top`
 * started, one level down, by its ID, as the Thread words it: set to work
 * by `short`, its Harness or that sub-agent, its parent's model the
 * Thread's, at `now`. */
function rowsOf(
  state: Followed,
  lanes: Lanes,
  short: string,
  now: number,
  top?: SubagentId
): Map<SubagentId, SubagentRow> {
  return new Map(
    state.subagents
      .filter((lane) => lane.parent === top)
      .map((lane) => {
        const row: SubagentRow = {
          lane,
          said: rowOf(lane, {
            lanes: state.subagents,
            heard: state.heard,
            items: state.items,
            parentModel: lanes.model,
            now,
          }),
          asker: short,
        }
        const was = drawn.get(lane)
        if (was && wording(was) === wording(row)) return [lane.id, was]
        drawn.set(lane, row)
        return [lane.id, row]
      })
  )
}

/** The button to the end of the Thread, once it is scrolled up: a round
 * ↓ that floats as the chat's popups do, and says what waits there, as
 * T3 Code's does; a dot in the attention colour says the Thread waits for
 * its Person (ADR 0058). */
function ScrollToEnd({ queued, forYou }: { queued: number; forYou: boolean }) {
  const says = queued > 0 || forYou
  return (
    <MessageScrollerButton
      size={says ? "sm" : "icon-sm"}
      className="gap-1 rounded-full border-transparent bg-popover bg-clip-border px-3 text-meta text-popover-foreground shadow-float ring-1 ring-foreground/10 hover:bg-accent data-[size=icon-sm]:px-0"
    >
      <ArrowDownIcon />
      <span className="sr-only">Scroll to end{says && " · "}</span>
      {queued > 0 && `${queued} queued`}
      {queued > 0 && forYou && (
        <span className="text-muted-foreground"> · </span>
      )}
      {forYou && (
        <>
          <span aria-hidden className="size-1.5 rounded-full bg-attention" />
          waiting for you
        </>
      )}
    </MessageScrollerButton>
  )
}
