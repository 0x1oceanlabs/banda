/** A member of a machine, as every part of the window names them. */
import type { Member } from "@banda/contract"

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
