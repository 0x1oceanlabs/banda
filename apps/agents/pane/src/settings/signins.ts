/**
 * What an Account's card says of its sign-in (ADR 0158, variant A): only
 * what needs the Person. Another login in its folder, a copy of another
 * Account's sign-in, or an end within five days. A healthy card says
 * nothing. Over the cards, one strip names the sign-ins that end soon,
 * with "Renew sign-ins". Pure, so plain tests cover it.
 */
import type { AccountSignIn, HarnessView } from "@banda/contract/harnesses"
import { dayOf } from "@banda/core/react"

const DAY = 24 * 60 * 60 * 1000

/** How long before its end a sign-in is said on its card: the word
 * ahead's five days (`harnesses.word_ahead`). */
const AHEAD = 5 * DAY

const WEEKDAY = new Intl.DateTimeFormat("en-US", { weekday: "long" })
const DATE = new Intl.DateTimeFormat("en-US", { month: "long", day: "numeric" })

/** The day `at` falls on, as a sentence goes on after "ends": "today",
 * "tomorrow", "on Wednesday", "on December 13". */
export function endsWords(at: number, now: number): string {
  const on = dayOf(at, now)
  if (on === "today") return "today"
  if (dayOf(at, now + DAY) === "today") return "tomorrow"
  return on === "week" ? `on ${WEEKDAY.format(at)}` : `on ${DATE.format(at)}`
}

/** What a card says of its sign-in: `warn` is orange, `ended` red. */
export type Said = {
  tone: "warn" | "ended"
  line: string
  /** A second line, quieter. */
  more?: string
  /** It offers Keep: the login now in its folder is kept as its own. */
  keep?: boolean
}

/** What `one`'s card says, or nothing while all is well. `name` names
 * another Account by its ID. */
export function signInSaid(
  one: AccountSignIn | undefined,
  name: (id: string) => string,
  now: number
): Said | undefined {
  if (!one) return undefined
  if (one.was)
    return {
      tone: "warn",
      line: "Another login",
      more: `It was ${one.was.email ?? one.was.id}`,
      keep: true,
    }
  const copy = one.copies?.[0]
  if (copy)
    return {
      tone: "warn",
      line: `A copy of ${name(copy)}'s sign-in`,
      more: "One of the two will drop",
    }
  if (one.ends === undefined) return undefined
  if (one.ends <= now) return { tone: "ended", line: "Sign-in has ended" }
  if (one.ends - now > AHEAD) return undefined
  return { tone: "warn", line: `Sign-in ends ${endsWords(one.ends, now)}` }
}

/** The sign-ins of Accounts on that end within five days, or have
 * ended, the soonest first. */
export function endingSoon(
  signIns: readonly AccountSignIn[],
  on: readonly HarnessView[],
  now: number
): { account: HarnessView; ends: number }[] {
  return signIns
    .flatMap((one) => {
      const account = on.find((entry) => entry.id === one.account)
      const ends = one.ends
      if (!account || ends === undefined || ends - now > AHEAD) return []
      return [{ account, ends }]
    })
    .sort((a, b) => a.ends - b.ends)
}

/** The strip over the cards: how many end, and when each. */
export function stripWords(
  ending: readonly { account: HarnessView; ends: number }[],
  now: number
): { title: string; line: string } | undefined {
  const [first] = ending
  if (!first) return undefined
  const ended = ending.filter((one) => one.ends <= now).length
  const title =
    ending.length === 1
      ? first.ends <= now
        ? `${first.account.name}'s sign-in has ended`
        : `1 sign-in ends ${endsWords(first.ends, now)}`
      : ended === ending.length
        ? `${ending.length} sign-ins have ended`
        : `${ending.length} sign-ins end this week`
  const line = ending
    .map(({ account, ends }) =>
      ends <= now
        ? `${account.name} ended`
        : `${account.name} ${endsWords(ends, now)}`
    )
    .join(" · ")
  return { title, line }
}
