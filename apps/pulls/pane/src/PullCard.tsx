/**
 * What a link to a pull request says under the pointer, before a click
 * (ADR 0154, decision 3): its state, its title, its checks, its review
 * and how much it changes. It is read as the card opens, and a read is
 * kept a minute (`reads.ts`), so a reply with ten links asks GitHub only
 * for those the Person points at. The link's own hint stands under it.
 */
import type { Review } from "@banda/contract/pulls"
import { Spinner } from "@banda/ui/components/spinner"
import { useRead } from "@banda/ui/hooks/use-read"
import type { CardProps } from "@banda/ui/lib/claims"
import { ArrowRightIcon } from "lucide-react"
import { useCallback } from "react"
import { Counts, pageOf, State } from "./PullPane"
import { keptPull, readPull } from "./reads"

const REVIEWS: Record<Review, string> = {
  approved: "Approved",
  changes_requested: "Changes requested",
  required: "Review required",
}

export function PullCard({ address, project, engine }: CardProps) {
  const pull = pageOf(address) ?? address
  // A read of the last minute shows at once, with no spinner first.
  const kept = keptPull(project, pull)
  const reading = useRead(
    useCallback(() => readPull(engine, project, pull), [engine, project, pull])
  )
  const page = kept ? ({ state: "ready", value: kept } as const) : reading
  if (page.state === "loading")
    return (
      <div className="flex justify-center py-2">
        <Spinner />
      </div>
    )
  if (page.state === "refused")
    return <p className="text-muted-foreground">{page.refusal.message}</p>
  const { snapshot: pr } = page.value
  return (
    <div className="grid gap-2">
      <div className="flex min-w-0 items-center gap-2 text-meta text-muted-foreground">
        <State page={page.value} />
        <span className="inline-flex min-w-0 items-center gap-1.5 font-mono text-code text-foreground">
          <span className="truncate">{pr.head}</span>
          <ArrowRightIcon className="size-3.5 shrink-0 text-muted-foreground" />
          <span className="truncate">{pr.base}</span>
        </span>
      </div>
      <div className="font-medium">
        {pr.title}{" "}
        <span className="font-normal text-muted-foreground">
          {page.value.pull.repo}#{page.value.pull.number}
        </span>
      </div>
      <div className="flex flex-wrap items-center gap-x-3 gap-y-1 text-meta text-muted-foreground">
        <Counts page={page.value} />
        <span>{pr.review ? REVIEWS[pr.review] : "No review"}</span>
        <span className="font-mono text-code tabular-nums">
          <span className="text-added">+{pr.additions}</span>{" "}
          <span className="text-removed">−{pr.deletions}</span>
        </span>
      </div>
    </div>
  )
}
