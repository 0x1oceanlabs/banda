/** A message: the Person's, or the Agent's reply (ADR 0010, ADR 0058). */
import { AgentMessage, PersonMessage, Writer } from "./parts/Messages"
import { useThreadAround } from "../thread/context"
import type { EntryProps } from "./types"

export function MessageEntry({
  item,
  live,
  writer,
  forks,
  edits,
  about,
}: EntryProps<"message">) {
  const { reader, acts } = useThreadAround()
  const body = item.body
  return item.author.kind === "person" ? (
    <PersonMessage
      onEdit={edits && ((files) => acts.rewind(edits, item, files))}
      files={
        edits && acts.rewindable ? () => acts.rewindable!(edits) : undefined
      }
      text={body.text}
      images={body.images}
      about={about}
      at={item.at}
      reader={reader}
    />
  ) : (
    <AgentMessage
      text={body.text}
      at={item.at}
      live={live}
      onFork={forks && (() => acts.fork(forks))}
      from={
        writer && (
          <Writer
            thread={writer}
            answers={body.answers}
            tells={body.tells}
            from={body.from}
            onOpen={acts.openThread}
            onOpenFrom={acts.openFrom}
          />
        )
      }
    />
  )
}
