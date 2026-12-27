/**
 * An Arc's desk (#5598): what its details card holds before the modules'
 * rows, in four sections. "For you" is all that waits for its Person
 * (`forYou`, the one list and the one count of it); "On it", the Tasks
 * it leads that work now; its Plan, as any Task's; and "Keeping an eye
 * on", what Banda watches for it, each by its label with what its Agent
 * meant in grey. A section with nothing in it is not drawn, but "For
 * you", which then says so. A row leads to where the thing is: in its
 * chat, or the Task that has it.
 */
import { useMemo } from "react"
import type { ListedThread } from "@banda/contract/agents"
import { ThreadMark } from "@banda/ui/components/banda-mark"
import { DetailsSection, ROW_HOVER } from "@banda/ui/components/thread-details"
import type { Started } from "@banda/ui/hooks/use-item"
import { useMinute } from "@banda/ui/hooks/use-now"
import { type ForYou, forYou } from "@banda/ui/lib/for-you"
import { worksWords } from "@banda/ui/lib/stand-words"
import { cn } from "@banda/ui/lib/utils"
import { doesOf, lookOf, standOf } from "@banda/ui/status"
import { CircleDotIcon, EyeIcon } from "lucide-react"
import type { ReactNode } from "react"
import { needsOf } from "../list/rows"
import { grouped } from "./led"
import { useLed } from "./LedPane"

/** What Banda watches for a Task, as its list says each. */
type Watched = NonNullable<ListedThread["waits"]>[number]

/** What is on an Arc's desk now. */
export type Desk = {
  forYou: ForYou[]
  onIt: Started[]
  eye: readonly Watched[]
}

/** The desk of the Arc `own`, as its list has it; none for a Task that is
 * no Arc. */
export function useDesk(own: ListedThread | undefined): Desk | null {
  const arc = own?.kind === "arc" ? own : undefined
  const led = useLed(arc?.id ?? null)
  const now = useMinute()
  return useMemo(
    () =>
      arc
        ? {
            forYou: forYou(needsOf(arc), led),
            onIt:
              grouped(led, now).find(({ group }) => group === "Working")
                ?.tasks ?? [],
            eye: arc.waits ?? [],
          }
        : null,
    [arc, led, now]
  )
}

/** Whether there is anything on `desk` but its Plan and its goals. */
export const deskHolds = ({ forYou, onIt, eye }: Desk): boolean =>
  forYou.length + onIt.length + eye.length > 0

/** A line of the desk: a sign, its words, and what is said under them in
 * grey. A button where it leads somewhere. */
function Line({
  sign,
  under,
  onClick,
  title,
  children,
  ...data
}: {
  sign: ReactNode
  under?: ReactNode
  onClick?: () => void
  title?: string
  children: ReactNode
  "data-eye"?: string
}) {
  const look =
    "flex w-full items-start gap-2 rounded-control px-2 py-1 text-left text-ui"
  const inner = (
    <>
      <span className="flex h-5 w-4 shrink-0 items-center justify-center [&_svg]:size-3.5">
        {sign}
      </span>
      <span className="min-w-0 flex-1 wrap-break-word">
        {children}
        {under && (
          <span className="block pt-px pb-0.5 text-meta text-muted-foreground">
            {under}
          </span>
        )}
      </span>
    </>
  )
  return (
    <li {...data}>
      {onClick ? (
        <button
          type="button"
          title={title}
          className={cn(
            look,
            ROW_HOVER,
            "outline-none focus-visible:ring-2 focus-visible:ring-ring"
          )}
          onClick={onClick}
        >
          {inner}
        </button>
      ) : (
        <div className={look}>{inner}</div>
      )}
    </li>
  )
}

const LIST = "flex flex-col pb-0.5"

/** "For you": each thing that waits, and how many they are. */
export function ForYouSection({
  list,
  onGo,
}: {
  list: readonly ForYou[]
  /** Goes to where one is: in the chat, or the Task that asks. */
  onGo: (one: ForYou) => void
}) {
  const count = list.length > 0 && (
    <span className="font-medium text-attention tabular-nums">
      {list.length}
    </span>
  )
  return (
    <DetailsSection name="For you" sum={count}>
      {list.length === 0 ? (
        <p className="px-2 py-1 text-ui text-muted-foreground">
          Nothing needed.
        </p>
      ) : (
        <ol className={LIST}>
          {list.map((one) => (
            <Line
              key={one.id}
              sign={<CircleDotIcon className="text-attention" />}
              under={
                one.task?.listed.title ??
                one.under ??
                (one.step ? undefined : "Asked in this chat")
              }
              title={one.task ? "Open its Task" : "Show in the chat"}
              onClick={one.task || one.item ? () => onGo(one) : undefined}
            >
              {one.words}
            </Line>
          ))}
        </ol>
      )}
    </DetailsSection>
  )
}

/** "On it": the Tasks it leads that work now, each with what it does. */
export function OnItSection({
  tasks,
  onOpen,
}: {
  tasks: readonly Started[]
  onOpen: (task: Started) => void
}) {
  const now = useMinute()
  return (
    <DetailsSection name="On it">
      <ul className={LIST}>
        {tasks.map((task) => {
          const { listed } = task
          const on = listed.waitsOn?.find(({ news }) => !news)
          return (
            <Line
              key={listed.id}
              sign={<ThreadMark listed={listed} {...lookOf(listed, now)} />}
              under={
                standOf(listed, now) === "waits_on" && on
                  ? `Waits on ${on.label}`
                  : worksWords(doesOf(listed), now)
              }
              title="Open the Task"
              onClick={() => onOpen(task)}
            >
              {listed.title}
            </Line>
          )
        })}
      </ul>
    </DetailsSection>
  )
}

/** "Keeping an eye on": what Banda watches for it, by each one's label,
 * with what its Agent said it watches for under it. */
export function EyeSection({ waits }: { waits: readonly Watched[] }) {
  return (
    <DetailsSection name="Keeping an eye on">
      <ul className={LIST}>
        {waits.map(({ label, words }, index) => (
          <Line
            key={index}
            data-eye={label}
            sign={<EyeIcon className="text-muted-foreground" />}
            under={words}
          >
            {label}
          </Line>
        ))}
      </ul>
    </DetailsSection>
  )
}
