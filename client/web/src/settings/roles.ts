/**
 * Settings → Machines' Members (ADR 0179, decisions 1, 3 and 15; variant
 * A of the mock, Roma 2026-12-09): each member as the window names them,
 * from what the engine says, and the words of the roles and of an
 * invitation with one. Pure, so plain tests cover it.
 *
 * The engine says each member's name, who brought them and since when,
 * and marks the owner and the caller's own entry, with what the caller
 * may do: the page compares no id with the owner's or the caller's, and
 * decides no role's rights (#2869). How many devices each has
 * `network.list` says, each by its Person, which only an admin reads.
 */
import type { Member, Right, Role } from "@banda/contract"
import type { PairedDevice } from "@banda/contract/network"
import { monthDay } from "@banda/ui/lib/words"

/** The roles, as a picker offers them (decision 3). */
export const ROLES: readonly Role[] = ["admin", "member", "viewer"]

/** The roles an invitation offers: those `network.invite` takes (#3418). */
export const INVITED_AS: readonly Role[] = ["admin", "member"]

/** A role as a row says it. */
export const ROLE_WORDS: Readonly<Record<Role, string>> = {
  admin: "Admin",
  member: "Member",
  viewer: "Viewer",
}

/** What a role gives on the machine `name`, as the invitation says under
 * its picker (decisions 3, 4 and 16): a viewer's says the admin that
 * `.env` files are read too (#3418; Roma, 2026-12-17). */
export function roleAbout(role: Role, name: string): string {
  switch (role) {
    case "admin":
      return `An admin does all a member does, and administers ${name} itself: its members, devices, accounts and updates.`
    case "member":
      return `A member works in every Project of ${name}: writes to its Agents, answers their questions, runs terminals.`
    case "viewer":
      return `A viewer reads every Project of ${name}: its Tasks, diffs and files, .env files too. No terminal, and nothing written.`
  }
}

/** What an invitation that lets a Person run programs on the machine
 * `name` warns of, as the mock draws it (ADR 0179, its first paragraph);
 * none for a viewer's, which runs none. */
export function trustWords(role: Role, name: string): string | undefined {
  if (role === "viewer") return undefined
  return `Members run programs as ${name}'s own user, so each of them can read all ${name} keeps: every Project's files and the keys and accounts set here. Invite only people you trust with it. What is yours alone keep on your own machine.`
}

/** A member as their row shows them. */
export type ShownMember = Member & {
  /** What the others read them by: their name, else the owner by the
   * machine's name. */
  called: string
  /** The row's title: what they are called, and "(you)" on the caller's. */
  title: string
  /** The line under it: how many devices, who brought them and when. */
  about?: string
  /** How many devices they have here, where the machine said it. */
  devices?: number
}

/** A day as a row says it: "3 Dec". */

/** How many `n` devices are, in words. */
const devicesWords = (n: number) =>
  n === 0 ? "no device here" : n === 1 ? "1 device" : `${n} devices`

/** What the others read `member` by on the machine `machine`: the
 * owner as "You" on their own window, named or not; another by their
 * name; the owner who has named no one as "{machine}'s Person" (ADR
 * 0179, decision 23), never as a role; another from before names were
 * said by the end of their ID: a UUIDv7 starts with its time, which
 * many share. */
const calledOf = (member: Member, machine: string): string =>
  member.owner && member.you
    ? "You"
    : (member.name ??
      (member.owner
        ? `${machine}'s Person`
        : `Person ${member.person.slice(-8)}`))

/**
 * Each member of `members` as their row shows them, in the engine's
 * order: by their name, "(you)" on the caller's own, how many devices
 * `network.list` says are theirs (`devices`, an admin's alone, each by
 * its Person), and who brought them and when,
 * by the name that member has here. `machine` is the machine's name.
 */
export function shownMembers(
  members: readonly Member[],
  machine: string,
  devices?: readonly PairedDevice[]
): ShownMember[] {
  return members.map((member) => {
    const called = calledOf(member, machine)
    const theirs = devices?.filter(
      (one) =>
        one.removed_at === undefined &&
        (one.person === member.person ||
          // An engine from before #2869 names no Person on the owner's.
          (member.owner && one.person === undefined))
    ).length
    const by = members.find((one) => one.person === member.invited_by)
    const day = member.since !== undefined && monthDay(member.since)
    const invited =
      member.invited_by !== undefined &&
      day &&
      (by ? `invited by ${calledOf(by, machine)}, ${day}` : `invited ${day}`)
    const about = [theirs !== undefined && devicesWords(theirs), invited]
      .filter(Boolean)
      .join(" · ")
    return {
      ...member,
      called,
      title: member.you && called !== "You" ? `${called} (you)` : called,
      ...(about && { about }),
      ...(theirs !== undefined && { devices: theirs }),
    }
  })
}

/** The caller's own role among `members`, where the engine marks their
 * entry. */
export const yourRole = (members: readonly Member[]): Role | undefined =>
  members.find((one) => one.you)?.role

/** Whether the caller may do `right` on this machine, as the engine says
 * on their row (#2869). An engine from before says none: there an admin
 * may administer it, as the page then knew. */
export const youMay = (members: readonly Member[], right: Right): boolean => {
  const you = members.find((one) => one.you)
  return you?.may
    ? you.may.includes(right)
    : right === "administer" && you?.role === "admin"
}

/** Whether the caller is the owner with no name here yet, whom the
 * first invitation of a member asks theirs (ADR 0179, decision 23). */
export const unnamedOwner = (members: readonly Member[]): boolean =>
  members.some((one) => one.you && one.owner && one.name === undefined)

/** What Remove asks once of `member` on the machine `name`. */
export function removeWords(member: ShownMember, name: string): string {
  const n = member.devices
  const lose = !n
    ? "They lose"
    : n === 1
      ? "Their device loses"
      : `Their ${n} devices lose`
  return `Remove ${member.called}? ${lose} ${name} at once. Their own Agent accounts and GitHub token there are removed too.`
}
