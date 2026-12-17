/**
 * What the Person is told where they set an account's key, or sign an
 * account in, on a machine with other members (#3383; ADR 0179, decision
 * 18): the Agents of those members can read it.
 */
import { useCallback } from "react"
import type { Engine } from "@banda/contract"
import { FieldDescription } from "@banda/ui/components/field"
import { useRead } from "@banda/ui/hooks/use-read"

/** The line, on the machine of `engine`, where another member there may
 * run Tasks, a viewer not; nothing where none may, or it does not say. It
 * is read as the form opens, not again while it is open. */
export function ReadBy({
  engine,
  what,
}: {
  engine: Engine
  what: "key" | "sign-in"
}) {
  const members = useRead(
    useCallback(() => engine.call("members.list", {}), [engine])
  )
  const others =
    members.state === "ready" &&
    members.value.some((one) => !one.you && one.role !== "viewer")
  if (!others) return null
  return (
    <FieldDescription>
      Agents of this machine’s members can read this {what}.
    </FieldDescription>
  )
}
