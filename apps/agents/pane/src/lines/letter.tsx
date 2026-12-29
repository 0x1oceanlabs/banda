/** What another Task wrote to an Arc: one line with its name, which opens to
 * the letter in place (#5644). Where it opened a turn, that line says that
 * the Arc came by itself. */
import { Entry } from "../entries"
import { Time } from "../entries/notice"
import type { EntryFacts } from "../entries/types"
import { holds } from "../thread/findIn"
import type { Said } from "../thread/state"
import { useOpens } from "./opens"
import { Quiet } from "./quiet"
import type { LineProps } from "./types"

export function LetterLine({ line, facts }: LineProps<"letter">) {
  const { item, came } = line
  const entry = facts.of(item)
  const [row, opens] = useOpens(holds(line, facts.finding), true)
  return (
    <Quiet
      ref={row}
      parts={
        came
          ? ["Came by itself", <Time at={item.at} />, wrote(item, entry.writer)]
          : [wrote(item, entry.writer), <Time at={item.at} />]
      }
      {...opens}
    >
      <Entry item={item} {...entry} found />
    </Quiet>
  )
}

/** "Compare providers answered": who wrote the letter `item`, and why. */
export function wrote({ body }: Said, writer: EntryFacts["writer"]): string {
  const title = writer && writer !== "gone" ? writer.title : body.from?.title
  return `${title || "Another Task"} ${body.answers ? "answered" : body.tells ? "wrote" : "asks"}`
}
