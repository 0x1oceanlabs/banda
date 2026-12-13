/**
 * The new window's one card, beside the sidebar: the open Task's Agent
 * and its Panes (#2742). Until they are drawn here it says what it is,
 * and offers the way back to the window the Person knows.
 */
import { useRun } from "@banda/core/react"
import { Button } from "@banda/ui/components/button"
import {
  Empty,
  EmptyContent,
  EmptyDescription,
  EmptyHeader,
  EmptyTitle,
} from "@banda/ui/components/empty"

export function Card() {
  const run = useRun()
  return (
    <div data-next-card="" className="absolute inset-0 flex px-2 pb-2">
      <section className="flex min-w-0 flex-1 rounded-tile bg-tile shadow-tile">
        <Empty>
          <EmptyHeader>
            <EmptyTitle>The new window</EmptyTitle>
            <EmptyDescription>
              It is being built beside the one you know. Your Tasks and Panes
              are where they were, in that one.
            </EmptyDescription>
          </EmptyHeader>
          <EmptyContent>
            <Button variant="outline" onClick={() => run("window.next")}>
              Back to the window you know
            </Button>
          </EmptyContent>
        </Empty>
      </section>
    </div>
  )
}
