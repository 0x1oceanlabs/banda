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
import { useEffect, useSyncExternalStore } from "react"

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

/** What each session said last of its machine's members. */
const kept = new WeakMap<Engine, readonly Member[]>()
const reading = new WeakSet<Engine>()
const heard = new Set<() => void>()
/** How long to wait before reading again after the connection broke. */
const AGAIN = 500

function read(engine: Engine): void {
  if (reading.has(engine)) return
  reading.add(engine)
  engine
    .call("members.list", {})
    .then(
      (members) => {
        kept.set(engine, members)
        heard.forEach((hear) => hear())
      },
      // A broken connection reads again while a row is drawn, as `useRead`
      // does; a refusal is asked again by the next row drawn.
      (error: unknown) => {
        if (!(error instanceof Refused))
          setTimeout(() => heard.size > 0 && read(engine), AGAIN)
      }
    )
    .finally(() => reading.delete(engine))
}

function listen(hear: () => void): () => void {
  heard.add(hear)
  return () => heard.delete(hear)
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
  useEffect(() => {
    if (from) read(from)
  }, [from])
  const now = () =>
    person === undefined || !engine
      ? undefined
      : kept.get(engine)?.find((one) => one.person === person)
  return useSyncExternalStore(listen, now, now)
}
