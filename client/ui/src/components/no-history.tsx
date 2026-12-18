/**
 * Where a Task's history of its files would be, on a machine with no Git
 * (#3361): the engine's words, and Set up, which opens Agent setup, whose
 * sheet has the step that installs Git. One drawer for every place; none
 * writes the sentence, as the engine says it (`git.status`'s `problem`,
 * with its `set_up`).
 */
import { HistoryIcon } from "lucide-react"
import type { ProjectId } from "@banda/contract"
import { cn } from "../lib/utils"
import type { PaneProps } from "../pane"
import { Button } from "./button"
import {
  Empty,
  EmptyContent,
  EmptyDescription,
  EmptyHeader,
  EmptyMedia,
} from "./empty"

/** What Set up runs from a Pane of `project`: the verb `setup.agent@1`
 * (ADR 0157), Agent setup of the entry `harness`, or of the one a new
 * Task starts on; none where no window runs actions. */
export function setUpOf(
  run: PaneProps<unknown>["run"],
  project: ProjectId,
  harness?: string
): (() => void) | undefined {
  return (
    run &&
    (() => run("setup.agent@1", { project, ...(harness && { harness }) }))
  )
}

/** What it says, and what its Set up does. */
export type NoHistoryOf = {
  /** The engine's words: "No history: Git is not installed." */
  says: string
  /** Opens Agent setup; none where nothing can, as no window runs it. */
  onSetUp?: () => void
}

export function NoHistory({
  says,
  onSetUp,
  blank,
  className,
}: NoHistoryOf & {
  /** In place of a whole Pane's content, as the Diff's, not a line. */
  blank?: boolean
  className?: string
}) {
  const setUp = onSetUp && (
    <Button size="xs" variant={blank ? "outline" : "ghost"} onClick={onSetUp}>
      Set up
    </Button>
  )
  if (blank)
    return (
      <Empty className={className}>
        <EmptyHeader>
          <EmptyMedia>
            <HistoryIcon className="size-5 text-muted-foreground" />
          </EmptyMedia>
          <EmptyDescription>{says}</EmptyDescription>
        </EmptyHeader>
        {setUp && <EmptyContent>{setUp}</EmptyContent>}
      </Empty>
    )
  return (
    <div
      className={cn(
        "flex items-center gap-2 text-meta text-muted-foreground",
        className
      )}
    >
      <HistoryIcon className="size-3.5 shrink-0" />
      <span className="min-w-0 flex-1">{says}</span>
      {setUp}
    </div>
  )
}
