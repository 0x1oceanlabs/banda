/**
 * A member of a machine, as Settings and the sidebar name them, and the
 * members a list's rows read: once for the rows drawn together, kept by
 * session, as each session is its machine's.
 */
import {
  type Engine,
  type Member,
  type PersonId,
  Refused,
} from "@banda/contract"
import { type Reach, unreached } from "@banda/core/react"
import { useCallback, useSyncExternalStore } from "react"
import { AGAIN } from "../hooks/use-read"

/** What the others read `member` by on the machine `machine`: the
 * owner as "You" on their own window, named or not; another by their
 * name; the owner who has named no one as "{machine}'s Person" (ADR
 * 0179, decision 23), never as a role; another from before names were
 * said by the end of their ID: a UUIDv7 starts with its time, which
 * many share. */
export const calledOf = (member: Member, machine: string): string =>
  member.owner && member.you
    ? "You"
    : (member.name ??
      (member.owner
        ? `${machine}'s Person`
        : `Person ${member.person.slice(-8)}`))

/** What a session said last of its machine's members, and who draws it. */
type Said = {
  members?: readonly Member[]
  reading: boolean
  drawn: Set<() => void>
}
const sessions = new WeakMap<Engine, Said>()

function read(engine: Engine, said: Said): void {
  if (said.reading) return
  said.reading = true
  engine
    .call("members.list", {})
    .then(
      (members) => {
        said.members = members
        said.drawn.forEach((draw) => draw())
      },
      // A broken connection reads again while a row of it is drawn, as
      // `useRead` does; a refusal is asked again by the next row drawn.
      (error: unknown) => {
        if (!(error instanceof Refused))
          setTimeout(() => said.drawn.size > 0 && read(engine, said), AGAIN)
      }
    )
    .finally(() => (said.reading = false))
}

/** Reads the members of `engine`'s machine, and calls `draw` as they are
 * said, until let go. */
function follow(engine: Engine, draw: () => void): () => void {
  const said = sessions.get(engine) ?? { reading: false, drawn: new Set() }
  sessions.set(engine, said)
  said.drawn.add(draw)
  read(engine, said)
  return () => said.drawn.delete(draw)
}

/** Member `person` of the machine `reach` is, read as a row of them is
 * first drawn, and as that machine is back: until then, as it said last.
 * None before it is read, for one who left, and with no `person`. */
export function useMember(
  reach: Reach,
  person: PersonId | undefined
): Member | undefined {
  const { engine } = reach
  const from = person === undefined || unreached(reach) ? undefined : engine
  const listen = useCallback(
    (draw: () => void) => (from ? follow(from, draw) : () => {}),
    [from]
  )
  const now = () =>
    person === undefined || !engine
      ? undefined
      : sessions.get(engine)?.members?.find((one) => one.person === person)
  return useSyncExternalStore(listen, now, now)
}
