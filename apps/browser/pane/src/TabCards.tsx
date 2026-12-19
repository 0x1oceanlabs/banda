/**
 * A machine's tab as one card on its Task's composer (ADR 0132, #2030):
 * the browser's part of Threads' Slot `thread.docked`. Each tab of the
 * Task has a card, always in sight: the page, the machine it is open on,
 * how it stands and what the Person can do with it now. Watch, Stop,
 * Let drive again, the handoff and the site's Question are states of
 * that one card, and the one door to the tab from its Task. Two cards
 * show; more fold into one line, and a tab that waits for the Person
 * always shows, first.
 *
 * A tab of the Task that appears while the Task is shown and its turn
 * runs opens beside it by itself, once in a window's run, and the
 * Person's Pane keeps the focus. Not on a phone, where it would take
 * the Person out of the Task: the card opens it there, the whole screen.
 */
import type { ProjectId } from "@banda/contract"
import type { SeenTab } from "@banda/contract/browser"
import { useMachineOf } from "@banda/core/react"
import { Button } from "@banda/ui/components/button"
import { MachineMark } from "@banda/ui/components/machine-icon"
import { usePhone } from "@banda/ui/hooks/use-phone"
import { kept } from "@banda/ui/lib/kept"
import { cn } from "@banda/ui/lib/utils"
import type { DockedProps, Filler } from "@banda/ui/slots"
import { ChevronRightIcon, EyeIcon } from "lucide-react"
import {
  useEffect,
  useLayoutEffect,
  useMemo,
  useState,
  useSyncExternalStore,
} from "react"
import { said } from "./MachineView"
import { useMachineTabs } from "./machine-tabs"
import { PageIcon } from "./TabsInView"
import { hearBeside, watchBeside, watchedBeside } from "./placing"
import {
  type Act,
  askNote,
  askWords,
  type Card,
  cardsOf,
  moreWords,
} from "./tab-cards"
import type { Watched } from "./tabs"
import {
  answerSite,
  handBackThere,
  useListedThread,
  windowNow,
} from "./threads"

/** A machine's name and icon, as its mark takes them. */
type Named = React.ComponentProps<typeof MachineMark>["named"]

/** The tabs this device showed by itself already, each by its Project
 * and its id, with when: one the Person stopped watching stays away, after
 * a reload of the window too (#4316). A day on, its id may be another
 * tab's, as of a Project that went to another machine: it counts no more.
 * Kept as soon as it is placed, whether a Pane took it or one showed it. */
const shownOnce = kept(
  "banda.browser.shown-once",
  (value) => typeof value === "number"
)
const SHOWN_FOR = 24 * 60 * 60 * 1000

/** A listed tab, as `watchBeside` takes it. */
const watchedOf = (tab: SeenTab): Watched => ({ tab: tab.id, url: tab.url })

const NO_CARDS: ReturnType<typeof cardsOf> = { shown: [], more: [] }

function TabCards({ engine, project, thread, claim }: DockedProps) {
  const listed = useListedThread(project, thread)
  const agent = listed?.agent
  const running = listed?.began !== undefined
  const tabs = useMachineTabs(engine, project)
  const phone = usePhone()
  // The machine that has the Task's Project, as the directory says.
  const machine = useMachineOf(project, undefined)?.shown?.named
  const { shown, more } = useMemo(
    () =>
      agent === undefined
        ? NO_CARDS
        : cardsOf(tabs, { thread, agent, running }),
    [tabs, thread, agent, running]
  )
  const [unfolded, setUnfolded] = useState(false)

  // By itself, beside the Task: each of its tabs once, while its turn
  // runs. The card is drawn whether its call's line is, so a folded
  // group of calls hides no tab.
  useEffect(() => {
    if (phone || !running) return
    const window = windowNow()
    if (!window) return
    // In the order they opened, so the one opened last shows, but the
    // one its Agent is in now last of all (#4257).
    // All at once, so two that came together open one Pane (#4292).
    const byOf = (tab: SeenTab) => `${project}:${tab.id}`
    const now = Date.now()
    const seen = [...shown, ...more].map((card) => card.tab)
    const unshown = (once: Readonly<Record<string, number>>) =>
      seen.filter((tab) => (once[byOf(tab)] ?? 0) + SHOWN_FOR <= now)
    if (unshown(shownOnce.read()).length === 0) return
    // Another window of the device may have shown it meanwhile, but
    // for the moment between this read and the write.
    const tabs = unshown(shownOnce.readAgain()).sort(
      (a, b) => Number(!!a.here) - Number(!!b.here) || a.id - b.id
    )
    if (tabs.length === 0) return
    shownOnce.putAll(tabs.map((tab) => [byOf(tab), now] as const))
    watchBeside(window, { project, thread, tabs: tabs.map(watchedOf) }, false)
  }, [phone, running, shown, more, project, thread])

  if (shown.length === 0) return null
  const name = machine?.name ?? "its machine"
  const draw = (card: Card) => (
    <TabCard
      key={card.tab.id}
      card={card}
      project={project}
      agent={agent}
      machine={machine}
      phone={phone}
      claim={claim}
      onWatch={() => {
        const window = windowNow()
        if (window)
          watchBeside(
            window,
            { project, thread, tabs: [watchedOf(card.tab)] },
            phone
          )
      }}
      onAct={(act) => {
        const tab = card.tab.id
        const { question } = card.tab
        switch (act) {
          case "stop":
            return said(engine.call("browser.stop", { tab }, { project }))
          case "let-drive":
            return said(engine.call("browser.let_drive", { tab }, { project }))
          case "hand-back":
            return said(handBackThere(engine, project, tab))
          default:
            return question && said(answerSite(engine, project, question, act))
        }
      }}
    />
  )
  return (
    <>
      {shown.map(draw)}
      {more.length > 0 && (
        <button
          type="button"
          aria-expanded={unfolded}
          onClick={() => setUnfolded(!unfolded)}
          className="flex items-center gap-1.5 self-start px-3 text-meta text-muted-foreground hover:text-foreground"
        >
          <ChevronRightIcon
            className={cn("size-3 shrink-0", unfolded && "rotate-90")}
          />
          {moreWords(more.length, name)}
        </button>
      )}
      {unfolded && more.map(draw)}
    </>
  )
}

/** The words of each act's button. */
const ACTS: Record<Exclude<Act, "watch">, string> = {
  stop: "Stop",
  "let-drive": "Let drive again",
  "hand-back": "Done — hand back",
  deny: "Deny",
  always: "Always",
  once: "Once",
}

/** `hearBeside` of the window now, for the card's store. */
const hearing = (listener: () => void) => hearBeside(windowNow(), listener)

/** The acts that answer what waits: drawn in the attention's colour. */
const GOES: readonly Act[] = ["hand-back", "once"]

function TabCard({
  card,
  project,
  agent,
  machine,
  phone,
  claim,
  onWatch,
  onAct,
}: {
  card: Card
  project: ProjectId
  /** The Agent of the card's Task, once the window lists it. */
  agent: string | undefined
  /** The machine the tab is open on; none while the window does not
   * know it. */
  machine: Named | undefined
  phone: boolean
  claim: DockedProps["claim"]
  /** Shows the tab: beside the Task, or the whole screen on a phone. */
  onWatch: () => void
  onAct: (act: Exclude<Act, "watch">) => void
}) {
  const { tab, standing, title, site, words } = card
  const name = machine?.name ?? "its machine"
  // Whether the Pane beside the Task shows the tab now: Watch has nothing
  // to open then; a Pane elsewhere is none (#4363). A phone shows one
  // Pane, so never both.
  const shows = useSyncExternalStore(hearing, () => {
    const window = windowNow()
    return !!window && watchedBeside(window, agent, project, tab.id)
  })
  const watched = shows && !phone
  // The site's Question is this card: its Task draws none for it, from
  // the frame this one is drawn in.
  const ask = standing === "asks" ? tab.question?.ask : undefined
  useLayoutEffect(
    () => (ask === undefined ? undefined : claim(ask)),
    [ask, claim]
  )
  const asks = standing === "asks"
  // A card that says more than a line has its acts under its words.
  const column = asks || standing === "handed"
  return (
    <div
      role="group"
      aria-label={asks ? askWords(site, name) : `Tab on ${name}: ${title}`}
      data-tab-card={standing}
      className={cn(
        "flex min-w-0 rounded-card border bg-block text-ui",
        column
          ? "flex-col gap-2 px-3 py-2.5"
          : "flex-wrap items-center gap-x-2.5 gap-y-2 py-2 pr-2 pl-3",
        column && "border-attention/60"
      )}
    >
      {asks ? (
        <>
          <div className="flex min-w-0 items-start gap-2.5">
            <PageIcon
              icon={tab.icon}
              className="mt-0.5 text-muted-foreground"
            />
            <p className="min-w-0 font-medium">
              <span className="font-semibold text-attention">{words}</span>
              {" · "}
              Let this Task use <b className="font-semibold">{site}</b> on{" "}
              {name}?
            </p>
          </div>
          <p className="text-meta text-muted-foreground">{askNote(name)}</p>
        </>
      ) : (
        <button
          type="button"
          title={phone ? "Open this tab" : "Watch this tab beside the Task"}
          onClick={onWatch}
          className="flex min-w-56 flex-1 items-center gap-2.5 text-left"
        >
          <PageIcon icon={tab.icon} className="text-muted-foreground" />
          <span className="grid min-w-0 flex-1 gap-px">
            <span className="truncate font-medium">{title}</span>
            <span className="flex min-w-0 items-center gap-1.5 text-meta text-muted-foreground">
              {standing === "handed" && (
                <span className="shrink-0 font-semibold text-attention">
                  {words}
                </span>
              )}
              {machine && <MachineMark named={machine} form="compact" />}
              <span className="min-w-0 truncate">
                {machine && "· "}
                {site}
                {standing !== "handed" && words && ` · ${words}`}
              </span>
            </span>
          </span>
        </button>
      )}
      <div className="ml-auto flex shrink-0 flex-wrap items-center justify-end gap-1.5">
        {card.acts.map((act) =>
          act === "watch" ? (
            <Button
              key={act}
              variant={watched ? "ghost" : "outline"}
              size="xs"
              title={
                watched
                  ? "This tab shows beside the Task"
                  : phone
                    ? "Open this tab"
                    : "Watch this tab beside the Task"
              }
              onClick={onWatch}
            >
              <EyeIcon />
              {watched
                ? "Watching"
                : standing === "handed"
                  ? "Open tab"
                  : "Watch"}
            </Button>
          ) : (
            <Button
              key={act}
              variant={
                GOES.includes(act)
                  ? "default"
                  : act === "deny"
                    ? "ghost"
                    : "outline"
              }
              size="xs"
              className={cn(
                GOES.includes(act) &&
                  "bg-attention text-popover hover:bg-attention/90",
                act === "deny" && "text-muted-foreground"
              )}
              onClick={() => onAct(act)}
            >
              {ACTS[act]}
            </Button>
          )
        )}
      </div>
    </div>
  )
}

export const tabCards: Filler<"thread.docked"> = {
  id: "browser.tabs",
  slot: "thread.docked",
  Fill: TabCards,
}
