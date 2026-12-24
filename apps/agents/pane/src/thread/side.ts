/** Opening a Task's side chat, in the window or in a place that writes
 * for it (ADR 0209). Both ask the same engine for the tab. */
import { useLayoutEffect } from "react"
import type { Engine, ProjectId } from "@banda/contract"
import type { ThreadId } from "@banda/contract/agents"
import { toast } from "@banda/ui/components/sonner"
import { problem } from "@banda/ui/lib/words"
import { scoped } from "@banda/ui/module"
import { paneOf, type PaneProps } from "@banda/ui/pane"
import { threadPane } from "../ThreadPane"
import { drafted } from "../composer/drafts"
import { sideWords } from "../composer/slash"
import { THREAD } from "../scopes"
import { quoteIn } from "./ask-about"
import { destinationOf, discussed, openedSide, switching } from "./Outcome"
import type { Send } from "./placed"
import { type ThreadArgs, threadArgs } from "./session"
import { sidePane } from "./SidePane"
import { useSideQuestion } from "./SideQuestion"
import type { ThreadState } from "./state"

/** The window action, by `project` and `item`. */
export const OPEN_SIDE = "agents.side.open"

/** Only the Task's own key reads its selection for the side draft.
 * The ordinary open by ID remains available to an Agent (ADR 0127). */
export const askInSide = scoped(THREAD, {
  id: "agents.task.side",
  title: "Ask in side chat",
  section: "Task",
  keys: [{ code: "KeyS", primary: true, shift: true }],
  runsAsPerson: true,
})

// Two Questions can open the same tab. Only the last choice may name
// the answer field, even when the first reply arrives last.
const opening = new Map<string, symbol>()
const key = (project: ProjectId, task: ThreadId) => project + "\n" + task

type SideWords = { ask?: string; question?: string; quote?: string }

/** Every Send keeps its own Question. The phone sends `first` before
 * changing message boxes. A quote only goes into the editor. */
export async function openSide(
  engine: Engine,
  project: ProjectId,
  task: ThreadId,
  question: string | undefined,
  show: (thread: ThreadId) => void,
  {
    first,
    quote,
    native,
    present,
  }: {
    first?: string
    quote?: string
    native?: boolean
    present?: () => boolean
  } = {}
) {
  const id = key(project, task)
  const choice = Symbol()
  opening.set(id, choice)
  try {
    const {
      answer: { thread },
      at,
    } = await engine.commandAt("agents.side_chat", { thread: task }, project)
    // The window can have moved the Task to another Project. Check
    // before setting a destination, opening a tab or sending to it.
    if (present && !present()) return
    const send = (text: string) =>
      engine.command(
        "agents.send",
        { thread, text, ...(question && { discusses: question }) },
        project
      )
    const sent = first && quote === undefined ? await send(first) : undefined
    if (opening.get(id) === choice) {
      // Quoting into an existing discussion leaves its answer field alone.
      if (quote === undefined || destinationOf(project, thread)?.task !== task)
        openedSide(
          project,
          thread,
          task,
          question,
          // A new side writes thread.started. No fact means reuse.
          // The phone's draft can outlive both a card and the whole page.
          !!question && !first && (native ? at == null : drafted(thread))
        )
      if (sent) discussed(project, thread, question, sent.turn)
      show(thread)
      if (quote) quoteIn(project, thread, quote)
    }
    return {
      thread,
      send: async (text: string) => {
        const sent = await send(text)
        discussed(project, thread, question, sent.turn)
        return sent
      },
    }
  } finally {
    if (opening.get(id) === choice) opening.delete(id)
  }
}

/** A late reply cannot reopen a tab once the phone left the Task. */
export function useSide(
  props: PaneProps<ThreadArgs>,
  state: ThreadState | undefined,
  narrow: boolean
) {
  const {
    project,
    args: { thread },
    writes,
  } = props
  useLayoutEffect(() => {
    if (!thread || writes?.tabs !== "front") return
    return () => {
      opening.delete(key(project, thread))
    }
  }, [project, thread, writes])
  const side = sideOf(props, state, narrow)
  const { heading, note, jump } = useSideQuestion(
    project,
    thread,
    state,
    side.reveal
  )
  return {
    ...side,
    heading,
    note,
    afterDraft: side.revealAfterDraft ? jump : undefined,
  }
}

/** The window runs its action. A place that writes for the Thread has
 * no window: it selects the Pane it is given and keeps its own drafts. */
export function sideOf(
  {
    engine,
    project,
    run,
    args: { thread },
    writes,
    open,
  }: Pick<
    PaneProps<ThreadArgs>,
    "engine" | "project" | "run" | "args" | "writes" | "open"
  >,
  state: Pick<ThreadState, "sideOf"> | undefined,
  narrow = false
) {
  const task = state && !state.sideOf && thread
  const side =
    // The form behind the tab stays mounted with its answer field.
    writes?.tabs && task
      ? (words: SideWords) =>
          openSide(
            engine,
            project,
            task,
            words.question,
            (thread) => open(paneOf(sidePane, { thread }), "group"),
            { first: words.ask, quote: words.quote, native: true }
          )
      : undefined
  const launch =
    !task || (!run && !side)
      ? undefined
      : (words: SideWords) => {
          if (side) {
            void side(words).catch((error: unknown) =>
              toast.error(problem(error, "Side chat"))
            )
          } else {
            run?.(OPEN_SIDE, { project, item: task, ...words })
          }
        }
  const onSide =
    launch &&
    ((ask: string, question?: string) =>
      launch({ ...(ask && { ask }), ...(question && { question }) }))
  const onQuote = launch && ((quote: string) => launch({ quote }))
  // The box can receive focus before agents.task arrives, including
  // just as the machine goes away. Keep the text until Send can check
  // the Question's parent and include its ID.
  const question = () =>
    thread ? destinationOf(project, thread)?.question : undefined
  const blocked = () => {
    if (thread && switching(project, thread))
      return "Choose which question to discuss before sending."
    if (!state && question())
      return "Wait for the side chat to load before sending."
  }
  // The composer keeps feedback for this Question only. A refusal or
  // a machine out of reach must not say the chat is still loading.
  const forComposer = (held: string | undefined, loading: boolean) => {
    const id = question()
    return {
      onSide,
      held: held ?? blocked(),
      discussion: id ? { id, loading: loading && !held } : undefined,
    }
  }
  // An early command, or one in a tab of its own, must not become
  // a message of the visible Thread by accident.
  const writing = (send: Send): Send =>
    !writes?.tabs
      ? send
      : async (text, images, steer, told) => {
          const why = blocked()
          if (why) {
            told(why)
            return false
          }
          const ask = sideWords(text)
          if (ask === undefined) return send(text, images, steer, told)
          if (!side) {
            told("Open a Task first to use /side.")
            return false
          }
          try {
            await side({ ask })
            return true
          } catch (error) {
            told(problem(error, "Side chat"))
            return false
          }
        }
  const parent = state?.sideOf
  const reveal = () => {
    if (!parent) return
    const pane = paneOf(threadPane, threadArgs({ thread: parent }))
    if (writes?.tabs === "front") open(pane, "group")
    else run?.("pane.pick", { project, pane })
  }
  // Keep the side tab focused if the answer is already in sight.
  const revealAfterDraft = writes?.tabs === "front" || narrow
  return { onSide, onQuote, writing, reveal, revealAfterDraft, forComposer }
}
