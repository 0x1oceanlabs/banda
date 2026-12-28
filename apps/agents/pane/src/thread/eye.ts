/**
 * What opens under a line of an Arc's "Keeping an eye on" (#5626): the
 * facts the engine keeps of a wait, in the window's words. Of a call an
 * App is asked (ADR 0226): how often and through which App, when it
 * answered last and when that was last another thing, or since when it
 * gives no answer. Of a time: when it comes next. What the App answered
 * is not here: the Arc says in its message what was and what is.
 */
import type { ListedThread } from "@banda/contract/agents"
import { clock } from "@banda/core/react"
import { agoOf, DAY, HOUR, MINUTE } from "@banda/ui/lib/words"

/** What Banda watches for a Task, as its list says each. */
export type Watched = NonNullable<ListedThread["waits"]>[number]

/** A fact of a wait: what it is, and what it says. */
export type EyeFact = readonly [name: string, says: string]

const UNITS = [
  [DAY, "day"],
  [HOUR, "hour"],
  [MINUTE, "minute"],
  [1000, "second"],
] as const

/** How often, in words, by the largest unit it is whole in: "hour",
 * "10 minutes", "90 seconds", "2 days". */
function each(every: number): string {
  const [unit, word] = UNITS.find(([unit]) => every % unit === 0) ?? UNITS[3]
  const count = Math.max(1, Math.round(every / unit))
  return count === 1 ? word : `${count} ${word}s`
}

/** A moment that was or will be, by the Arc's one clock (#5698): its
 * hour today, and its day too on another, "10:13", "Mar 3, 12:40". */
const at = (when: number, now: number): string =>
  clock(when, now, { hours: 24 })

/** How long ago, as a line says it: "now", "2m ago", and past a week
 * its day. */
function since(when: number, now: number): string {
  const ago = agoOf(when, now)
  if (ago.kind === "now") return "now"
  return ago.kind === "count" ? `${ago.count}${ago.letter} ago` : at(when, now)
}

/** Since when `on` gives no answer, in the grey words under its line;
 * nothing while it answers. Never a call for its Person: its Arc mends
 * it. */
export function silentWords(on: Watched, now: number): string | undefined {
  return on.silent_since === undefined
    ? undefined
    : `no answer since ${at(on.silent_since, now)}`
}

/** What `on`'s line says, and what stands under it while it is shut
 * (#5698). A call's and a time's line is what is watched, in its Agent's
 * words: a method's name is not for a Person, so a call with no words
 * says its App, and a time with none its label. Under it, how often and
 * when: "every hour · last look 10:13", "every day · next 04:00".
 * Another's is its label, with those words under it. One that gives no
 * answer says since when under it instead. */
export function lineOf(
  on: Watched,
  now: number
): [says: string, under?: string] {
  const timed = on.source === "agents.time"
  if (on.app === undefined && !timed) return [on.label, on.words]
  const says = on.words ?? on.app ?? on.label
  const silent = silentWords(on, now)
  if (silent) return [says, silent]
  // A time with no words says itself in its line.
  if (timed && on.words === undefined) return [says]
  const when = timed
    ? on.next !== undefined && `next ${at(on.next, now)}`
    : on.looked !== undefined && `last look ${at(on.looked, now)}`
  const under = [on.every !== undefined && `every ${each(on.every)}`, when]
  // An engine that says neither still says when in a time's label.
  const label = timed ? on.label : undefined
  return [says, under.filter(Boolean).join(" · ") || label]
}

/** Which wait of its Task `on` is: a Task has one of a source and a
 * subject. */
export const keyOf = (on: Watched): string => `${on.source} ${on.subject}`

/** The facts of `on` at `now`, in the order its line opens them. */
export function eyeFacts(on: Watched, now: number): EyeFact[] {
  const facts: EyeFact[] = []
  if (on.app !== undefined && on.every !== undefined)
    facts.push(["Looks", `every ${each(on.every)}, through ${on.app}`])
  // Since when it gives no answer its line says, in grey.
  if (on.silent_since === undefined && on.looked !== undefined)
    facts.push(["Last look", since(on.looked, now)])
  if (on.changed !== undefined) facts.push(["Last change", at(on.changed, now)])
  if (on.app === undefined && on.next !== undefined) {
    facts.push(["Next", at(on.next, now)])
    if (on.every !== undefined) facts.push(["Then", `every ${each(on.every)}`])
  }
  return facts
}
