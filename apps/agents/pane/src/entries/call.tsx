/** A tool call, and its changes when it made any. */
import { useCallback } from "react"
import { ToolCall } from "./parts/ToolCall"
import { useThreadAround } from "../thread/context"
import type { EntryProps } from "./types"

export function CallEntry({ item, turn, asks, found }: EntryProps<"tool">) {
  const { reader, acts, arc } = useThreadAround()
  // A call that failed changed nothing the turn's changes show.
  const changed = item.body.status !== "failed" ? item.turn : undefined
  const readWhole = useCallback(
    () => acts.readWhole?.(item) ?? Promise.resolve(false),
    [acts, item]
  )
  return (
    <ToolCall
      tool={item.body}
      reader={reader}
      turn={turn}
      asks={asks}
      found={found}
      quiet={arc}
      onOpen={readWhole}
      onOpenDiff={
        changed === undefined
          ? undefined
          : (path) => acts.openDiff(changed, path)
      }
    />
  )
}
