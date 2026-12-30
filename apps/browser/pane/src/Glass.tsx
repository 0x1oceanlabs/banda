/**
 * Banda's glass over a page a Thread drives or that waits for the Person
 * (ADR 0029, decision 4): the glow, the cursor, and the pills and cards
 * at its foot, and the words in a slot no page shows in. The Person's
 * own tab and a machine's draw the same.
 */
import { BandaMark } from "@banda/ui/components/banda-mark"
import { Button } from "@banda/ui/components/button"
import { Empty, EmptyContent, EmptyTitle } from "@banda/ui/components/empty"
import { cn } from "@banda/ui/lib/utils"
import { MousePointer2Icon } from "lucide-react"
import type { Driver, Point, SiteAnswer } from "./desktop"
import { useThreadOf, useTitleOf } from "./threads"

/**
 * What Banda draws over a page a Thread drives (ADR 0029, decision 4), in
 * the page's own layer and not in it: a soft glow round it, and a glass
 * pill at its foot with the Thread, the step it takes, and Stop, which
 * stops that Thread there alone. A click on the title goes to the Thread.
 * Its cursor, labelled with the Thread, goes where its hands go before
 * they act.
 */
export function Driving({
  driver,
  onThread,
  onStop,
}: {
  driver: Driver
  onThread: (agent: string) => void
  onStop: () => void
}) {
  const title = useTitleOf(driver.agent)
  return (
    <>
      <Glow />
      {driver.at && <Cursor at={driver.at} title={title} />}
      <DrivingPill driver={driver} onThread={onThread} onStop={onStop} />
    </>
  )
}

/** The pill of a page a Thread drives: the Thread, its step, and Stop. */
export function DrivingPill({
  driver,
  onThread,
  onStop,
}: {
  driver: Driver
  onThread: (agent: string) => void
  onStop: () => void
}) {
  const title = useTitleOf(driver.agent)
  return (
    <Pill label={`${title} drives this tab`} className="pl-2 ring-border">
      <Drives driver={driver} onThread={onThread} />
      <Button
        variant="secondary"
        size="xs"
        className="shrink-0 rounded-full"
        aria-label={`Stop ${title} in this tab`}
        onClick={onStop}
      >
        Stop
      </Button>
    </Pill>
  )
}

/** The soft glow round a page an Agent drives. */
export function Glow() {
  return (
    <div
      aria-hidden
      className="pointer-events-none absolute inset-0 shadow-[inset_0_0_30px_color-mix(in_srgb,var(--primary)_40%,transparent)]"
    />
  )
}

/** Who drives a page, in its pill: its Task's mark, its title, which
 * goes to the Task, and the step it takes. */
function Drives({
  driver,
  onThread,
}: {
  driver: Driver
  onThread: (agent: string) => void
}) {
  const thread = useThreadOf(driver.agent)
  return (
    <>
      <BandaMark
        state={thread?.mark ?? "working"}
        variant="agent"
        playful={0}
        className="size-4"
      />
      <ThreadLink
        title={thread?.title ?? "An Agent"}
        onClick={() => onThread(driver.agent)}
        className="min-w-0 truncate"
      />
      <span className="min-w-0 truncate opacity-70">· {driver.step}</span>
    </>
  )
}

/** Where Banda's glass over a page goes: a pill at its foot, or a card
 * across its foot. */
const PLACES = {
  foot: "bottom-3 left-1/2 max-w-[calc(100%-24px)] -translate-x-1/2 gap-2 rounded-full py-1 pr-1 whitespace-nowrap",
  card: "inset-x-3 bottom-3 flex-wrap gap-2 rounded-control py-2 pr-2 pl-3",
}

/** Banda's glass over a page, which says what a Thread does there or
 * waits for. */
export function Pill({
  label,
  at = "foot",
  className,
  children,
}: {
  label: string
  at?: keyof typeof PLACES
  className: string
  children: React.ReactNode
}) {
  return (
    <div
      role="status"
      aria-label={label}
      className={cn(
        "pointer-events-auto absolute flex items-center bg-popover text-meta text-popover-foreground shadow-float ring-1",
        PLACES[at],
        className
      )}
    >
      {children}
    </div>
  )
}

/** A Thread's title, which goes to the Thread. */
function ThreadLink({
  title,
  onClick,
  className,
}: {
  title: string
  onClick: () => void
  className?: string
}) {
  return (
    <button
      type="button"
      title="Go to the Task"
      onClick={onClick}
      className={cn("font-semibold hover:underline", className)}
    >
      {title}
    </button>
  )
}

/**
 * What Banda draws over a page where the Person stopped a Thread (ADR
 * 0029, decision 6): a pill with the Thread, ringed as what waits for the
 * Person, and the answer that lets it drive there again.
 */
export function Stopped({
  agent,
  onThread,
  onLet,
}: {
  agent: string
  onThread: (agent: string) => void
  onLet: () => void
}) {
  const title = useTitleOf(agent)
  return (
    <Pill
      label={`${title} is stopped in this tab`}
      className="pl-3 ring-attention/60"
    >
      <span className="min-w-0 truncate">
        Stopped <ThreadLink title={title} onClick={() => onThread(agent)} />
      </span>
      <Button
        variant="outline"
        size="xs"
        className="shrink-0 rounded-full"
        onClick={onLet}
      >
        Let drive again
      </Button>
    </Pill>
  )
}

/** A site's answers, as its pill says them. */
const ANSWERS: [SiteAnswer, string][] = [
  ["once", "Once"],
  ["always", "Always"],
  ["deny", "Deny"],
]

/**
 * What Banda draws over a page whose site a Thread may not use yet (ADR
 * 0029, decision 7, B): a pill that asks the Person whether it may, ringed
 * as what waits for them.
 */
export function AskSite({
  agent,
  site,
  opens,
  onThread,
  onAnswer,
}: {
  agent: string
  site: string
  /** The address there the tab goes to once they allow it: the page is
   * another's yet. */
  opens?: string
  onThread: (agent: string) => void
  onAnswer: (answer: SiteAnswer) => void
}) {
  const title = useTitleOf(agent)
  const does = opens ? "open" : "use"
  return (
    <Pill
      label={`${title} asks to ${does} ${site}`}
      className="pl-3 ring-attention/60"
    >
      <span className="size-1.5 shrink-0 rounded-full bg-attention" />
      <span className="min-w-0 truncate">
        Let <ThreadLink title={title} onClick={() => onThread(agent)} /> {does}{" "}
        <b title={opens}>{site}</b>
        {opens && " here"}?
      </span>
      {ANSWERS.map(([answer, words]) => (
        <Button
          key={answer}
          variant={answer === "once" ? "default" : "outline"}
          size="xs"
          className={cn(
            "shrink-0 rounded-full",
            answer === "once" &&
              "bg-attention text-popover hover:bg-attention/90"
          )}
          onClick={() => onAnswer(answer)}
        >
          {words}
        </Button>
      ))}
    </Pill>
  )
}

/**
 * What Banda draws over a page a Thread handed to the Person (ADR 0029,
 * decisions 6 and 7, E; ADR 0049): a card at its foot, ringed as what
 * waits for the Person, that says what is theirs to do there, and hands
 * the tab back once they are done.
 */
export function HandedOver({
  agent,
  why,
  onThread,
  onDone,
}: {
  agent: string
  why: string
  onThread: (agent: string) => void
  onDone: () => void
}) {
  const title = useTitleOf(agent)
  return (
    <Pill
      label={`${title} handed this tab to you`}
      at="card"
      className="ring-attention/60"
    >
      <p className="min-w-0 flex-1 leading-snug">
        <b className="text-attention">Your turn.</b> {why}.{" "}
        <span className="opacity-70">
          <ThreadLink title={title} onClick={() => onThread(agent)} /> waits
          until you hand back the tab.
        </span>
      </p>
      <Button
        size="xs"
        className="shrink-0 bg-attention text-popover hover:bg-attention/90"
        onClick={onDone}
      >
        Done — hand back
      </Button>
    </Pill>
  )
}

/** The cursor of a Thread's hands at `at`, labelled with the Thread: it
 * glides there, as the hands wait for it to. */
export function Cursor({ at, title }: { at: Point; title: string }) {
  return (
    <div
      aria-hidden
      data-cursor={title}
      className="absolute top-0 left-0 flex items-start transition-transform duration-(--dur) ease-out motion-reduce:transition-none"
      style={{ transform: `translate(${at.x}px, ${at.y}px)` }}
    >
      <MousePointer2Icon
        fill="var(--primary)"
        stroke="white"
        strokeWidth={1.6}
        className="-mt-[3px] -ml-[3px] size-[18px] drop-shadow-[0_1px_2px_rgb(0_0_0_/_0.3)]"
      />
      <span className="mt-3 -ml-1 max-w-40 truncate rounded-control bg-primary px-1.5 py-px text-meta font-semibold text-primary-foreground">
        {title}
      </span>
    </div>
  )
}

/** Words in the empty slot, and what to do under them. */
export function Words({
  children,
  action,
}: {
  children: React.ReactNode
  action?: React.ReactNode
}) {
  return (
    <Empty className="h-full bg-tile">
      <EmptyTitle>{children}</EmptyTitle>
      {action && <EmptyContent>{action}</EmptyContent>}
    </Empty>
  )
}
