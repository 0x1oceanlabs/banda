/** A message: the Person's, or the Agent's reply (ADR 0010, ADR 0058). */
import { Pointed } from "../asking/Pointed"
import { AgentMessage, PersonMessage, Writer } from "./parts/Messages"
import { useThreadAround } from "../thread/context"
import { ReplyQuote } from "../thread/Reply"
import type { EntryProps } from "./types"

export function MessageEntry({
  item,
  live,
  found,
  writer,
  forks,
  edits,
  about,
  known,
  quotes,
  moved,
}: EntryProps<"message">) {
  const { reader, acts, agent } = useThreadAround()
  const body = item.body
  const onReply = acts.reply && (() => acts.reply?.(item))
  const onReact =
    acts.react &&
    ((emoji: string, on: boolean) => acts.react?.(item, emoji, on))
  const reactions = { reactions: body.reactions, onReact }
  const reply = (
    <AgentMessage
      entry={item.id}
      text={body.text}
      at={item.at}
      live={live}
      found={found}
      onFork={forks && (() => acts.fork(forks))}
      onReply={onReply}
      {...reactions}
      from={
        writer && (
          <Writer
            thread={writer}
            answers={body.answers}
            tells={body.tells}
            from={body.from}
            // One that answers is a Task this Agent asked, of its work.
            onOpen={body.answers ? acts.openAsked : acts.openThread}
          />
        )
      }
    />
  )
  return item.author.kind === "person" ? (
    <PersonMessage
      onEdit={edits && ((files) => acts.rewind(edits, item, files))}
      files={
        edits && acts.rewindable ? () => acts.rewindable!(edits) : undefined
      }
      noHistory={acts.noHistory}
      text={body.text}
      images={body.images}
      about={about}
      known={known}
      at={item.at}
      reader={reader}
      quote={quotes && <ReplyQuote item={quotes} agent={agent} />}
      onReply={onReply}
      {...reactions}
    />
  ) : body.points ? (
    // Another Task's Question its Agent pointed at (#3493), in place of
    // the line a window from before says, which it says where it cannot.
    <Pointed
      pointer={body.points}
      entry={item.id}
      elsewhere={reply}
      moved={moved}
    />
  ) : (
    reply
  )
}
