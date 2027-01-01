/**
 * Questions appear in the chat with a count above the composer (ADR 0199).
 * The Thread hands its keys to one Question, including one in another
 * Task that an entry points at (#4099).
 */
import { useLayoutEffect, useMemo, useRef } from "react"
import type { ForYou } from "@banda/ui/lib/for-you"
import type { Engine, ProjectId } from "@banda/contract"
import type { Asking, Item, ThreadId } from "@banda/contract/agents"
import { type Asked, byApp, byHarness } from "../thread/asks"
import { crewAsker } from "../thread/crew"
import { numberIn } from "../composer/drafts"
import { type DetailsSwitch, FOR_YOU } from "../thread/Details"
import { kept } from "../thread/kept"
import { followDiscussions } from "../thread/Outcome"
import type { Followed } from "../thread/live-thread"
import { askerOf } from "../thread/subagents"
import { AskBar } from "./AskBar"
import { aboutOf, keyAnswer, type Press, waitsFor } from "./asking"
import { usePointedEarly } from "./early"
import type { Values } from "./form"
import { StandsInChat, useAsksInChat } from "./InChat"
import { onceEach, questionOf } from "./in-view"
import { type AnswerKeys, QuestionCard } from "./Questions"

export function useThreadAsks({
  engine,
  project,
  thread,
  state,
  claimed,
  listed,
  readEarlier,
  name,
  short,
  running,
  answering,
  onAnswer,
  onSide,
  onGo,
  details,
}: {
  engine: Engine
  project: ProjectId
  thread: ThreadId | null
  state: Followed | undefined
  /** Those an App draws itself, docked in the Slot: they have no card
   * here, and so no keys of one (ADR 0132, #2030). */
  claimed: readonly string[]
  /** All that wait, as the Task's list names them. */
  listed: readonly Asking[] | undefined
  readEarlier: () => Promise<boolean>
  /** The Agent's Harness, and its short name. */
  name: string
  short: string
  /** A turn of the Thread's runs. */
  running: boolean
  answering: boolean
  onSide?: (ask: string, question?: string) => void
  onAnswer: (ask: Item["id"], choice: string, values?: Values) => void
  /** Scrolls the chat to a Question. */
  onGo: (ask: string) => void
  /** The details card's switch. An Arc's has its desk: its line counts
   * all that waits for its Person (`Desk.forYou`) in place of the chat's
   * own, where the desk is not in sight to say it. */
  details: Pick<DetailsSwitch, "desk" | "sees">
}) {
  const { desk } = details
  const list = desk?.forYou ?? []
  const early = usePointedEarly(engine, project, thread, state?.earlier)
  const asks = useAsksInChat(state, claimed, listed, readEarlier)
  const { sideOf, items, earlier } = state ?? {}
  useLayoutEffect(() => {
    if (thread && items && !sideOf)
      return followDiscussions(project, thread, { items, earlier })
  }, [project, thread, sideOf, items, earlier])
  const { open, keyed, stands, says } = asks
  const { onLine: lineBox } = stands
  // Those pointed at before the first page held come first (#4102).
  const pointed = useMemo(
    () => (early.length ? onceEach([...early, ...asks.pointed]) : asks.pointed),
    [early, asks.pointed]
  )
  // The one the keys answer: the Thread's own, or the entry that points
  // at another Task's.
  const own = open.find(({ id }) => id === keyed)
  // One the Agent asked with `ask` holds no turn (ADR 0191), as each one
  // pointed at was (`points.rs` points at no other): while a turn runs
  // beside it, Esc is that turn's Stop, and not the Question's no.
  const stopTakesEsc = (ask: Asked) => running && kept(ask.body)
  const stops = own ? stopTakesEsc(own) : running
  const keys = useRef<AnswerKeys>(null)
  // The cards pointed at draw again only as the keys reach one of them,
  // any entry that points, or leave: not as they move among the Thread's
  // own.
  const pointedKeyed = own ? undefined : keyed
  const points = useMemo(
    () => ({ stands, says, keyed: pointedKeyed, keys, escStops: running }),
    [stands, says, pointedKeyed, running]
  )

  // What names the sub-agent or the Crew's agent that asks.
  const askerIn = ({ body }: Asked) =>
    state &&
    (askerOf(body.sub, state.subagents) ?? crewAsker(body.crew, state.crews))
  const cardOf = (ask: Asked) => (
    <QuestionCard
      // A new Question opens afresh.
      key={ask.id}
      engine={engine}
      project={project}
      item={ask}
      discussion={
        thread && onSide && (!byApp(ask.body) || kept(ask.body))
          ? { task: thread, open: () => onSide("", ask.id), go: onGo }
          : undefined
      }
      about={state && aboutOf(state.items, ask)}
      asker={askerIn(ask)}
      name={name}
      short={short}
      answering={answering}
      onAnswer={(choice, values) => onAnswer(ask.id, choice, values)}
      keys={ask.id === keyed ? keys : undefined}
      escStops={stopTakesEsc(ask)}
    />
  )
  // One of an Arc's desk: to where it is in this chat, as a Question of
  // its own or one it pointed at is; a led Task's that is not here opens
  // its Task.
  const go = (to: ForYou | string) => {
    if (typeof to === "string") return onGo(to)
    // A led Task's: the entry of this chat that points at it, if any.
    const here =
      to.task &&
      pointed.find(
        ({ question }) => question === questionOf(to.task!.project, to.id)
      )
    if (here) onGo(here.id)
    else if (to.task) desk?.open(to.task)
    // A Question of a side chat of the Arc's is not in this chat: its row
    // leads nowhere yet (#5681), and looks for nothing in the chat's past.
    else if (to.item && (to.step || open.some(({ id }) => id === to.id)))
      onGo(to.item)
  }
  // An Arc's line is its desk's list, then what its chat points at in a
  // Task it did not start: that still waits in the chat. A Question of a
  // Task of its own is the desk's to count, or to leave out where its
  // Person archived the Task or put it off: it calls no one then.
  const inList = new Set(
    (desk?.started ?? []).flatMap(({ project, listed }) =>
      (listed.needs ?? []).map(({ id }) => questionOf(project, id))
    )
  )
  const beside = pointed.filter(({ question }) => !inList.has(question))
  const onDesk = (id: string) => list.find((one) => one.id === id)
  // With "For you" in sight the line says only what the desk has not.
  const inSight = desk !== null && details.sees(FOR_YOU)
  const onLine = inSight
    ? []
    : desk
      ? list.map(({ id, words, at, task, who }) => ({
          id,
          who: task?.listed.title ?? who,
          words,
          at,
        }))
      : open.map((ask) => ({
          id: ask.id,
          who: askerIn(ask) ?? (byHarness(ask.body) ? short : undefined),
          words: waitsFor(ask.body),
          at: ask.at,
        }))
  const waits = [...onLine, ...beside]
  const inChat = (id: string) => onDesk(id)?.item ?? id
  /** Shows the first that waits: whether there is one. */
  const toFirst = () => {
    const first = open[0]?.id ?? pointed[0]?.id
    if (first !== undefined) onGo(first)
    return first !== undefined
  }
  return {
    go,
    /** For the entries in the chat: the card of Question `id`, and the
     * place of those they point at. */
    inChat: {
      draw: (id: string) => {
        const ask = open.find((one) => one.id === id)
        return (
          ask && (
            <StandsInChat id={id} stands={stands}>
              {cardOf(ask)}
            </StandsInChat>
          )
        )
      },
      points,
    },
    /** The line over the composer that counts those in the chat, while
     * one of them is out of sight (ADR 0230). */
    line: waits.some(({ id }) => !asks.needsNoLine(inChat(id))) && (
      <AskBar
        ref={lineBox}
        forYou={desk !== null && !inSight}
        waits={waits}
        inView={(id) => asks.inView(inChat(id))}
        onGo={(id) => go(onDesk(id) ?? id)}
      />
    ),
    /** Escape stops the running turn unless it says no to a Question. */
    escStops: running && (keyed === undefined || stops),
    /** Whether one stands open whose form this Pane draws (#4513). */
    open: open.length > 0 || pointed.length > 0,
    /** What `press` in the Pane does to them, if anything; whether it
     * did. */
    press: (press: Press | undefined): boolean => {
      const answer = press && keyAnswer(press)
      if (!answer || (answer === "decline" && stops)) return false
      // With none in sight, Enter shows the first, and answers nothing.
      if (!asks.stillInSight()) return answer === "main" && toFirst()
      return keys.current?.(answer) ?? false
    },
    /** What Enter and Send do with a number alone in the message box,
     * before they send it: they give the answer it marks (#5759), or with
     * none in sight show the first. Whether they did. */
    marked: (): boolean => {
      if (thread === null || !numberIn(thread)) return false
      if (asks.stillInSight()) return keys.current?.("marked") ?? false
      return toFirst()
    },
  }
}
