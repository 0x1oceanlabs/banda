/**
 * What opens under a line of an Arc's "Keeping an eye on" (#5626): the
 * facts the engine keeps of a wait, in the window's words. Of a call an
 * App is asked (ADR 0226): how often and through which App, when it
 * answered last and when that was last another thing, or since when it
 * gives no answer. Of a time: when it comes next. What the App answered
 * is not here: the Arc says in its message what was and what is.
 */
import type { ListedThread } from "@banda/contract/agents"
import { agoOf, DAY, HOUR, hourOf, MINUTE, monthDay } from "@banda/ui/lib/words"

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

/** A moment that was or will be: its hour today, and its day too on
 * another, "10:13", "Mar 3, 12:40". */
function at(when: number, now: number): string {
  const same = new Date(when).toDateString() === new Date(now).toDateString()
  return same ? hourOf(when) : `${monthDay(when)}, ${hourOf(when)}`
}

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

/** What `on`'s line says, and what stands under it while it is shut. A
 * call's line is what its Agent meant, as a method's name is not for a
 * Person, or its App with no words; another's is its label, with those
 * words under it. */
export const lineOf = (on: Watched): [says: string, under?: string] =>
  on.app === undefined ? [on.label, on.words] : [on.words ?? on.app]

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
