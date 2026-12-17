/**
 * The pull requests a Task links, as the section Pull requests of its
 * details in the new window (#2742, rows 45 and 47; #3827): its sum says
 * how the one stands, or how many are open, and a row for each opens its
 * Pane beside the Task. It reads them off the Task's item, where the App's
 * Watch puts them for the sidebar (`items.ts`), and asks GitHub nothing.
 * The old window has none.
 */
import { useStore } from "@banda/core/react"
import {
  type DetailsProps,
  DetailsRow,
  DetailsSection,
  SectionFold,
} from "@banda/ui/components/thread-details"
import {
  PULL_COLOUR,
  PULL_SAID,
  type PullState,
  pullStateOf,
} from "@banda/ui/lib/pulls"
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
import { nextStep, noVerdict, sumOf } from "./items"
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
  const folded = !fold.open || !!fold.arranged
  const first = pulls[0]!
  const stateOfFirst = pullStateOf(first)
  return (
    <DetailsSection
      name={pulls.length > 1 ? "Pull requests" : "Pull request"}
      sum={
        <span className="truncate">
          {sumOf(pulls, folded)}
          {/* Keep the most urgent open PR audible even while folded. */}
          {folded &&
            pulls.length > 1 &&
            first.snapshot?.state === "open" &&
            stateOfFirst && (
              <span className="sr-only">
                , #{first.number} {PULL_SAID[stateOfFirst]}
              </span>
            )}
        </span>
      }
    >
      {pulls.map((pull) => {
        const state = pullStateOf(pull)
        const Icon = state ? ICON[state] : GitPullRequestIcon
        const title = pull.snapshot?.title
        const step = nextStep(pull)
        const words = [
          title,
          `#${pull.number}`,
          state ? PULL_SAID[state] : noVerdict(pull),
          step,
          "Open beside the Task",
        ]
          .filter(Boolean)
          .join(" · ")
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
                <span>#{pull.number}</span>
              </span>
            }
            onClick={() => open(paneOf(pullPane, { pull: pull.url }))}
          >
            {title}
          </DetailsRow>
        )
      })}
    </DetailsSection>
  )
}

/** The pull requests in Threads' Slot `thread.details`. */
export const pullsDetails: Filler<"thread.details"> = {
  id: "pulls.linked",
  slot: "thread.details",
  maybe: true,
  Fill: PullsDetails,
}
