/**
 * A Thread as a Pane holds it: the view it loaded, then each fact applied in
 * the log's order (ADR 0002, decision 5). Pure, so plain tests cover it.
 */
import type { Event } from "@banda/contract"
import {
  decodeFact,
  knownItem,
  type Body,
  type Can,
  type Crew,
  type CrewAgent,
  type Fact,
  type HarnessOption,
  type Item,
  type ItemId,
  type ListedThread,
  type Now,
  type Offer,
  type OptionValue,
  type SessionTold,
  type Settings,
  type Subagent,
  type TaskStep,
  type ThreadView,
  type ToolKind,
  type TurnId,
  type TurnView,
  type Usage,
} from "@banda/contract/agents"
import { settledTurn } from "../list/marks"
import { kept } from "./kept"
import { waiting } from "./queued"
import {
  askedByLane,
  atWork,
  changedBy,
  changeOne,
  entryOf,
  laneChanged,
  laneEnded,
  namedBy,
  startedBy,
  subOf,
} from "./facts"

export { atWork } from "./facts"

export type ThreadState = {
  /** The last position in the Project's log this state includes. */
  at: number
  /** The start of its first message, until its Person renames it. */
  title: string
  /** The Harness it runs on, by its ID. */
  harness: string
  /** The Copy of its Project's folder it works in, by its name (ADR
   * 0145); none for one that works in the folder. */
  copy?: string
  /** Its Plan, as its Agent keeps it (ADR 0163); empty while it has none. */
  plan: TaskStep[]
  /** What its session read of Banda as it last opened (ADR 0165), once
   * one did. */
  told?: SessionTold
  items: Item[]
  turns: TurnView[]
  settings: Settings
  offer: Offer
  /** How full the Agent's context is, once the Harness has said. */
  usage?: Usage
  /** Its queue waits for a Person: a stop or a restart held it. */
  held: boolean
  /** What a message sent now does, as the engine says it with what may be
   * done with each turn (ADR 0170). An engine from before says none, and
   * the Pane works both out ({@link withCan}). */
  now?: Now
  /** The Thread it was forked from, by its ID, if it was. */
  forkedFrom?: string
  /** Its sub-agents, nested ones with their parent, in the order they
   * started (ADR 0103, decision 10). */
  subagents: Subagent[]
  /** Its Crews, in the order they started (ADR 0103, step 4). */
  crews: Crew[]
  /** Its sub-agents' calls that edit, delete or move files, the one part
   * of their work its turns' changes count (ADR 0103, decision 8). */
  edits: Item[]
  /** Read in pages (P4-1), the entry the page before its first ends
   * before; none once its start is read, or it was read whole. */
  earlier?: ItemId
}

/** `state` with what `agents.task` read before its first entry (P4-1)
 * put ahead, while `state` still begins where it was asked from
 * (`before`): a view read again since starts elsewhere. `page` is the
 * page before `before`, or the whole Thread, of which what comes before
 * `before` is taken; and of its sub-agents' edits, those of its turns. */
export function withPage<S extends ThreadState>(
  state: S,
  page: ThreadView,
  before: ItemId | undefined
): S {
  if (state.earlier !== before) return state
  // All held already: a read of all gives whole those a page cut.
  if (before === undefined)
    return {
      ...state,
      items: unCut(state.items, new Map(page.items.map((i) => [i.id, i]))),
    }
  const at = page.items.findIndex((item) => item.id === before)
  const items = (at < 0 ? page.items : page.items.slice(0, at)).filter(
    knownItem
  )
  const turns = new Set(items.map((item) => item.turn))
  const edits = (page.edits ?? []).filter(
    (edit) => knownItem(edit) && turns.has(edit.turn)
  )
  // A read of all, back over those held, gives whole those a page cut.
  const held =
    at < 0
      ? state.items
      : unCut(state.items, new Map(page.items.slice(at).map((i) => [i.id, i])))
  const next: S = {
    ...state,
    items: [...items, ...held],
    edits: [...edits, ...state.edits],
  }
  delete next.earlier
  if (at < 0 && page.earlier !== undefined) next.earlier = page.earlier
  return next
}

/** `state` with `whole` in the place of `was`, the entry a page cut
 * (P4-1a-2), as it was when its rest was asked: only while it is still
 * that, so no event since is undone. */
export function withWhole<S extends ThreadState>(
  state: S,
  whole: Item,
  was: Item
): S {
  const at = state.items.indexOf(was)
  if (at < 0) return state
  const items = state.items.slice()
  items[at] = whole
  return { ...state, items }
}

/** A page carried only its head (P4-1a-2). */
export const isCut = (item: Item) =>
  item.body.kind === "tool" && item.body.more === true

/** `items` with those a page cut put whole, as `whole` has them. */
function unCut(items: Item[], whole: Map<ItemId, Item>): Item[] {
  return items.map((item) =>
    isCut(item) ? (whole.get(item.id) ?? item) : item
  )
}

/** What a Thread runs with until the engine says (`agents.defaults`), and
 * what a No Space draft keeps but its mode: Supervised, which asks. Where
 * the fence holds whole, the engine starts a new Thread in Full access
 * (ADR 0083). */
export const DEFAULT_SETTINGS: Settings = {
  mode: "supervised",
  plan: false,
  options: {},
}

export const NO_OFFER: Offer = {
  options: [],
  plans: false,
  slash_commands: [],
  skills: [],
  no_images: false,
}

export const EMPTY: ThreadState = {
  at: 0,
  title: "",
  harness: "",
  plan: [],
  items: [],
  turns: [],
  settings: DEFAULT_SETTINGS,
  offer: NO_OFFER,
  held: false,
  subagents: [],
  crews: [],
  edits: [],
}

/** The Thread `view` holds, but for its entries of a kind this window does
 * not know: they are left out here, the one place a view's entries come in,
 * so nothing after has them (ADR 0103, decision 10). */
export function fromView(view: ThreadView): ThreadState {
  const { at, items, turns, settings, offer, usage, held } = view
  const { title, harness, copy, plan = [] } = view.task
  const forkedFrom = view.forked_from
  return {
    at,
    title,
    harness,
    ...(copy !== undefined && { copy }),
    plan,
    ...(view.told && { told: view.told }),
    items: items.filter(knownItem),
    turns,
    settings,
    offer,
    usage,
    held,
    ...(view.now !== undefined && { now: view.now }),
    forkedFrom,
    // An engine from before sub-agents says neither.
    subagents: view.subagents ?? [],
    crews: view.crews ?? [],
    edits: (view.edits ?? []).filter(knownItem),
    ...(view.earlier !== undefined && { earlier: view.earlier }),
  }
}

/** The value a Thread runs `option` with: its own choice, or else the
 * Harness's. A choice the Harness does not offer is not one it runs, as
 * a model by another name: then the Harness's own value is. */
export function chosen(settings: Settings, option: HarnessOption): OptionValue {
  const asked = settings.options[option.id]
  const offered =
    option.choices.length === 0 ||
    option.choices.some((choice) => choice.value === asked)
  return asked !== undefined && offered ? asked : option.value
}

/** `settings` with `option` set to `value`. */
export function choose(
  settings: Settings,
  option: string,
  value: OptionValue
): Settings {
  return { ...settings, options: { ...settings.options, [option]: value } }
}

function changeItem(
  state: ThreadState,
  id: string,
  change: (item: Item) => Item
): Item[] {
  return changeOne(state.items, id, change)
}

/** The kinds of call of a sub-agent's that come with its Thread, as the
 * engine's `edits` keeps them: a call's kind is set as it starts. */
const EDITS: ReadonlySet<ToolKind> = new Set(["edit", "delete", "move"])

/** A tool call as the Thread shows it. */
export type Tool = Extract<Body, { kind: "tool" }>

/** A Question the Agent asks, as the Thread shows it. */
export type QuestionBody = Extract<Body, { kind: "question" }>

export type IssueBody = Extract<Body, { kind: "issue" }>

/** An item that is a Question. */
export type Asked = Item & { body: QuestionBody }

/** The entry `fact` names changed by it: among the Thread's entries, or
 * a sub-agent's call among its edits, where that is kept. */
function changeNamed(
  state: ThreadState,
  fact: Fact,
  event: Event
): Pick<ThreadState, "items" | "edits"> {
  const id = namedBy(fact)
  if (id === undefined) return { items: state.items, edits: state.edits }
  const change = (item: Item) => changedBy(item, fact, event)
  const edits = state.edits.some((item) => item.id === id)
    ? changeOne(state.edits, id, change)
    : state.edits
  return { items: changeItem(state, id, change), edits }
}

/** The items with `id` after every other, changed by `change`. */
/** `items` with `moved` after every other, in place of the item it
 * replaces, if there is one. */
function moveLast(items: Item[], moved: Item): Item[] {
  return [...items.filter((item) => item.id !== moved.id), moved]
}

/** The turn that first ran or will run `message`. A turn a Person took
 * back never ran it. */
export function firstTurnOf(
  turns: TurnView[],
  message: string
): TurnView | undefined {
  return turns.find(
    (turn) => turn.message === message && turn.state !== "withdrawn"
  )
}

function changeTurn(
  state: ThreadState,
  id: string,
  change: Partial<TurnView>
): TurnView[] {
  return state.turns.map((turn) =>
    turn.id === id ? { ...turn, ...change } : turn
  )
}

/** The state after `event`. An event this Pane does not know changes nothing. */
export function apply(state: ThreadState, event: Event): ThreadState {
  const next = project(state, event)
  return next.turns === state.turns &&
    next.held === state.held &&
    next.subagents === state.subagents &&
    next.crews === state.crews
    ? next
    : withCan(next)
}

/**
 * What a Person may do with each turn. The engine says it by a fact
 * (`thread.can`, ADR 0170), but whether a turn forks or is gone back to
 * (ADR 0027), which turn for every turn at once as the Task's work starts
 * and ends: the Pane works those two out, as the engine's rules say
 * (`rules::can`), and the checkpoints keep the two equal. For a Task
 * whose engine says no `now`, one from before, it works out the rest too
 * (decision 4), as those engines said, which took no message into a turn
 * a notice opened. A turn whose `can` stays the same stays the same
 * object.
 */
function withCan(state: ThreadState): ThreadState {
  const notices = new Set(
    state.items
      .filter((item) => item.body.kind === "notice")
      .map((item) => item.id)
  )
  const counted = state.turns.filter((turn) => turn.state !== "withdrawn")
  const begun = counted.findLast((turn) => turn.state !== "queued")?.id
  const works = state.turns.some((turn) => turn.state === "running")
  const anyWaits = state.turns.some((turn) => turn.state === "queued")
  // Fork and rewind wait for any sub-agent or Crew at work (ADR 0103).
  const lanes =
    state.subagents.some(atWork) ||
    state.crews.some((crew) => crew.state === "working")
  // The messages a Person wrote, not an Agent.
  const persons = new Set(
    state.items
      .filter((item) => item.author.kind === "person")
      .map((item) => item.id)
  )
  const turns = state.turns.map((turn) => {
    const its = counted.filter((t) => t.message === turn.message)
    const byNotice = notices.has(turn.message)
    const waits = turn.state === "queued"
    const fork = !works && !lanes && !waits && turn.state !== "withdrawn"
    const rewind =
      fork && !anyWaits && persons.has(turn.message) && its[0]?.id === turn.id
    const said = state.now !== undefined
    const can: Can = said
      ? { ...turn.can, fork, rewind }
      : {
          stop: waits || turn.state === "running",
          retry:
            !byNotice &&
            (turn.state === "failed" || turn.state === "interrupted") &&
            begun === turn.id &&
            its.at(-1)?.id === turn.id,
          edit: waits && its[0]?.id === turn.id,
          withdraw: waits,
          steer: turn.state === "running" && !state.held && !byNotice,
          fork,
          rewind,
        }
    const same = (Object.keys(can) as (keyof Can)[]).every(
      (key) => turn.can[key] === can[key]
    )
    return same ? turn : { ...turn, can }
  })
  return turns.every((turn, i) => turn === state.turns[i])
    ? state
    : { ...state, turns }
}

/** What a Person may do with a turn before its `can` is worked out. */
export const NOTHING: Can = {
  stop: false,
  retry: false,
  edit: false,
  withdraw: false,
  steer: false,
  fork: false,
  rewind: false,
}

function project(state: ThreadState, event: Event): ThreadState {
  if (event.seq <= state.at) return state
  const next = { ...state, at: event.seq }
  const fact = decodeFact(event)
  if (!fact) return next
  const item = (id: string, body: Item["body"], turn?: string): Item =>
    entryOf(event, id, body, turn)
  // The entry the fact starts, for the kinds that start one.
  const started = () => [...state.items, startedBy(fact, event)!]
  // A sub-agent's entries stay out of the Thread (ADR 0103, decision 8):
  // its Questions are the Thread's, and of its work only its edits come,
  // which its turns' changes count. Any entry with a `sub` is cut here, so
  // a kind added later is too.
  if (subOf(fact) !== undefined && fact.kind !== "question.asked") {
    if (fact.kind !== "tool.started" || !EDITS.has(fact.payload.tool))
      return next
    return { ...next, edits: [...state.edits, startedBy(fact, event)!] }
  }
  switch (fact.kind) {
    case "message.posted":
      return {
        ...next,
        items: [
          ...state.items,
          item(fact.payload.item, {
            kind: "message",
            text: fact.payload.text,
            images: fact.payload.images,
            ...(fact.payload.answers && { answers: true }),
            ...(fact.payload.tells && { tells: true }),
            ...(fact.payload.from && { from: fact.payload.from }),
          }),
        ],
        turns: [
          ...state.turns,
          {
            id: fact.payload.turn,
            message: fact.payload.item,
            state: "queued",
            // A turn runs with the settings its Thread has when asked.
            ...(state.settings.plan && { plan: true }),
            can: NOTHING,
          },
        ],
      }
    case "message.steered": {
      const { item: id, turn, text, images } = fact.payload
      // A waiting message sent now keeps who wrote it and when.
      const was = state.items.find((i) => i.id === id)
      // It keeps the rest of its body, as the engine does: who changed
      // it (#3407), whom it answers or tells.
      const kept = was?.body.kind === "message" ? was.body : undefined
      const body: Body = { ...kept, kind: "message", text, images }
      const steered = was ? { ...was, turn, body } : item(id, body, turn)
      return { ...next, items: moveLast(state.items, steered) }
    }
    case "turn.started": {
      const started = state.turns.find((t) => t.id === fact.payload.turn)
      // A message reads where its turn starts, unless an earlier turn ran it
      // or this one ran it before a restart cut it.
      const first =
        started &&
        started.started === undefined &&
        firstTurnOf(state.turns, started.message)?.id === started.id
      const message = first && state.items.find((i) => i.id === started.message)
      return {
        ...next,
        items: message ? moveLast(state.items, message) : state.items,
        turns: changeTurn(state, fact.payload.turn, {
          state: "running",
          started: event.at,
          // The account it runs on, as the engine keeps it (ADR 0078).
          ...(fact.payload.harness === undefined
            ? {}
            : { harness: fact.payload.harness }),
        }),
      }
    }
    case "turn.ended":
      return {
        ...next,
        turns: changeTurn(state, fact.payload.turn, {
          state: fact.payload.state,
          reason: fact.payload.reason,
          failure: fact.payload.failure,
          ended: event.at,
        }),
      }
    case "turn.queued": {
      const { turn, message } = fact.payload
      // A turn a restart cut waits again, to go on, as it was.
      if (state.turns.some((t) => t.id === turn))
        return {
          ...next,
          turns: changeTurn(state, turn, { state: "queued" }),
        }
      return {
        ...next,
        // A message its turn could not take belongs to no turn but its own.
        items: changeItem(state, message, (i) => ({ ...i, turn: undefined })),
        turns: [
          ...state.turns,
          {
            id: turn,
            message,
            state: "queued",
            ...(state.settings.plan && { plan: true }),
            can: NOTHING,
          },
        ],
      }
    }
    case "thread.held":
      return { ...next, held: fact.payload.held }
    case "thread.can": {
      const said = new Map(
        fact.payload.turns.map(({ turn, can }) => [turn, can])
      )
      // The same turns when it names none of them.
      const named = state.turns.some((turn) => said.has(turn.id))
      const turns = named
        ? state.turns.map((turn) => {
            const can = said.get(turn.id)
            return can ? { ...turn, can } : turn
          })
        : state.turns
      return { ...next, now: fact.payload.now, turns }
    }
    // A Thread's Later is the list's for now (ADR 0074).
    case "thread.later":
    case "thread.woke":
    case "thread.woke_seen":
    case "thread.seen":
    case "thread.unseen":
    case "thread.archived":
    case "thread.unarchived":
    case "thread.pinned":
    case "marks.moved":
      return next
    // What it waits on shows where that is, as a pull request's row.
    case "wait.set":
    case "wait.ended":
      return next
    // A deleted Thread's Panes close as the Window puts it away; until
    // then, what one shows stays as it was. A move to another Project is
    // the lists' too (ADR 0098): the window that moved the Thread puts its
    // Panes away, and its new Project's reads it whole. A Pane another
    // window has open on it stays as it was, on a Thread its Project no
    // longer has.
    case "thread.deleted":
    case "thread.left":
    case "thread.arrived":
      return next
    case "thread.rewound": {
      // The turn and every one after it leave, with their messages and
      // what the Agent wrote in them.
      const from = state.turns.findIndex((t) => t.id === fact.payload.turn)
      if (from < 0) return next
      const gone = state.turns.slice(from)
      const turns = new Set(gone.map((turn) => turn.id))
      const messages = new Set(gone.map((turn) => turn.message))
      const stays = (item: Item) =>
        item.turn === undefined || !turns.has(item.turn)
      // Their sub-agents go too, a nested one with its root's turn.
      return {
        ...next,
        turns: state.turns.slice(0, from),
        items: state.items.filter(
          (item) => !messages.has(item.id) && stays(item)
        ),
        subagents: state.subagents.filter((lane) => !turns.has(lane.turn)),
        crews: state.crews.filter((crew) => !turns.has(crew.turn)),
        edits: state.edits.filter(stays),
      }
    }
    case "reply.grew":
    case "thought.grew":
      // A reply or a thought grows the entry it started, if it has.
      return state.items.some((i) => i.id === fact.payload.item)
        ? { ...next, ...changeNamed(state, fact, event) }
        : { ...next, items: started() }
    case "tool.started":
    case "question.asked":
    case "plan.made":
      return { ...next, items: started() }
    case "tool.changed":
    case "tool.output":
    case "question.answered":
    case "question.closed":
    case "plan.changed":
    case "message.edited":
      return { ...next, ...changeNamed(state, fact, event) }
    // What the Agent wrote to a sub-agent after its brief (ADR 0103,
    // decision 25), or sent another Task (ADR 0166, decision 11): given
    // again, it changes the one it started.
    case "subagent.messaged":
    case "message.sent":
      return state.items.some((i) => i.id === fact.payload.item)
        ? { ...next, ...changeNamed(state, fact, event) }
        : { ...next, items: started() }
    case "thread.used":
      return { ...next, usage: fact.payload.usage }
    case "thread.moved": {
      const { item: id, turn, from, to, how } = fact.payload
      const body = { kind: "moved", from, to, how } as const
      return { ...next, items: [...state.items, item(id, body, turn)] }
    }
    case "notice.posted":
      return { ...next, items: started() }
    case "issue.drafted": {
      const { item: id, turn, ...draft } = fact.payload
      const body = { kind: "issue", ...draft, state: "drafted" } as const
      return { ...next, items: [...state.items, item(id, body, turn)] }
    }
    case "issue.answered": {
      const { item: id, state: answered, title, body, url } = fact.payload
      return {
        ...next,
        items: changeItem(state, id, (one) =>
          one.body.kind === "issue"
            ? {
                ...one,
                body: {
                  ...one.body,
                  state: answered,
                  title: title ?? one.body.title,
                  body: body ?? one.body.body,
                  url,
                },
              }
            : one
        ),
      }
    }
    case "subagent.started": {
      const { item: id, subagent } = fact.payload
      const subagents = [...state.subagents, subagent]
      // A nested one shows in its parent's lane, which the Thread does not
      // hold.
      if (subagent.parent !== undefined) return { ...next, subagents }
      const anchor = item(
        id,
        { kind: "subagent", subagent: subagent.id },
        subagent.turn
      )
      return { ...next, subagents, items: [...state.items, anchor] }
    }
    case "subagent.changed": {
      const { subagent: id, ...change } = fact.payload
      return {
        ...next,
        subagents: changeOne(state.subagents, id, (lane) =>
          laneChanged(lane, change)
        ),
      }
    }
    case "subagent.ended":
      return {
        ...next,
        subagents: changeOne(state.subagents, fact.payload.subagent, (lane) =>
          laneEnded(lane, fact.payload)
        ),
      }
    case "crew.started": {
      const { item: id, crew } = fact.payload
      const anchor = item(id, { kind: "crew", crew: crew.id }, crew.turn)
      return {
        ...next,
        crews: [...state.crews, crew],
        items: [...state.items, anchor],
      }
    }
    case "crew.progressed": {
      const { crew: id, phases, agents, log, tokens, went_on } = fact.payload
      return {
        ...next,
        crews: changeOne(state.crews, id, (crew) => ({
          ...crew,
          phases: phases ?? crew.phases,
          agents: withAgents(crew.agents, agents ?? []),
          ...((log ?? crew.log) !== undefined && { log: log ?? crew.log }),
          tokens: tokens ?? crew.tokens,
          ...((went_on ?? crew.went_on) !== undefined && {
            went_on: went_on ?? crew.went_on,
          }),
        })),
      }
    }
    case "crew.ended": {
      const { crew: id, state: ended, why, result, log, tokens } = fact.payload
      return {
        ...next,
        crews: changeOne(state.crews, id, (crew) => ({
          ...crew,
          state: ended,
          why,
          result,
          log: log ?? crew.log,
          tokens: tokens ?? crew.tokens,
          ended: fact.payload.ended,
        })),
      }
    }
    case "visual.shown": {
      const { item: id, turn, visual, title, height, heights } = fact.payload
      const body = { kind: "visual", visual, title, height, heights } as const
      return { ...next, items: [...state.items, item(id, body, turn)] }
    }
    case "thread.configured":
      return { ...next, settings: fact.payload.settings }
    case "thread.offered":
      return { ...next, offer: fact.payload.offer }
    case "thread.started":
      return {
        ...next,
        title: fact.payload.title,
        harness: fact.payload.harness ?? next.harness,
        ...(fact.payload.copy !== undefined && { copy: fact.payload.copy }),
      }
    case "thread.renamed":
      return { ...next, title: fact.payload.title }
    case "thread.planned":
      return { ...next, plan: fact.payload.steps }
    case "thread.told":
      return { ...next, told: fact.payload.told }
    case "thread.stands":
      // Where it stands is the list's to keep (ADR 0169).
      return next
    case "thread.kind":
      // Its kind is the list's to keep too (ADR 0185).
      return next
    case "thread.switched":
      // It runs on another account of its Harness from its next turn.
      return { ...next, harness: fact.payload.harness }
  }
}

/** A Crew's `agents` with each of `changed` in its place, whole: by its
 * phase, then its index there. */
function withAgents(agents: CrewAgent[], changed: CrewAgent[]): CrewAgent[] {
  if (changed.length === 0) return agents
  const key = (agent: CrewAgent) => `${agent.phase}.${agent.index}`
  const all = new Map(agents.map((agent) => [key(agent), agent]))
  for (const agent of changed) all.set(key(agent), agent)
  return [...all.values()].sort(
    (a, b) => a.phase - b.phase || a.index - b.index
  )
}

/** Whether a sub-agent or a Crew's agent asks, not the Agent itself: the
 * Thread's Question all the same, about a call of its own (ADR 0103,
 * decision 28). */
export function byOther(question: Pick<QuestionBody, "sub" | "crew">): boolean {
  return question.sub !== undefined || question.crew !== undefined
}

/** The Question the Agent waits on, if any: the first of its own still
 * open, or else the first a sub-agent asks (ADR 0103, decision 28); one
 * Banda keeps past its turn waits beside those, after them (ADR 0191). */
export function asked(state: ThreadState): Asked | undefined {
  return openAsks(state)[0]
}

/** Every Question that waits for the Person, the one the Agent waits on
 * first, as {@link asked} says, and each kind in the order it came. */
export function openAsks(state: ThreadState): Asked[] {
  const rank = ({ body }: Asked) => (kept(body) ? 2 : byOther(body) ? 1 : 0)
  return state.items
    .filter(isOpenAsk)
    .sort((one, other) => rank(one) - rank(other))
}

/** Whether `item` is a Question that waits for the Person. */
export function isOpenAsk(item: Item): item is Asked {
  return item.body.kind === "question" && item.body.state === "open"
}

/** Whether an App asks, not a Harness: it acts on the answer itself, and
 * what it keeps of a no may hold for more than this Task. */
export function byApp(question: Pick<QuestionBody, "app">): boolean {
  return question.app !== undefined
}

/** Whether the Task's own Agent asks, by its Harness or by Banda's `ask`:
 * no sub-agent, and no App of its own words. */
export function byHarness(
  question: Pick<QuestionBody, "app" | "sub" | "crew">
): boolean {
  return !byOther(question) && (!byApp(question) || kept(question))
}

/** The answer a message says to the Question docked, when it says one:
 * no, once, and only to the Agent's own. A sub-agent's Question stays open
 * as the message goes to the Agent (ADR 0103, decision 28), and so does an
 * App's, whose no is the Person's to press. */
export function declined(
  state: ThreadState
): { item: string; choice: string } | undefined {
  const asking = asked(state)
  if (!asking || byOther(asking.body) || byApp(asking.body)) return undefined
  const choice = declineOnce(asking.body)
  return choice === undefined ? undefined : { item: asking.id, choice }
}

/** The answer that says no just this once, if the Question offers one. As
 * the engine does, it never picks one the Harness keeps for next time. */
export function declineOnce(question: QuestionBody): string | undefined {
  return question.choices.find((choice) => !choice.allows && !choice.always)?.id
}

/** An item that is a message. */
export type Said = Item & { body: Extract<Body, { kind: "message" }> }

/** The Project's other Threads by their Agents' IDs, and this Thread's own
 * Agent once the Thread list has said it. */
export type Listing = {
  threads: ReadonlyMap<string, ListedThread>
  self?: string
  /** This Thread, as the list has it: its Later, for one (ADR 0074). */
  own?: ListedThread
}

/**
 * The other Thread whose Agent wrote the message `item`: that Thread, or
 * `"gone"` when the list no longer has it; nothing for a message of this
 * Thread's own Agent or a Person, or before the list has come.
 */
export function writerOf(
  { threads, self }: Listing,
  item: Item
): ListedThread | "gone" | undefined {
  const { author, body } = item
  if (body.kind !== "message" || author.kind !== "agent") return undefined
  const thread = threads.get(author.id)
  if (thread) return thread
  return self !== undefined && author.id !== self ? "gone" : undefined
}

/** The Thread `id` of the Project: that Thread, or `"gone"` when the list no
 * longer has it; nothing before the list has come. */
export function threadOf(
  { threads, self }: Listing,
  id: string
): ListedThread | "gone" | undefined {
  for (const thread of threads.values()) if (thread.id === id) return thread
  return self !== undefined ? "gone" : undefined
}

/** Whether `item` is something the Agent wrote, not a Person. */
export function isReply(item: Item): item is Said {
  return item.body.kind === "message" && item.author.kind !== "person"
}

/** Where a turn in plan mode proposed its plan (ADR 0010, decision 6):
 * the Question that asks to carry it out, as Claude Code leaves plan mode,
 * or else the reply the turn ended done with. `items` may hold others'. */
export function planOf(turn: TurnView, items: Item[]): Item | undefined {
  if (!turn.plan) return undefined
  const own = items.filter((item) => item.turn === turn.id)
  // A sub-agent asks for no plan of its turn's.
  const asked = own.find(
    (item) =>
      item.body.kind === "question" &&
      item.body.plan !== undefined &&
      item.body.sub === undefined
  )
  if (asked || turn.state !== "done") return asked
  return own.findLast(isReply)
}

/** The plan the Agent proposed in a reply, if it waits for the Person:
 * plan mode is still on, nothing runs or waits, and it is the latest
 * turn's plan. */
export function proposedPlan(state: ThreadState): Said | undefined {
  if (!state.settings.plan || working(state)) return undefined
  const settled = settledTurn(state.turns)
  const turn = state.turns.find((t) => t.id === settled)
  const plan = turn && planOf(turn, state.items)
  return plan && isReply(plan) ? plan : undefined
}

/**
 * The turn whose end there is to see in the Thread: its latest that
 * began, once that ended and no sub-agent or Crew works on after it, as
 * the Thread is not Done until they end (`worksNow` in list/marks.ts);
 * none while any works.
 */
export function endedTurn(state: ThreadState): TurnId | undefined {
  const lanes =
    state.subagents.some(atWork) ||
    state.crews.some((crew) => crew.state === "working")
  return lanes ? undefined : settledTurn(state.turns)
}

/** The turn the Agent works on, if any: the latest, as the engine says. */
export function running(state: ThreadState): TurnView | undefined {
  return state.turns.findLast((turn) => turn.state === "running")
}

/** The turn the Agent works on, or the next one it will, unless a Person
 * holds the queue. */
export function working(state: ThreadState): TurnView | undefined {
  return (
    running(state) ??
    (state.held ? undefined : state.turns.find((t) => t.state === "queued"))
  )
}

/** What the Person sent the Thread, oldest first, for ↑ and ↓ in the
 * composer: each text once in a row, none empty. */
export function sent(state: ThreadState): string[] {
  const texts: string[] = []
  for (const { author, body } of state.items) {
    const said = author.kind === "person" && body.kind === "message"
    if (said && body.text && texts.at(-1) !== body.text) texts.push(body.text)
  }
  return texts
}

/** Messages the Thread shows nowhere: taken back before any turn ran
 * them, and not sent into another. */
function withdrawn(state: ThreadState): Set<string> {
  const ran = new Set(
    state.turns
      .filter((turn) => turn.state !== "withdrawn")
      .map((turn) => turn.message)
  )
  return new Set(
    state.turns
      .filter((turn) => turn.state === "withdrawn" && !ran.has(turn.message))
      .map((turn) => turn.message)
  )
}

/** One line of a Thread as a Pane shows it. */
export type Row =
  | { kind: "item"; item: Item }
  /** A turn that did not finish, after the last thing it wrote. */
  | { kind: "ended"; turn: TurnView }

const UNFINISHED: ReadonlySet<TurnView["state"]> = new Set([
  "failed",
  "stopped",
  "interrupted",
])

/** The entry the Agent may still be writing: its last, but a Question
 * one of its sub-agents asks, which comes beside its reply (ADR 0103,
 * decision 8). A sub-agent's anchor is the Agent's own: its reply or
 * thought ends as it starts one. */
export function writing(state: ThreadState): Item | undefined {
  return state.items.findLast((item) => !askedByLane(item))
}

/** The Thread's items, each unfinished turn's outcome after its last one:
 * what it wrote, or else the message that asked for it. The messages that
 * wait are not among them ({@link waiting}), nor those taken back, nor a
 * sub-agent's Questions, which its row says (ADR 0103, decision 28). */
export function rows(state: ThreadState): Row[] {
  const gone = withdrawn(state)
  const waits = new Set(waiting(state).map(({ item }) => item.id))
  const said = limitsSaid(state)
  const items = state.items.filter(
    (item) =>
      !waits.has(item.id) &&
      !(gone.has(item.id) && !item.turn) &&
      !said.has(item.id) &&
      !askedByLane(item)
  )
  return flow({ ...state, items })
}

/** The Agent's messages that only say its usage limit ran out, as Claude
 * Code writes the words its turn then fails with: the limit's card says
 * it already (ADR 0078, decision 6), so they are not said twice. */
function limitsSaid(state: ThreadState): Set<string> {
  const reasons = new Map<string, string>()
  for (const turn of state.turns) {
    if (turn.failure?.class === "usage_limit" && turn.reason)
      reasons.set(turn.id, turn.reason.trim())
  }
  const said = new Set<string>()
  if (reasons.size === 0) return said
  for (const item of state.items) {
    const reason = item.turn && reasons.get(item.turn)
    if (
      reason &&
      item.author.kind !== "person" &&
      item.body.kind === "message" &&
      item.body.text.trim() === reason
    )
      said.add(item.id)
  }
  return said
}

function flow(state: ThreadState): Row[] {
  const index = new Map(state.items.map((item, at) => [item.id, at]))
  const last = new Map<string, number>()
  for (const turn of state.turns) {
    const at = index.get(turn.message)
    if (at !== undefined) last.set(turn.id, at)
  }
  state.items.forEach((item, at) => {
    if (item.turn) last.set(item.turn, at)
  })
  const after = new Map<number, TurnView[]>()
  for (const turn of state.turns) {
    const at = last.get(turn.id)
    if (at === undefined || !UNFINISHED.has(turn.state)) continue
    after.set(at, [...(after.get(at) ?? []), turn])
  }
  return state.items.flatMap((item, index): Row[] => [
    { kind: "item", item },
    ...(after.get(index) ?? []).map((turn) => ({
      kind: "ended" as const,
      turn,
    })),
  ])
}
