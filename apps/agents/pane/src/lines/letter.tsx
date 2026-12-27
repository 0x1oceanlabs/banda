/** What another Task wrote to an Arc: one line with its name, which opens to
 * the letter in place (#5644). Where it opened a turn, that line says that
 * the Arc came by itself. */
import { Trace } from "@banda/ui/components/trace"
import { MailIcon } from "lucide-react"
import { Entry } from "../entries"
import { CameByItself } from "../entries/notice"
import { WorkFold } from "../entries/parts/WorkFold"
import type { EntryFacts } from "../entries/types"
import { holds } from "../thread/findIn"
import type { Said } from "../thread/state"
import { useOpens } from "./opens"
import type { LineProps } from "./types"

export function LetterLine({ line, facts }: LineProps<"letter">) {
  const { item, came } = line
  const entry = facts.of(item)
  const [row, opens] = useOpens(holds(line, facts.finding), true)
  return (
    <Trace ref={row} className="scroll-my-16">
      <WorkFold
        quiet
        icon={!came && <MailIcon />}
        title={
          <>
            {came && <CameByItself at={item.at} />}
            <Wrote item={item} writer={entry.writer} />
          </>
        }
        {...opens}
      >
        <Entry item={item} {...entry} found />
      </WorkFold>
    </Trace>
  )
}

/** "Compare providers answered": who wrote the letter `item`, and why. */
export function Wrote({
  item: { body },
  writer,
}: {
  item: Said
  writer: EntryFacts["writer"]
}) {
  const title = writer && writer !== "gone" ? writer.title : body.from?.title
  return (
    <>
      <span className="text-foreground">{title || "Another Task"}</span>{" "}
      {body.answers ? "answered" : body.tells ? "wrote" : "asks"}
    </>
  )
}
