/**
 * What a Person does with one Thread, apart from how its Pane shows it:
 * the live Thread, its Harness and settings, and each command a Person
 * sends to it — a message, Implement, an answer, stop, retry and the
 * queue's. The Thread Pane lays these out; it decides none of them. Each
 * that does not go says why: on the Thread's problem line, or, for a
 * machine the window does not reach, at once in a toast that names it.
 * Only a message waits for that machine, as the Person sends it when back
 * (ADR 0105).
 */
import {
  useCallback,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
} from "react"
import {
  newId,
  Refused,
  type Engine,
  type JsonValue,
  type MethodOf,
  type Params,
  type ProjectId,
} from "@banda/contract"
import {
  KEEP,
  Unreachable,
  useQueue,
  useWaiting,
  useWaitsOn,
  useWrittenFrom,
} from "@banda/core/react"
import { toast } from "@banda/ui/components/sonner"
import { problem } from "@banda/ui/lib/words"
import type {
  Image,
  Item,
  ItemId,
  Offer,
  Settings,
  ThreadId,
  TurnId,
  TurnView,
} from "@banda/contract/agents"
import { holdFor } from "@banda/ui/hooks/use-hold"
import { useMachine, useStatus } from "@banda/ui/hooks/use-status"
import { keepZoom, zoomOf } from "@banda/ui/lib/zoom"
import { useAct } from "@banda/ui/hooks/use-act"
import { useInFront } from "@banda/ui/hooks/use-in-front"
import type { PaneProps, PaneState } from "@banda/ui/pane"
import { useAttachments } from "../composer/Attachments"
import { attachImage } from "../composer/images"
import type { Values } from "../asking/form"
import { harnessName, harnessShort, useHarnesses } from "../harnesses"
import { useDefaultsProject, useHarnessDefaults, useOwnOffer } from "./defaults"
import {
  choseOn,
  type Drafted,
  draftedOn,
  held,
  modelsOf,
  pickedIn,
} from "./drafted"
import { askStartsOn, useAgentsTold, useStartsOn } from "./starts-on"
import { useWhenRead } from "./when-read"
import { useThread } from "./live-thread"
import { useImageReader } from "../entries/parts/MessageImages"
import { keepFile } from "@banda/ui/lib/upload"
import { useDraftsProject, useNewArc } from "./new-arc"
import { useThreadQueue } from "./queued"
import type { OtherModel } from "./moves"
import { leavesFrom } from "./to-foot"
import { stopTurn } from "./turns"
import { mark, type PersonMark } from "../list/sent"
import { type WhenPresent, whenPresent } from "./presence"
import { lastOf, rewindTo, type Unsure, useUnsure } from "./rewind"
import { useLooking } from "./looking"
import { actionsFor, tellBack, whenBackTitle } from "./WhenBack"
import { putBack, starts, useDraftKey } from "../composer/drafts"
import { ownWord } from "../composer/slash"
import { asked, declined } from "./asks"
import { wroteTo } from "../list/ask-arc"
import { sendSaying } from "./say-no"
import {
  destinationOf,
  discussed,
  discussing,
  queuedDiscussion,
} from "./Outcome"
import { setUpOf } from "@banda/ui/components/no-history"
import {
  endedTurn,
  NO_OFFER,
  DEFAULT_SETTINGS,
  proposedPlan,
  sent,
  working,
} from "./state"

/**
 * One Thread: a session with a Harness in a Project (ADR 0006). Without
 * `thread`, the next message starts one on `harness`, or on this computer's
 * first Harness when it names none. `title` keeps the header's words while
 * the Thread loads. An Agent opens one by `thread` alone (`AGENT_PANES` in
 * this App's engine part): the rest are the Person's.
 */
export type ThreadArgs = {
  thread: ThreadId | null
  harness: string
  title: string
  /** The first message, sent as the Pane opens: the Banda menu's words. */
  ask?: string
  /** The Person hid the Thread's details card (ADR 0034, decision 4). */
  details?: false
  /** What its frame gave it to keep of the place its details card has
   * there, as where its tab stands: the frame's own to read (the kit's
   * `AsideSwitch`; #5717). */
  detailsAt?: JsonValue
  /** The folder created by the draft’s first message or attachment. */
  scratch?: ProjectId
  /** Kept with the draft so creation can be replayed after a reload. */
  scratchCommand?: string
  /** The other host of `hosts.toml` whose Project it is in, by its name,
   * as the window's directory says it and hands it to the Pane (ADR
   * 0106, decision 1), never kept in the arrangement: the window gives
   * the Pane that host's engine, and what reaches this machine's files
   * stays off, until the Thread's slices take this away. */
  host?: string
  /** A new Thread's draft's key, kept once something is written in it, so
   * the draft is there after a restart (#838). */
  draft?: string
  /** Something of its Person's is in a new Thread before its draft has a
   * key: where it starts is chosen, a file is on its way, or its first
   * message is being sent: no empty New (`PaneKind.empty`, #5795). */
  kept?: true
  /** A Thread not yet started will work in a Copy of its Project's folder
   * (ADR 0145), or in the folder, as its Person chose for it: kept with
   * the draft, so a reload does not take the choice back. None while
   * they chose neither: it starts as its Project's settings say. */
  copy?: boolean
  /** The account its Person chose on the machine it was on, by its name
   * and its Harness, as the one it goes to may have it by another ID: it
   * starts on it there, or says that it cannot (ADR 0231, decision 4). */
  wanted?: { name: string; harness: string }
  /** The model and the mode its Person chose, kept as `copy` is (#5903). */
  picks?: Drafted
  /** A Task not yet started will be an Arc from its first message, which
   * hears the Project it starts in, or every one in none (#3842). */
  arc?: true
  /** That Arc is its Person's first: in no Project, its first message
   * makes the Project "Arc" it lives in (#3892). */
  first?: true
  /** The Copy a started Thread works in, by its name: what its header
   * says after its title, kept so it reads at once after a restart. */
  worksIn?: string
}

/** A Thread not yet started, on this computer's first Harness. */
export const NEW_THREAD: ThreadArgs = { thread: null, harness: "", title: "" }

/** The Pane's `args` whole: a Task opened by its ID alone, as an Agent's
 * `open_pane` and `workspaces.open` do, or with them null, names no
 * Harness or title until it reads its own (#3284). */
export const threadArgs = (
  args: Omit<Partial<ThreadArgs>, "harness" | "title"> & {
    harness?: string | null
    title?: string | null
  }
): ThreadArgs => ({
  ...args,
  thread: args.thread ?? null,
  harness: args.harness ?? "",
  title: args.title ?? "",
})

/** What a Thread's text size is kept under (ADR 0063, decision 5): a
 * Thread not yet made has one for all. */
export const zoomKey = (thread: string | null) => `thread ${thread ?? "new"}`

/** The git module's Diff on `turn` of `thread`, on `path` in it, if one:
 * its title comes from the engine, which names the turn. */
export function turnDiffPane(
  thread: ThreadId,
  turn: string,
  path?: string,
  copy?: string
): PaneState {
  return {
    kind: "git.diff",
    args: {
      scope: { kind: "turn", thread, turn, title: "" },
      // Beside a Task in a Copy, it shows the Copy (ADR 0145).
      ...(copy !== undefined && { copy }),
      file: path ?? null,
    },
  }
}

/** What Implement asks the Agent, once plan mode is off. */
const IMPLEMENT = "Implement the plan."

/**
 * Marks `turn` of `thread` seen once its Person is at the window, as
 * `when` tells: an input within the last minute, or the first after (ADR
 * 0096, decision 3). Gives back how to call that off.
 *
 * The mark goes to the Thread's host, `engine`, which every window and
 * machine reads, and shows at once (`mark`). It is sent only while that
 * host is there: one sent while it is away would land once it is back,
 * maybe after the Person marked the Thread unread on another machine
 * (decision 8). It fails quietly, as an older host's refusal: the window
 * marked it by itself.
 *
 * One not sent, or lost on its way, as its host was away, is armed again
 * once the host is back, and goes as a new seen when the Person is there:
 * the Thread on screen does not stay Done everywhere for a host that came
 * back. One the host took, or refused while it was there, is done, so a
 * "Mark as unread" made since stays (ADR 0077, decision 6).
 */
export function seeWhenPresent(
  engine: Engine,
  project: ProjectId,
  thread: ThreadId,
  turn: TurnId,
  when: WhenPresent = whenPresent
): () => void {
  return markWhenPresent(engine, project, thread, { seen: turn }, when)
}

/**
 * Sends `seen`, a mark the window gives by itself as its Person looks at
 * the Thread, once they are at the window, as `seeWhenPresent` sends a
 * turn seen: quietly, and again once a host that was away is back. Gives
 * back how to call that off.
 */
export function markWhenPresent(
  engine: Engine,
  project: ProjectId,
  thread: ThreadId,
  seen: PersonMark,
  when: WhenPresent = whenPresent
): () => void {
  let off = false
  // What calls off the wait now: for the Person, or for the host.
  let stop = () => {}
  const see = () => {
    // A wait for the Person armed as the host came back, and not called
    // off with the rest, sends nothing for a Thread no longer on screen.
    if (off) return
    void mark(engine, project, thread, seen, { quiet: true }).then((took) => {
      // A refusal comes while the host is there; only a seen not sent,
      // or lost on its way, waits for it to come back.
      if (took || off || engine.status.state === "open") return
      stop = whenOpen(engine, () => (stop = when(see)))
    })
  }
  stop = when(see)
  return () => {
    off = true
    stop()
  }
}

/** Runs `act` once, when `engine` is next open; gives back how to call
 * that off. */
function whenOpen(engine: Engine, act: () => void): () => void {
  let waiting = true
  let stop: (() => void) | undefined = undefined
  stop = engine.watch((status) => {
    if (!waiting || status.state !== "open") return
    waiting = false
    stop?.()
    act()
  })
  // `watch` tells the status at once: an engine open already.
  if (!waiting) stop()
  return () => {
    waiting = false
    stop?.()
  }
}

/**
 * `run`, an act named `what`, as its button says it ("Stop") or as the
 * Person would ("your answer"), for `useAct`: on a machine the window does
 * not reach (`Unreachable`) it says so at once in a toast that names that
 * machine, and the act did not go; anything else goes on to the Thread's
 * problem line (ADR 0082, decision 16).
 */
export function named<T>(
  what: string,
  run: () => Promise<T>
): () => Promise<T | undefined> {
  return () =>
    run().catch((error: unknown) => {
      if (!(error instanceof Unreachable)) throw error
      toast.error(problem(error, what))
      return undefined
    })
}

/** The Thread a Pane with `args` shows, and what its Person may do there. */
export function useThreadSession({
  engine,
  project,
  args,
  writes,
  focused,
  open,
  update,
  run,
}: PaneProps<ThreadArgs>) {
  const { thread } = args
  // As they are when an answer comes: what the Person changed while it
  // was awaited stays (#4072).
  const now = useRef(args)
  useLayoutEffect(() => {
    now.current = args
  })
  // Where the composer keeps its draft: a new Thread's under a key its
  // args keep once something is written, as there after a restart (#838).
  const draft = useDraftKey(thread, args.draft, (id) =>
    update({ ...args, draft: id })
  )
  const machine = useMachine(engine)
  const none = project === machine || !!args.scratch
  const unplaced = none && !args.scratch
  const newArc = useNewArc(engine, project, args, none)
  const ensureProject = useDraftsProject(
    { engine, project, args, update },
    unplaced,
    now
  )
  const live = useThread(engine, project, thread)
  const state = live.state === "ready" ? live.view : undefined
  const sending = useAct()
  const acting = useAct()
  const [unsure, setUnsure] = useUnsure(thread, state)
  const reader = useImageReader(engine, project)
  const harnesses = useHarnesses(engine)
  // A new Thread starts on a Harness that is on: the one the Person put
  // it on, else the default, or the fallback while the default is out
  // (ADR 0093, decision 7).
  const offered = useMemo(() => harnesses.filter((h) => h.enabled), [harnesses])
  // The account chosen on another machine, found on this one.
  const { wanted } = args
  const same =
    thread === null && wanted
      ? offered.find(
          (one) => one.name === wanted.name && one.harness === wanted.harness
        )?.id
      : undefined
  useEffect(() => {
    if (same !== undefined)
      update({ ...args, harness: same, wanted: undefined })
  }, [same, args, update])
  // Where it starts is its machine's to say, through that machine's
  // engine (ADR 0106, step 5a; ADR 0108, decision 4); its model and mode
  // follow that machine's agents.toml.
  const told = useAgentsTold(engine, thread === null)
  // A Thread not yet started keeps its settings here until its first
  // message, starting from its Harness's; each Harness's, as the model
  // picker chooses the Harness with the model (ADR 0031, decision 6).
  // In No Project, which is no Project of the engine's until its first
  // message makes one, they are read in another of its machine's: a
  // Harness's models are the machine's (ADR 0114, decision 5), and its
  // mode too, or, before one read it, the engine's as it sends
  // (`drafted`).
  const readIn = useDefaultsProject(engine, unplaced ? undefined : project)
  const everyDefaults = useHarnessDefaults(
    engine,
    readIn ?? project,
    thread === null && machine && readIn ? offered : null,
    told.count
  )
  const machineChooses = thread === null && !args.harness
  // What its Person chose so far; a model picked has its say in which
  // account it starts on, while its machine chooses that.
  const drafts = held(args.picks)
  const every = readIn === null ? {} : everyDefaults
  const picked = machineChooses ? pickedIn(drafts, offered, every) : undefined
  const models = useMemo(() => modelsOf(everyDefaults), [everyDefaults])
  const first = useStartsOn(engine, `${told.count} ${models}`, {
    waitForChanges: machineChooses && !!writes,
    picked,
  })
  const startsOn = first.starts
  const harness =
    thread === null
      ? args.harness || startsOn?.id || ""
      : (state?.harness ?? args.harness)
  // The messages that wait for the Thread's machine (ADR 0105), which
  // keep what the Pane shows before that machine answers, as after a
  // restart while it is away: its Harness's name (Q6, #956) and skills.
  // Read by the Thread, as the queue works out its machine (ADR 0106,
  // law 6).
  const waitsHere = useWaiting(project, thread)
  // Which machine the Person writes from, for the Agent (ADR 0122): this
  // window's, once its engine said its name, and whether it is the
  // Thread's.
  const from = useWrittenFrom(project, { args })
  const shows = waitsHere.find((wait) => wait.shows)?.shows
  const name = harnessName(harnesses, harness, shows?.to) || "the Agent"
  const short = harnessShort(harnesses, harness) || name

  // The header follows the Thread: its title, once the first message gives
  // it one, its Harness and the Copy it works in come back with the Pane.
  useEffect(() => {
    if (
      thread !== null &&
      state &&
      (state.title !== args.title ||
        state.harness !== args.harness ||
        state.copy !== args.worksIn)
    )
      update({
        ...args,
        harness: state.harness,
        title: state.title,
        worksIn: state.copy,
      })
  }, [thread, state, args, update])

  // A Person who looks at the Thread, its Pane focused in the window in
  // front, sees how its latest turn ended, which settles its mark in the
  // sidebar and the bar (ADR 0011, decision 1), once they are at the
  // window. A focus that only passes by settles nothing, and work that
  // ends as they have the Thread open shows its Done first (ADR 0096,
  // decision 3). The mark goes to the Thread's host, this Pane's engine.
  const front = useInFront()
  const settled = state && endedTurn(state)
  // When its latest turn ended, for the look: 0 in a Thread not yet made,
  // or where that is not known, and `null` while it works.
  const ended =
    thread === null
      ? 0
      : state &&
        (settled
          ? (state.turns.find((turn) => turn.id === settled)?.ended ?? 0)
          : null)
  const { looking, acted } = useLooking(focused, ended)
  useEffect(() => {
    if (!looking || !front || thread === null || !settled) return
    return seeWhenPresent(engine, project, thread, settled)
  }, [looking, front, thread, settled, engine, project])

  const defaults = everyDefaults?.[harness]
  // Whether a Thread not yet started will work in a Copy of its Project's
  // folder (ADR 0145): chosen at its start, said with its first message.
  // Kept in the Pane's args, as its draft is: a reload does not take it
  // back. None of it in No Project, whose folder is the Task's own.
  const placed = Boolean(machine) && !none
  // What its Person chose for it; none, and its Project's settings say.
  const copy = thread === null && placed ? args.copy : undefined
  // Chosen as its Project's settings say, it is no choice of its own:
  // it follows them from then on.
  const chooseCopy = (to: boolean | undefined) => {
    const next = { ...args }
    if (to === undefined) delete next.copy
    else next.copy = to
    update(next)
  }
  const draftOf = (id: string) => {
    const of = everyDefaults?.[id]
    const own = of?.settings ?? (unplaced ? DEFAULT_SETTINGS : undefined)
    return own && draftedOn(id, drafts, own, of?.offer ?? NO_OFFER, harnesses)
  }
  const settings = thread === null ? draftOf(harness) : state?.settings
  // Before its machine answers, the skills a waiting message kept, by
  // name: its composer offers them as it did (Q6).
  const skills = shows?.skills
  const offerKept = useMemo(
    () =>
      skills && {
        ...NO_OFFER,
        skills: skills.map((name) => ({ name, description: "" })),
      },
    [skills]
  )
  const ownOffer = useOwnOffer(
    engine,
    readIn ?? undefined,
    thread === null && none ? harness : null,
    defaults?.offer
  )
  const offer: Offer =
    (thread === null ? ownOffer : (state?.offer ?? offerKept)) ?? NO_OFFER
  // What a message sent after it counts on goes now or not at all while
  // that message would wait (#5363): the mode, the account, a turn.
  const act = async <M extends MethodOf<"command">>(
    method: M,
    params: Params<M>,
    target = project
  ) => {
    const once = whenBack !== undefined
    const sent = engine.commandAt(method, params, target, undefined, { once })
    return (await sent).answer
  }
  const chose = (next: Settings, again = false) => {
    const was = settings ?? DEFAULT_SETTINGS
    const picks = choseOn(harness, drafts, was, next, offer, harnesses, again)
    update({ ...args, picks })
  }
  const configure = async (next: Settings): Promise<boolean> => {
    if (thread === null) {
      chose(next)
      return true
    }
    return (
      (await acting.act(
        named("the change", async () => {
          await act("agents.configure", { thread, settings: next })
          return true
        })
      )) === true
    )
  }

  const images = useAttachments({
    thread: draft,
    attach: (image) =>
      holdFor(async () => attachImage(engine, await ensureProject(), image)),
    reader,
    closed: offer.no_images ? `${name} does not take images.` : undefined,
  })
  // A file dropped or pasted, kept in the Project for the message to name.
  const keep = (file: File) =>
    acting.act(
      named("the file", () =>
        holdFor(async () => keepFile(engine, await ensureProject(), file))
      )
    )
  // The files `@` names come from the Project's folder, as the files
  // module finds them (ADR 0073, decision 11).
  const findFiles = useCallback(
    (query: string) =>
      unplaced
        ? Promise.resolve([])
        : engine
            .call("files.find", { query }, { project })
            .then((found) => found.paths),
    [engine, project, unplaced]
  )

  const inQueue = useThreadQueue(engine, project, thread, state, (what, run) =>
    acting.act(named(what, run))
  )
  // The Question the Agent waits on: one with a form opens on the composer,
  // and a message sent while the Agent's own waits says no to it, as in T3
  // Code: its engine decides that, by the one shown (ADR 0103, decision 28).
  const asking = state && asked(state)
  // A plan the Agent proposed waits for Implement, or for a message that
  // refines it.
  const planned = state && proposedPlan(state)

  const answer = (item: ItemId, choice: string, values?: Values) =>
    acting.act(
      named("your answer", () =>
        engine.command(
          "agents.answer",
          { item, choice, ...(values && { values }) },
          project
        )
      )
    )
  // A No Space draft shows its settings as another Project of its
  // machine reads them, and they go as shown. Before one read them, it
  // shows no mode: what its Person chose of the rest goes with the mode
  // the engine gives a new Thread in its new Project, which follows the
  // fence (ADR 0083), and with nothing chosen the engine decides it all.
  const drafted = async (target: ProjectId): Promise<Settings | null> => {
    if (everyDefaults?.[harness]) return draftOf(harness) ?? null
    if (Object.keys(drafts.by).length === 0) return null
    const { settings: own, offer } = await engine.call(
      "agents.defaults",
      { harness },
      { project: target }
    )
    return draftedOn(harness, drafts, own, offer, harnesses)
  }
  /** Sends `text`, as the act `what` names; an existing Thread changes to
   * `next` first, if given. It answers the message `replies` names, if one
   * (#2742, row 68). Where `told` is given, as the place that writes the
   * messages gives it (#4422), why it did not go is said to it alone, and
   * not drawn here. */
  const go = async (
    text: string,
    images: Image[],
    steer: boolean,
    next?: Settings,
    what = "your message",
    replies?: string,
    told?: (why: string) => void,
    went?: () => void
  ) => {
    const discussion = discussing(project, thread, state?.sideOf)
    const no = text && state ? declined(state) : undefined
    let target = project
    const run = async () => {
      // A model picked just now may start it on another account, which its
      // composer is not told yet: its Person sees first what it runs with
      // there, as its mode.
      if (thread === null && picked && first.waiting) {
        const { harness: on, model } = picked
        const now = await askStartsOn(engine, on, model, true)
        if (now.starts && now.starts.id !== harness)
          throw new Refused({
            code: "conflict",
            message: `With this model, the Task starts on ${harnessName(harnesses, now.starts.id)}. Send again to start it there.`,
          })
      }
      target = await ensureProject()
      const message: Params<"agents.send"> = {
        // A new Thread starts as its composer shows; an existing one runs
        // with its own settings, which the bar changes as it goes.
        ...(thread === null ? { harness } : { thread }),
        text,
        images: images.map(({ id }) => id),
        settings: thread === null ? await drafted(target) : (next ?? null),
        steer,
        from,
        // Said only as its Person chose: else its engine starts it
        // as its Project's settings say.
        ...(copy !== undefined && { copy }),
        ...(newArc && { arc: newArc }),
        ...discussion,
        ...(replies && { replies }),
      }
      return sendSaying(
        no,
        (asked) =>
          act("agents.send", { ...message, ...(asked && { asked }) }, target),
        (no) => act("agents.answer", no, target)
      )
    }
    // A send clears the last one's problem line, as `useAct` does.
    if (told) sending.clear()
    const sent = told
      ? await run().catch((error: unknown) => void told(problem(error, what)))
      : await sending.act(named(what, run))
    if (sent) wroteTo.put(thread ?? sent.task, true)
    if (sent && thread && discussion.discusses)
      discussed(project, thread, discussion.discusses, sent.turn)
    if (sent && thread === null) {
      went?.()
      leavesFrom(draft, sent.task)
      starts(draft, sent.task)
      // Its words keep the size they were given before it was made.
      keepZoom(zoomKey(sent.task), zoomOf(zoomKey(null)))
      keepZoom(zoomKey(null), 1)
      const title = newArc?.title ?? args.title
      // What is a draft's alone goes; its hidden details card stays so.
      const next = {
        thread: sent.task,
        harness,
        title,
        ...(now.current.details === false && { details: false as const }),
      }
      if (target !== project || args.scratch)
        open({ kind: "agents.task", args: next }, "instead", target)
      else update(next)
    }
    return sent !== undefined
  }
  // Words from the Banda menu start the Thread as the Pane opens, with its
  // Harness's settings (ADR 0017, decision 6). They leave the Pane's args
  // first, so they go once. With its machine out of reach they go at
  // once, to be refused, never to start a Thread by themselves once it is
  // back (ADR 0082, decision 16); words that did not go wait in the
  // composer. So do they while its engine answers nothing: the Pane is
  // drawn again as its machine shows away.
  const { state: reach } = useStatus(engine)
  const out = reach === "away" || reach === "refused" || engine.stale
  const reading = { out, every, first }
  const whenRead = useWhenRead(engine, args.picks, reading, go)
  const [unsent, setUnsent] = useState<{ text: string }>()
  const took = useRef<string>(undefined)
  useEffect(() => {
    if (thread !== null || !args.ask) return
    if ((unplaced ? !startsOn : !defaults) && !out) return
    const { ask, ...rest } = args
    update({ ...rest, kept: true })
    // Once, though the Pane is drawn again before its args lose them.
    if (took.current === ask) return
    took.current = ask
    void go(ask, [], false).then((went) => went || setUnsent({ text: ask }))
  })

  // While a started Thread's machine is away, stopped, on another build
  // or connecting, a message waits for it, by Send itself (ADR 0105, Q2),
  // for 10 minutes from now, unless the Person keeps it longer. A new
  // Thread's first words stay in its composer. It keeps what its Pane
  // shows before that machine answers: its title and its Harness's name,
  // and the queue its Project (Q6).
  const queued = useQueue()
  const on = useWaitsOn(project, { args }, reach)
  // Nothing a place wrote waits, where a reload would lose it (#4422).
  const whenBack =
    thread !== null && on !== undefined && !writes
      ? (now: number) => whenBackTitle(on, now + KEEP, now)
      : undefined
  const sendWhenBack = (text: string, images: Image[], replies?: string) => {
    if (thread === null) return false
    // Fixed now: each send of it is this one command.
    const command = newId()
    const target = destinationOf(project, thread)
    const discussion = discussing(project, thread, state?.sideOf)
    wroteTo.put(thread, true)
    const queuedHere = queued.add(
      {
        call: {
          method: "agents.send",
          params: {
            thread,
            text,
            images: images.map(({ id }) => id),
            settings: null,
            steer: false,
            from,
            ...discussion,
            ...(replies && { replies }),
          },
          command,
        },
        project,
        item: thread,
        text,
        // To show, and to put back with its words.
        carried: images,
        pane: {
          kind: "agents.task",
          args: { thread, harness, title: state?.title ?? args.title },
        },
        shows: {
          to: name,
          ...(offer.skills.length > 0 && {
            skills: offer.skills.map((skill) => skill.name),
          }),
        },
        at: Date.now(),
      },
      // By the Pane it is written in, as the queue finds its machine.
      { args }
    )
    if (queuedHere && state && target && discussion.discusses)
      queuedDiscussion(target, command, state.at)
    return queuedHere
  }
  // What comes back to this Thread that no Window takes, as in a window
  // of its own, goes back into its draft here, and is said here where
  // only this window shows the Thread.
  // Heard for a Thread of this machine too, whose messages never wait:
  // the Thread does not ask where it is.
  useEffect(
    () =>
      thread === null
        ? undefined
        : queued.onBack(
            (back) => back.wait.project === project && (tellBack(back), true),
            { item: thread }
          ),
    [queued, project, thread]
  )
  // Implement turns plan mode off and asks for the plan, in one command.
  const implement = () => {
    if (settings)
      void go(IMPLEMENT, [], false, { ...settings, plan: false }, "Implement")
  }
  // A turn's changes open in the git module's Diff, on that Turn: in the
  // Diff already open, or beside the Thread, in its Group (ADR 0034; ADR
  // 0065, decision 7).
  const openDiff = (turn: string, path?: string) => {
    if (thread !== null)
      open(turnDiffPane(thread, turn, path, state?.copy), "group")
  }
  /** Says whether the turn's machine took it. */
  const stop = async (turn: TurnView): Promise<boolean> =>
    (await acting.act(
      named("Stop", () => stopTurn(engine, turn.id, project))
    )) !== undefined
  const retry = (turn: TurnView) =>
    void acting.act(
      named("Try again", () => act("agents.retry", { turn: turn.id }))
    )
  // To another account or Harness from its next turn (ADR 0078).
  const moveTo = (harness: string) =>
    void acting.act(async () => {
      if (thread === null) return
      await act("agents.switch", { thread, harness })
    })
  // Wakes, moves and sends again in one command (ADR 0078, decision 6).
  const retryOn = (turn: TurnView, harness: string, model?: OtherModel) =>
    void acting.act(
      named(
        `Go on with ${model?.name ?? harnessName(harnesses, harness)}`,
        () =>
          act("agents.go_on", { turn: turn.id, harness, model: model?.value })
      )
    )
  // The fork opens here, as a Thread picked in the sidebar does.
  const fork = (turn: TurnView) =>
    void acting
      .act(
        named("Fork", () =>
          engine.command("agents.fork", { turn: turn.id }, project)
        )
      )
      .then((forked) => forked && update({ ...forked, harness }))
  // The Copy the Thread works in, by its name (ADR 0145).
  const worksIn = state?.copy
  return {
    live,
    /** A Thread not yet started is in no Project. */
    none,
    /** Where a Thread not yet started will work (ADR 0145), as its Person
     * chose: in a Copy of its own, or its Project's folder; neither, and
     * its Project's settings say; and how to choose. None of it for one
     * in No Project. */
    works: placed ? { copy, choose: chooseCopy } : undefined,
    /** Whether the Person looks at the Thread, not only passes it. */
    looking,
    /** For the Pane's pointer and key inputs, which count as looking. */
    acted,
    /** The Thread once it has loaded. */
    state,
    /** The turn that runs now, if one does. */
    turn: state && working(state),
    harness,
    /** The Harness's name, as the Thread speaks of its Agent. */
    name,
    /** What a sentence calls it: `Claude`. */
    short,
    reader,
    /** Whether a message is on its way. */
    sending: sending.busy,
    /** Whether any other command is. */
    acting: acting.busy,
    /** Why the last command did not go, if it did not. */
    problem: sending.problem ?? acting.problem,
    /** The Banda menu's words, once they did not go: for the composer. */
    unsent,
    settings,
    offer,
    configure,
    /** The model a draft shows is picked: the one before is no more. */
    pickAgain:
      thread === null && settings ? () => chose(settings, true) : undefined,
    /** Starts the new Thread on `next` instead. */
    startOn: (next: string) =>
      update({ ...args, harness: next, wanted: undefined }),
    /** The account chosen that this machine has not, by its name. */
    lacks:
      thread === null && offered.length > 0 && same === undefined
        ? wanted?.name
        : undefined,
    /** What a new Arc is asked to be; none for a Task. */
    newArc,
    /** The account a new Thread starts on, as its machine says. */
    startsOn,
    /** A first message written before the machine names an Account waits. */
    waitingForAccount: machineChooses && first.waiting,
    /** Whether its mode shows: in No Project, once another Project read
     * it; before, the engine gives it (`drafted`). */
    /** What each account starts with was read, though the one it starts on
     * may have refused: its Person can pick another. */
    canPick: everyDefaults !== undefined,
    modeShown: !unplaced || everyDefaults?.[harness] !== undefined,
    /** Whether the Thread plans first, when its Harness offers plans. */
    plan: offer.plans || settings?.plan ? settings?.plan : undefined,
    setPlan: (plan: boolean) => settings && configure({ ...settings, plan }),
    /** Where the composer keeps its draft (`useDraftKey`). */
    draft,
    /** What the Person sent, for ↑ in the composer. */
    history: () => (state ? sent(state) : []),
    images,
    findFiles,
    keep,
    asking,
    planned,
    /** It answers the message `replies` names, if one (#2742, row 68).
     * Why one did not go it says to `told` alone, if given: the place
     * that writes the messages says it (#4422). */
    send: async (
      text: string,
      images: Image[],
      steer: boolean,
      replies?: string,
      told?: (why: string) => void,
      went?: () => void
    ) => {
      if (told && machineChooses && (!harness || first.refusal)) {
        told(
          first.refusal ??
            "No account is on. Set up an Agent in Settings → Agents on the machine."
        )
        return false
      }
      // Until its page came, the composer knows none of the window's own
      // commands: one would go to the Agent as words.
      const own = thread === null || state ? undefined : ownWord(text)
      if (own !== undefined) {
        const why = `${own} cannot go yet. Send it once the Task has loaded.`
        void (told ?? toast)(why)
        return false
      }
      if (whenBack) return sendWhenBack(text, images, replies)
      const say = whenRead ? ((await sending.act(whenRead)) ?? go) : go
      return say(text, images, steer, undefined, undefined, replies, told, went)
    },
    /** Send's tooltip at `now` while a message waits for the machine, as
     * Send then does: "Sends once arc is back, until 14:42 ↵"; none while
     * it goes. */
    whenBack,
    /** Says one of the window's own commands does not wait so. */
    ownHeld:
      whenBack &&
      ((word: string) =>
        void toast(`${word} cannot go yet. Send it once ${on} is back.`)),
    /** The messages that wait for the machine, sent to this Thread. */
    waitsHere,
    whenBackActions: actionsFor(queued),
    implement,
    answer,
    openDiff,
    stop,
    retry,
    retryOn,
    moveTo,
    /** Forks the Thread at the end of `turn` and opens the fork. */
    fork,
    /** Takes the Thread back to before `turn`'s message: true once it
     * went, and the Pane's to put `message` back. Where the answer was
     * lost, `message` goes to the draft as the turn leaves (#3868). With
     * `files`, for a Thread in a Copy, the Copy's files go back first to
     * how they were as the turn began (ADR 0153): git's to do, before the
     * rewind's fact lets its checkpoints go. */
    rewind: async (turn: TurnView, { body }: Item, files = false) => {
      // One that waits is let go while this one is asked, and waits on
      // where this one did not go: else both would put a message back.
      const waits = unsure?.thread === thread ? unsure : undefined
      if (waits) setUnsure(undefined)
      let lost: Unsure | undefined
      const went = await acting.act(
        named("Edit", () => {
          const copy = files && thread !== null && worksIn !== undefined
          return rewindTo(
            engine,
            project,
            turn.id,
            () => {
              if (thread === null || body.kind !== "message") return
              const back = () => putBack(thread, body.text, body.images)
              lost = { thread, turn: turn.id, last: lastOf(state), back }
            },
            copy ? { thread, worksIn } : undefined
          )
        })
      )
      // Another asked meanwhile may wait by now: it stays.
      if (!went) setUnsure((now) => lost ?? now ?? waits)
      return went
    },
    /** What "Edit from here" asks of the files, as the Thread's acts
     * take it: in a Copy, how many of its files would go back with a
     * rewind to before `turn`'s message, none where Banda kept no
     * checkpoint of them; in its Project's folder, whether its machine
     * keeps no history of them, as it has no Git (#3361). */
    rewinding:
      thread === null
        ? {}
        : worksIn !== undefined
          ? {
              rewindable: (turn: TurnView) =>
                engine
                  .in(worksIn)
                  .call(
                    "git.rewindable",
                    { thread, turn: turn.id },
                    { project, once: true }
                  )
                  .then((answer) => answer.files ?? null),
            }
          : {
              noHistory: () =>
                engine.call("git.status", {}, { project, once: true }).then(
                  (status) =>
                    status.set_up && status.problem
                      ? {
                          says: status.problem,
                          onSetUp: setUpOf(run, project, harness),
                        }
                      : undefined,
                  () => undefined
                ),
            },
    ...inQueue,
  }
}
