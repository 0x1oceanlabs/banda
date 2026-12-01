/** A tool call, and its changes when it made any; after its line, what
 * the Apps put in the Slot `thread.call`, as the browser its Watch. */
import { useSlot } from "@banda/ui/slots"
import { ToolCall } from "./parts/ToolCall"
import { useThreadAround } from "../thread/context"
import type { EntryProps } from "./types"

export function CallEntry({ item, turn, asks }: EntryProps<"tool">) {
  const { engine, project, thread, reader, acts } = useThreadAround()
  const fillers = useSlot("thread.call")
  const answer = item.body.content
    .flatMap((part) => (part.kind === "text" ? part.text : []))
    .join("\n")
  // A call that failed changed nothing the turn's changes show.
  const changed = item.body.status !== "failed" ? item.turn : undefined
  return (
    <ToolCall
      tool={item.body}
      reader={reader}
      turn={turn}
      asks={asks}
      after={fillers.map(({ id, Fill }) => (
        <Fill
          key={id}
          engine={engine}
          project={project}
          thread={thread}
          answer={answer}
          live={turn === "running"}
        />
      ))}
      onOpenDiff={
        changed === undefined
          ? undefined
          : (path) => acts.openDiff(changed, path)
      }
    />
  )
}
