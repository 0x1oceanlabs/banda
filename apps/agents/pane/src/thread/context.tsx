/**
 * What every part of a Thread reads, from its Thread and not through props
 * (ADR 0091, decision 4): its Project, the Thread, the engine, the other
 * host its Project is on, the image reader, the acts, and which of its
 * sub-agents' rows are open. It holds only what does not change while the
 * Thread is drawn, so it re-renders nothing: the acts keep one identity
 * and call the latest the Thread gave.
 */
import {
  createContext,
  useContext,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  useSyncExternalStore,
} from "react"
import type { Engine, ProjectId } from "@banda/contract"
import type {
  CrewId,
  FromTask,
  Item,
  ListedThread,
  SubagentId,
  TurnView,
} from "@banda/contract/agents"
import type { ImageReader } from "../entries/parts/MessageImages"
import type { Opens } from "./screens"
import type { OtherModel } from "./moves"
import { useShownBeside } from "./shown-beside"
import type { NoHistoryOf } from "@banda/ui/components/no-history"
import { toast } from "@banda/ui/components/sonner"
import { problem } from "@banda/ui/lib/words"
import { clock } from "@banda/core/react"
import type { VisualArgs } from "../visual/Frame"

/** What a part of the Thread may ask, named for what it asks, not for who
 * does it: the Pane answers today, `pane.pick` and intents later (ADR
 * 0087, decision 7). */
export type ThreadActs = {
  /** Opens the current file by its whole path on the Project's machine. */
  openFile: (file: string) => void
  /** Opens a turn's changes, on one file if `path` names it. */
  openDiff: (turn: string, path?: string) => void
  /** Opens a Visual in Quick Look, or with `keep` as a Pane of its own,
   * beside the Thread. */
  openVisual: (visual: VisualArgs, keep?: boolean) => void
  /** Opens another Thread, one whose Agent wrote here. */
  openThread: (thread: ListedThread) => void
  /** Opens a Thread of this Project its Agent asked or told, which is of
   * its work: in the new window a tab of its card (#4264). */
  openAsked: (thread: ListedThread) => void
  /** Opens the Task of another Project whose Agent wrote here (ADR
   * 0166), in that Project. */
  openFrom: (from: FromTask) => void
  /** Forks the Thread at the end of `turn`. */
  fork: (turn: TurnView) => void
  /** Takes the Thread back to before `message`, which `turn` ran first;
   * with `files`, its Copy's files too (ADR 0153). */
  rewind: (turn: TurnView, message: Item, files?: boolean) => void
  /** How many of its Copy's files a rewind to before `turn`'s message
   * would put back, none where Banda kept no checkpoint; left out for a
   * Thread that works in its Project's folder. */
  rewindable?: (turn: TurnView) => Promise<number | null>
  /** Where its machine keeps no history of the folder's files, as it has
   * no Git: the engine's words, and its Set up (#3361); none where it
   * does. Left out for a Thread in a Copy, which has Git. */
  noHistory?: () => Promise<NoHistoryOf | undefined>
  /** Sends `turn`'s message again. */
  retry: (turn: TurnView) => void
  /** Moves the Thread to account `harness`, or to `model` where one is
   * picked, then sends `turn`'s message again there: the Person's click on
   * a limit's card (ADR 0093, decision 8). */
  retryOn: (turn: TurnView, harness: string, model?: OtherModel) => void
  /** Puts the Thread off until a time, and with `resume` tries the turn
   * again then (ADR 0074, decision 8); none where it cannot. */
  putOff?: (until: number, resume: boolean) => void
  /** Reads the page of entries before those the Thread shows, as its top
   * comes into view (P4-1), and says whether it did; none where it is
   * read whole. */
  readEarlier?: (all?: boolean) => Promise<boolean>
  /** Reads whole an entry a page cut, `more`, as its Person opens it
   * (P4-1a-2); none where the Thread is read whole. */
  readWhole?: (entry: Item) => Promise<boolean>
  /** Opens the accounts, in Settings → Agents; none where it cannot. */
  accounts?: () => void
  /** How its Person signs in again, below a turn that failed for that. */
  signIn: (turn: TurnView) => React.ReactNode
  /** Opens a web address on this device, through the router (ADR 0106, law 2). */
  openLink: (url: string) => void
  /** Opens sub-agent `sub` beside: its Pane in the Thread's Group, or the
   * one the Thread has, showing it; in that Pane, one level deeper; where
   * the Thread's Pane is alone, over it, as a screen (ADR 0103, decision
   * 21, {@link useOpens}). None where it cannot. */
  openSubagent?: (sub: SubagentId) => void
  /** Opens Crew `crew` beside, in the Crew Pane, on one of its agents if
   * `agent` names it by its phase and index (ADR 0103, decision 22). None
   * where it cannot. */
  openCrew?: (crew: CrewId, agent?: { phase: number; index: number }) => void
  /** Puts a ready message in the composer, after what is written there,
   * for the Person to send or change: Ask Claude to go on (ADR 0103,
   * decision 26). None where nothing is sent. */
  draft?: (text: string) => void
  /** Makes the next message answer `item`, with its quote over the
   * composer (#2742, row 68). Only in an Arc's chat. */
  reply?: (item: Item) => void
  /** Sets the Person's `emoji` on `item`, or takes it back (#2742, rows
   * 68 and 81). Only in an Arc's chat, where the provider makes it. */
  react?: (item: Item, emoji: string, on: boolean) => void
}

export type ThreadAround = {
  /** It is an Arc's chat there: a talk with an assistant (#5597;
   * `arc-chat.ts`). */
  arc: boolean
  /** When `at` was, as its lines say it: by 24 hours in an Arc's chat,
   * whose screen has one clock (#5698), else by the system's. */
  clock: Clock
  engine: Engine
  project: ProjectId
  thread: string
  /** The other host of `hosts.toml` its Project is on (ADR 0081): what
   * this machine would draw from its Project, as a Visual, is not there
   * yet. None for this machine's. */
  host?: string
  reader: ImageReader
  /** Whom the Person writes to, as a reply's quote names its messages:
   * an Arc by its name. */
  agent: string
  acts: ThreadActs
  /** Which sub-agents' rows are open. */
  opened: OpenedRows
}

/**
 * Which sub-agents' rows the Thread has opened in place (ADR 0103,
 * decision 15), kept by the sub-agent and not by its row: a lone row that
 * joins a group as another sub-agent starts beside it is drawn anew, and a
 * group that folds hides its rows, and each opens again as it was left.
 */
export type OpenedRows = {
  has: (sub: SubagentId) => boolean
  set: (sub: SubagentId, open: boolean) => void
  listen: (heard: () => void) => () => void
}

function openedRows(): OpenedRows {
  const open = new Set<SubagentId>()
  const heard = new Set<() => void>()
  return {
    has: (sub) => open.has(sub),
    set: (sub, now) => {
      if (open.has(sub) === now) return
      if (now) open.add(sub)
      else open.delete(sub)
      heard.forEach((hear) => hear())
    },
    listen: (hear) => {
      heard.add(hear)
      return () => void heard.delete(hear)
    },
  }
}

/** When a moment was, in a line's words (`clock`). */
export type Clock = (at: number, now?: number) => string

/** The clock of a chat: an Arc's by 24 hours. */
export const clockFor = (arc: boolean): Clock =>
  arc ? (at, now) => clock(at, now, { hours: 24 }) : clock
const ARC_CLOCK = clockFor(true)

const Around = createContext<ThreadAround | null>(null)

/** What the Thread around this part gives it. */
export function useThreadAround(): ThreadAround {
  const around = useContext(Around)
  if (!around) throw new Error("A Task's part is drawn in a Task.")
  return around
}

/** Whether `sub`'s row is lit: the Thread's Pane beside shows it (ADR
 * 0103, decision 21). */
export function useLit(sub: SubagentId): boolean {
  const { project, thread } = useThreadAround()
  return useShownBeside(project, thread) === sub
}

/** How the sub-agents open from their rows ({@link Opens}). Apart from
 * the rest, as it changes with the window. */
const OpensOf = createContext<Opens>("beside")

/** How the Thread's sub-agents open from their rows, which their buttons
 * say (`openWords`). */
export function useOpens(): Opens {
  return useContext(OpensOf)
}

/** Whether `sub`'s row is open, and how to open or close it. */
export function useOpened(sub: SubagentId): [boolean, (open: boolean) => void] {
  const { opened } = useThreadAround()
  const open = useSyncExternalStore(opened.listen, () => opened.has(sub))
  return [open, (now) => opened.set(sub, now)]
}

/** Gives a Thread's parts what they read: `acts` may be new on every
 * render, and the parts still see one set; and how its sub-agents open,
 * `opens`, none where they do not. */
export function ThreadAroundProvider({
  engine,
  project,
  thread,
  host,
  reader,
  agent,
  acts,
  opens,
  arc = false,
  children,
}: Omit<ThreadAround, "opened" | "arc" | "clock"> & {
  arc?: boolean
  opens: Opens | undefined
  children: React.ReactNode
}) {
  const latest = useRef(acts)
  useLayoutEffect(() => {
    latest.current = acts
  })
  const canPutOff = acts.putOff !== undefined
  const canReadEarlier = acts.readEarlier !== undefined
  const canReadWhole = acts.readWhole !== undefined
  const canSet = acts.accounts !== undefined
  const canOpen = acts.openSubagent !== undefined
  const canOpenCrew = acts.openCrew !== undefined
  const canDraft = acts.draft !== undefined
  const canReply = acts.reply !== undefined
  const canRewindFiles = acts.rewindable !== undefined
  const canKnowHistory = acts.noHistory !== undefined
  const stable = useMemo<ThreadActs>(
    () => ({
      openFile: (file) => latest.current.openFile(file),
      openDiff: (turn, path) => latest.current.openDiff(turn, path),
      openVisual: (visual, keep) => latest.current.openVisual(visual, keep),
      openThread: (other) => latest.current.openThread(other),
      openAsked: (other) => latest.current.openAsked(other),
      openFrom: (from) => latest.current.openFrom(from),
      fork: (turn) => latest.current.fork(turn),
      rewind: (turn, message, files) =>
        latest.current.rewind(turn, message, files),
      ...(canRewindFiles && {
        rewindable: (turn: TurnView) =>
          latest.current.rewindable?.(turn) ?? Promise.resolve(null),
      }),
      ...(canKnowHistory && {
        noHistory: () =>
          latest.current.noHistory?.() ?? Promise.resolve(undefined),
      }),
      retry: (turn) => latest.current.retry(turn),
      retryOn: (...to) => latest.current.retryOn(...to),
      putOff: canPutOff
        ? (until, resume) => latest.current.putOff?.(until, resume)
        : undefined,
      accounts: canSet ? () => latest.current.accounts?.() : undefined,
      readEarlier: canReadEarlier
        ? (all?: boolean) =>
            latest.current.readEarlier?.(all) ?? Promise.resolve(true)
        : undefined,
      readWhole: canReadWhole
        ? (entry) => latest.current.readWhole?.(entry) ?? Promise.resolve(false)
        : undefined,
      signIn: (turn) => latest.current.signIn(turn),
      openLink: (url) => latest.current.openLink(url),
      openSubagent: canOpen
        ? (sub) => latest.current.openSubagent?.(sub)
        : undefined,
      openCrew: canOpenCrew
        ? (crew, agent) => latest.current.openCrew?.(crew, agent)
        : undefined,
      draft: canDraft ? (text) => latest.current.draft?.(text) : undefined,
      reply: canReply ? (item) => latest.current.reply?.(item) : undefined,
    }),
    [
      canPutOff,
      canReadEarlier,
      canReadWhole,
      canSet,
      canOpen,
      canOpenCrew,
      canDraft,
      canReply,
      canRewindFiles,
      canKnowHistory,
    ]
  )
  // Kept by sub-agent IDs, which no other Thread has.
  const [opened] = useState(openedRows)
  const around = useMemo(
    () => ({
      arc,
      clock: arc ? ARC_CLOCK : clock,
      engine,
      project,
      thread,
      host,
      reader,
      agent,
      // A reaction, in an Arc's chat, is the engine's to keep (#4146).
      acts: arc
        ? {
            ...stable,
            react: (item: Item, emoji: string, on: boolean) =>
              void engine
                .command(
                  "agents.react",
                  { thread, item: item.id, emoji, on },
                  project
                )
                .catch((error: unknown) =>
                  toast.error(problem(error, "React"))
                ),
          }
        : stable,
      opened,
    }),
    [arc, engine, project, thread, host, reader, agent, stable, opened]
  )
  return (
    <Around.Provider value={around}>
      <OpensOf value={opens ?? "beside"}>{children}</OpensOf>
    </Around.Provider>
  )
}
