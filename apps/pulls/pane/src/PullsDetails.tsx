/**
 * The pull requests a Task links, as the section Pull requests of its
 * details in the new window (#2742, rows 45 and 47; #3827): its sum says
 * how the one stands, or how many are open, and a row for each opens its
 * Pane beside the Task. It reads them off the Task's item, where the App's
 * Watch puts them for the sidebar (`items.ts`), and asks GitHub nothing.
 * The old window has none.
 */
import type { Pull } from "@banda/contract/pulls"
import { useStore } from "@banda/core/react"
import {
  type DetailsProps,
  DetailsRow,
  DetailsSection,
  SectionFold,
} from "@banda/ui/components/thread-details"
import { PULL_COLOUR, type PullState } from "@banda/ui/lib/pulls"
import { cn } from "@banda/ui/lib/utils"
import { paneOf } from "@banda/ui/pane"
import type { Filler } from "@banda/ui/slots"
import {
  CircleCheckIcon,
  CircleXIcon,
  GitMergeIcon,
  GitPullRequestClosedIcon,
  GitPullRequestIcon,
  LoaderCircleIcon,
  type LucideIcon,
} from "lucide-react"
import { useContext } from "react"
import { headOf, rowOf } from "./details"
import { pullPane } from "./PullPane"
import { items } from "./threads"

const ICON: Record<PullState, LucideIcon> = {
  passed: CircleCheckIcon,
  failed: CircleXIcon,
  running: LoaderCircleIcon,
  merged: GitMergeIcon,
  closed: GitPullRequestClosedIcon,
}

function PullsDetails({ project, thread, open }: DetailsProps) {
  const pulls = useStore(
    items,
    (lists) => lists[project]?.find(({ id }) => id === thread)?.pulls
  )
  const fold = useContext(SectionFold)
  if (!fold || !pulls?.length) return null
  const { name, sum, spoken } = headOf(pulls, !fold.open || !!fold.arranged)
  return (
    <DetailsSection
      name={name}
      sum={
        <span className="truncate">
          {sum}
          {spoken && <span className="sr-only">{spoken}</span>}
        </span>
      }
    >
      <PullRows pulls={pulls} open={open} />
    </DetailsSection>
  )
}

/** DetailsSection mounts its children only while open. */
function PullRows({
  pulls,
  open,
}: {
  pulls: readonly Pull[]
  open: DetailsProps["open"]
}) {
  return pulls.map((pull) => {
    const { state, title, step, number, words } = rowOf(pull)
    const Icon = state ? ICON[state] : GitPullRequestIcon
    return (
      <DetailsRow
        key={pull.url}
        icon={
          <Icon
            aria-hidden
            className={cn(
              state && PULL_COLOUR[state],
              state === "running" && "motion-safe:animate-spin"
            )}
          />
        }
        title={words}
        aria-label={words}
        end={
          <span className="flex items-center gap-1.5 text-meta whitespace-nowrap text-muted-foreground">
            {step && <span>{step}</span>}
            <span>{number}</span>
          </span>
        }
        onClick={() => open(paneOf(pullPane, { pull: pull.url }))}
      >
        {title}
      </DetailsRow>
    )
  })
}

/** The pull requests in Threads' Slot `thread.details`. */
export const pullsDetails: Filler<"thread.details"> = {
  id: "pulls.linked",
  slot: "thread.details",
  maybe: true,
  Fill: PullsDetails,
}
