/** What went wrong in a git row, as the card, the picker and the Diff
 * say it: in red, or `quiet` for what is no one's error; with a button
 * that puts it away when `onDismiss` can, and `action`, what the Person
 * can do about it, before that. */
import type { Engine, ProjectId } from "@banda/contract"
import { check, dismiss } from "./chain"
import type { Ended } from "./ended"
import type { ReactNode } from "react"
import { Button } from "@banda/ui/components/button"
import { cn } from "@banda/ui/lib/utils"
import { CircleAlertIcon, XIcon } from "lucide-react"

export function GitAlert({
  children,
  quiet = false,
  onDismiss,
  action,
  className,
}: {
  children: ReactNode
  quiet?: boolean
  onDismiss?: () => void
  action?: ReactNode
  className?: string
}) {
  return (
    <div
      role="alert"
      className={cn(
        "flex items-start gap-2 text-meta",
        quiet ? "text-muted-foreground" : "text-destructive",
        className
      )}
    >
      <CircleAlertIcon className="mt-0.5 size-3.5 shrink-0" />
      <span className="min-w-0 flex-1 py-0.5 break-words">{children}</span>
      {action}
      {onDismiss && (
        <Button
          variant="ghost"
          size="icon-xs"
          aria-label="Dismiss"
          onClick={onDismiss}
        >
          <XIcon />
        </Button>
      )}
    </div>
  )
}

/** A failed run follows the Project, whether the card or the Diff shows it. */
export function RunFailure({
  engine,
  project,
  now,
}: {
  engine: Engine
  project: ProjectId
  now: Extract<Ended, { is: "failed" }>
}) {
  return (
    <GitAlert
      className="rounded-control bg-destructive/10 py-1 pr-1 pl-2"
      onDismiss={() => dismiss(project)}
      action={
        now.check && (
          <Button
            variant="outline"
            size="xs"
            onClick={() => void check(engine, project)}
          >
            Check
          </Button>
        )
      }
    >
      {now.message}
    </GitAlert>
  )
}
