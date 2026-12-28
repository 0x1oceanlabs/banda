/** Turns in a row an Arc came by itself in and had nothing for its Person,
 * as one grey line (#5644, #5698): how often, since when. It
 * opens to when each was and why, and each to all it did. */
import { Entry } from "../entries"
import { Time } from "../entries/notice"
import { NoticeTask } from "../entries/parts/NoticeTask"
import { useThreadAround } from "../thread/context"
import { holds, wakeHolds } from "../thread/findIn"
import type { Said } from "../thread/state"
import type { Wake } from "../thread/timeline"
import { List } from "./folded"
import { wrote } from "./letter"
import { useOpens } from "./opens"
import { Quiet } from "./quiet"
import type { LineFacts, LineProps } from "./types"

export function LookedLine({ line, facts }: LineProps<"looked">) {
  const { wakes, more } = line
  const { clock } = useThreadAround()
  const [row, opens] = useOpens(holds(line, facts.finding, facts.lanes), true)
  const [first, last] = [whenOf(wakes[0]!), whenOf(wakes.at(-1)!)]
  const times = wakes.length === 1 ? "" : ` ${wakes.length} times`
  return (
    <Quiet
      ref={row}
      parts={[
        `Looked in${times}${more ? " and more" : ""}`,
        <>
          <Time at={first} />
          {wakes.length > 1 && clock(first) !== clock(last) && (
            <>
              {" – "}
              <Time at={last} />
            </>
          )}
        </>,
        "nothing for you",
      ]}
      {...opens}
    >
      <ul className="flex flex-col gap-1">
        {wakes.map((wake) => (
          <WakeRow key={wake.turn.id} wake={wake} facts={facts} />
        ))}
      </ul>
    </Quiet>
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
  const parts = [
    <Time at={whenOf(wake)} />,
    notice
      ? notice.text
      : letter
        ? wrote(letter, entry?.writer)
        : "came by itself",
  ]
  return (
    <li className="flex min-w-0 flex-col">
      {letter || lines.length > 0 ? (
        <Quiet ref={row} parts={parts} {...opens}>
          {letter && entry && <Entry item={letter} {...entry} found />}
          <List lines={lines} facts={facts} />
        </Quiet>
      ) : (
        <Quiet parts={parts} />
      )}
      {notice?.task && (
        <span className="flex text-meta">
          <NoticeTask thread={notice.task} />
        </span>
      )}
    </li>
  )
}
