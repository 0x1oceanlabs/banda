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
import { PULL_COLOUR, PULL_SAID, pullStateOf } from "@banda/ui/lib/pulls"
import { cn } from "@banda/ui/lib/utils"
import { paneOf } from "@banda/ui/pane"
import type { Filler } from "@banda/ui/slots"
import { GitPullRequestIcon } from "lucide-react"
import { useContext } from "react"
import { isOpen, sumOf } from "./items"
import { pullPane } from "./PullPane"
import { items } from "./threads"

function PullsDetails({ project, thread, open }: DetailsProps) {
  const pulls = useStore(
    items,
    (lists) => lists[project]?.find(({ id }) => id === thread)?.pulls
  )
  const fold = useContext(SectionFold)
  if (!fold || !pulls?.length) return null
  const first = pullStateOf(pulls[0]!)
  const dotted = pulls.length > 1 ? pulls.filter(isOpen) : pulls
  return (
    <DetailsSection
      name={pulls.length > 1 ? "Pull requests" : "Pull request"}
      sum={
        <>
          <span aria-hidden className="flex gap-1">
            {dotted.map((pull) => (
              <Dot key={pull.url} pull={pull} />
            ))}
          </span>
          <span>
            {sumOf(pulls)}
            {/* The first most needs the Person (ADR 0076, decision 6). */}
            {pulls.length > 1 && first && isOpen(pulls[0]!) && (
              <span className="sr-only">
                , #{pulls[0]!.number} {PULL_SAID[first]}
              </span>
            )}
          </span>
        </>
      }
    >
      {pulls.map((pull) => {
        const state = pullStateOf(pull)
        return (
          <DetailsRow
            key={pull.url}
            icon={<GitPullRequestIcon />}
            title={`Open #${pull.number} beside the Task${state ? ` · ${PULL_SAID[state]}` : ""}`}
            leads="Open"
            end={
              pulls.length > 1 &&
              (isOpen(pull) ? (
                <Dot pull={pull} />
              ) : (
                <span className="text-meta text-muted-foreground">{state}</span>
              ))
            }
            onClick={() => open(paneOf(pullPane, { pull: pull.url }))}
          >
            {pull.snapshot?.title}{" "}
            <span className="text-muted-foreground">#{pull.number}</span>
          </DetailsRow>
        )
      })}
    </DetailsSection>
  )
}

/** How `pull` stands, as a dot in its state's colour. */
function Dot({ pull }: { pull: Pull }) {
  const state = pullStateOf(pull)
  return (
    <span
      aria-hidden
      data-pull={state ?? ""}
      className={cn(
        "size-1.5 shrink-0 rounded-full bg-current",
        (state && PULL_COLOUR[state]) ?? "text-muted-foreground"
      )}
    />
  )
}

/** The pull requests in Threads' Slot `thread.details`. */
export const pullsDetails: Filler<"thread.details"> = {
  id: "pulls.linked",
  slot: "thread.details",
  maybe: true,
  Fill: PullsDetails,
}
