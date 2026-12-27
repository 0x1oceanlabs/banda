/** Turns in a row an Arc came by itself in and had nothing for its Person,
 * as one line in the middle, as a day is (#5644): since when, how often. It
 * opens to when each was and why, and each to all it did. */
import { clock } from "@banda/core/react"
import { Trace } from "@banda/ui/components/trace"
import { Entry } from "../entries"
import { Time } from "../entries/notice"
import { NoticeTask } from "../entries/parts/NoticeTask"
import { WorkFold } from "../entries/parts/WorkFold"
import { holds, wakeHolds } from "../thread/findIn"
import type { Said } from "../thread/state"
import type { Wake } from "../thread/timeline"
import { List } from "./folded"
import { Wrote } from "./letter"
import { useOpens } from "./opens"
import type { LineFacts, LineProps } from "./types"

export function LookedLine({ line, facts }: LineProps<"looked">) {
  const { wakes, more } = line
  const [row, opens] = useOpens(holds(line, facts.finding, facts.lanes), true)
  const [first, last] = [whenOf(wakes[0]!), whenOf(wakes.at(-1)!)]
  const times = wakes.length === 1 ? "" : ` ${wakes.length} times`
  return (
    <Trace
      ref={row}
      className="scroll-my-16 *:data-[slot=trace-collapsible]:*:max-w-full *:data-[slot=trace-collapsible]:items-center"
    >
      <WorkFold
        quiet
        title={
          <>
            <Time at={first} />
            {wakes.length > 1 && clock(first) !== clock(last) && (
              <>
                {" – "}
                <Time at={last} />
              </>
            )}
            {` · looked in${times}${more ? " and more" : ""}, nothing for you`}
          </>
        }
        {...opens}
      >
        <ul className="flex flex-col gap-1">
          {wakes.map((wake) => (
            <WakeRow key={wake.turn.id} wake={wake} facts={facts} />
          ))}
        </ul>
      </WorkFold>
    </Trace>
  )
}

/** When `wake` was: as what opened it came, or else as it began. */
const whenOf = ({ opener, turn }: Wake) => opener?.at ?? turn.started ?? 0

/** One of them: when, why, and all it did as it opens. */
function WakeRow({ wake, facts }: { wake: Wake; facts: LineFacts }) {
  const { opener, lines } = wake
  const [row, opens] = useOpens(
    wakeHolds(wake, facts.finding, facts.lanes),
    true
  )
  const notice = opener?.body.kind === "notice" ? opener.body : undefined
  const letter = opener?.body.kind === "message" ? (opener as Said) : undefined
  const entry = letter && facts.of(letter)
  const why = (
    <>
      <Time at={whenOf(wake)} />
      {" · "}
      {notice ? (
        notice.text
      ) : letter ? (
        <Wrote item={letter} writer={entry?.writer} />
      ) : (
        "came by itself"
      )}
    </>
  )
  return (
    <li className="flex min-w-0 flex-col text-meta">
      <Trace ref={row} className="scroll-my-16">
        {letter || lines.length > 0 ? (
          <WorkFold quiet title={why} {...opens}>
            {letter && entry && <Entry item={letter} {...entry} found />}
            <List lines={lines} facts={facts} />
          </WorkFold>
        ) : (
          <span className="min-h-6 text-pretty wrap-anywhere">{why}</span>
        )}
      </Trace>
      {notice?.task && <NoticeTask thread={notice.task} />}
    </li>
  )
}
