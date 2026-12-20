/**
 * A Thread's sign-in on a turn its account refused, which the harnesses
 * module draws in the slot `task.signin` (P5-4, #4702); and the quiet
 * note the Thread says of a Harness's CLI.
 */
import { CircleAlertIcon } from "lucide-react"
import { newId } from "@banda/contract"
import type { TurnId } from "@banda/contract/agents"
import { type SignInProps, useSlot } from "@banda/ui/slots"

/** Signing in from a turn that failed because its Person must; once
 * signed in, `turn` goes again in its Project (ADR 0040, decision 5). */
export function SignIn({
  turn,
  ...props
}: Omit<SignInProps, "retry"> & { turn: TurnId }) {
  const retry = () => ({
    method: "agents.retry" as const,
    params: { turn },
    command: newId(),
    project: props.project,
  })
  return useSlot("task.signin").map(({ id, Fill }) => (
    <Fill key={id} {...props} retry={retry} />
  ))
}

/** Something to know that stops nothing, such as a CLI older than its
 * Harness supports. */
export function Warning({ children }: { children: React.ReactNode }) {
  return (
    <p
      role="status"
      className="flex items-start gap-1.5 text-meta text-muted-foreground"
    >
      <CircleAlertIcon className="mt-px size-3.5 shrink-0" />
      <span>{children}</span>
    </p>
  )
}
