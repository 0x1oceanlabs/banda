/**
 * A release's version (ADR 0092, decision 5): `MAJOR.N.PATCH`, where N
 * counts main's commits up to the release's commit, so one commit has one
 * number in every build of it and in both apps. Before its step 4 a Dev
 * was `0.1.0-dev.N`, which every plain version is above.
 *
 * A Person reads it without what never changes, beside the day of its
 * commit (ADR 0141, decision 1): `saidOf` writes that, and `versionSaid`
 * reads a Person's number back.
 *
 * It imports nothing, so the release's scripts read it as it is
 * (`scripts/version.mjs`, `scripts/release.mjs`).
 */

/** Roma's numbers, as `.github/release.toml` holds them. */
export type Numbers = { major: number; from: number }

/** The highest N a version carries: Windows keeps each part of a file's
 * version in 16 bits. */
export const MOST = 65_000

const whole = (n: number) => Number.isInteger(n) && n >= 0

/** `.github/release.toml`'s numbers; it throws where one is missing or is
 * not a whole number. */
export function numbersIn(toml: string): Numbers {
  const read = (key: string) => {
    const said = new RegExp(`^${key}\\s*=\\s*(\\d+)\\s*(?:#.*)?$`, "m").exec(
      toml
    )?.[1]
    if (said === undefined)
      throw new Error(`release.toml says no ${key}, a whole number`)
    return Number(said)
  }
  return { major: read("major"), from: read("from") }
}

/** The version of the commit that is main's `count`th, counted on its
 * first-parent line: N is the count less `from`, plus 1. It throws for an
 * N below 1 or above `MOST`. */
export function versionAt(count: number, { major, from }: Numbers): string {
  const n = count - from + 1
  if (!whole(count) || !whole(major) || !whole(from))
    throw new Error(`no version from ${count}, major ${major}, from ${from}`)
  if (n < 1)
    throw new Error(
      `N is ${n}, below 1: release.toml counts from ${from}, and main has ${count} commits`
    )
  if (n > MOST)
    throw new Error(
      `N is ${n}, above ${MOST}, the most Windows keeps in a version's part: Roma decides how to go on (ADR 0092, decision 6)`
    )
  return `${major}.${n}.0`
}

const VERSION =
  /^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)(?:-dev\.(0|[1-9]\d*))?$/

/** Whether `text` is a version Banda publishes. */
export const isVersion = (text: string): boolean => VERSION.test(text)

/** `text` as a version Banda publishes, in the numbers that order it: its
 * three, then a Dev's own, which a plain version is above. */
function parts(text: string): number[] | undefined {
  const found = VERSION.exec(text)
  if (!found) return undefined
  return [
    Number(found[1]),
    Number(found[2]),
    Number(found[3]),
    found[4] === undefined ? Infinity : Number(found[4]),
  ]
}

/** The first of `out`, the versions that are out, that `version` is not
 * above: nothing goes back a version (ADR 0092, decision 10). What is no
 * version of Banda's stands in no one's way. */
export function inTheWay(
  version: string,
  out: readonly string[]
): string | undefined {
  return out.find((other) => other === version || above(other, version))
}

/** Whether version `a` is above `b`, as SemVer orders them and the
 * engine does (`feed::is_above`). Nothing is above, or below, a version
 * Banda does not publish. */
export function above(a: string, b: string): boolean {
  const [one, other] = [parts(a), parts(b)]
  if (!one || !other) return false
  const at = one.findIndex((part, index) => part !== other[index])
  return at !== -1 && one[at]! > other[at]!
}

/** A version's number as a Person reads it (ADR 0141, decision 1): its N
 * alone while MAJOR is 0, `1751`; `1.123` from the launch; a PATCH only
 * when it is not 0. A Dev from before ADR 0092's step 4 is `dev.969`, and
 * what is no version of Banda's stays as it is, as `0.0.0-local`. */
export function numberOf(version: string): string {
  const found = VERSION.exec(version)
  if (!found) return version
  const [, major, n, patch, dev] = found
  if (dev !== undefined) return `dev.${dev}`
  return [
    ...(major === "0" ? [] : [major]),
    n,
    ...(patch === "0" ? [] : [patch]),
  ].join(".")
}

const MONTHS = "Jan Feb Mar Apr May Jun Jul Aug Sep Oct Nov Dec".split(" ")

/** The day `date` (`2026-12-01`, a build's `BANDA_DATE`, a day in UTC) as
 * a Person reads it beside a version: `today`, `1 Dec`, and with its
 * year when that is not `today`'s, `4 Mar 2026`. `today` is the reader's
 * day in UTC too (`todayOf`). None for what is no day. */
export function dayOf(date: string, today?: string): string | undefined {
  const [, year, month, day] = /^(\d{4})-(\d{2})-(\d{2})$/.exec(date) ?? []
  const at = new Date(`${date}T00:00:00Z`)
  // A day the calendar has not, as 2026-02-31, is no day.
  if (Number.isNaN(at.getTime()) || at.toISOString().slice(0, 10) !== date)
    return undefined
  if (date === today) return "today"
  const same = today === undefined || today.startsWith(`${year}-`)
  return `${Number(day)} ${MONTHS[Number(month) - 1]}${same ? "" : ` ${year}`}`
}

/** The day at `now`, in ms since the epoch, as `dayOf` compares it: in
 * UTC, as a build's date is. */
export const todayOf = (now: number): string =>
  new Date(now).toISOString().slice(0, 10)

/** The workspace's version (`Cargo.toml`), which a build by hand carries
 * and no release does: the count passed it with main's first commit. */
export const BY_HAND = "0.1.0"

/** Whether a release names `version`. A build from a checkout has none
 * that does: a packed Banda Local's is `0.0.0-local`, and one by hand's
 * the workspace's. */
export const isReleased = (version: string): boolean =>
  isVersion(version) && version !== BY_HAND

/** Which Banda this is, as a Person reads it (ADR 0141, decision 1): the
 * app's name, the version's number and the day of its commit, `Banda Dev
 * 1763 · today`. `today` is the reader's day, as `2026-12-01`; with no
 * `date` it says the name and the number. A build from a checkout is
 * said by its name alone, `Banda Local`: no release names its version
 * (`isReleased`). */
export function saidOf(
  app: string,
  version: string,
  date?: string,
  today?: string
): string {
  if (!isReleased(version)) return app
  const day = date === undefined ? undefined : dayOf(date, today)
  return `${app} ${numberOf(version)}${day ? ` · ${day}` : ""}`
}

/** A PR main took, as a release's notes name it. */
export type Pr = { number: number; title: string }

/** Notes of first line `head`, and a line for each of `prs`. */
const notesWith = (head: string, prs: readonly Pr[]): string =>
  [
    head,
    ...(prs.length > 0 ? [""] : []),
    ...prs.map(({ number, title }) => `- #${number} ${title}`),
  ].join("\n")

/** A release's notes, as `scripts/release.mjs` writes them and the engine
 * reads them (`feed::Notes::read`): the version whole, the commit it was
 * built from with its day, and a line for each PR main took since the
 * release before it. */
export function notesOf(
  version: string,
  commit: string,
  date: string,
  subject: string,
  prs: readonly Pr[]
): string {
  return notesWith(
    `${version}, built from ${commit.slice(0, 7)} on ${date}: ${subject}`,
    prs
  )
}

/** `notes`, a Dev's as `notesOf` wrote them, as its Stable's: the same
 * first line, and a line for each of `prs`, the PRs main took since the
 * Stable before it (ADR 0092, decision 7), in place of those since the
 * Dev before. */
export const notesSince = (notes: string, prs: readonly Pr[]): string =>
  notesWith(notes.split("\n", 1)[0]!, prs)

/** The day of its commit a release's `notes` say, `2026-12-01`, as
 * `notesOf` wrote it and the engine reads it (`feed::Notes::read`): after
 * the last ` on ` of the first line's head. None in the notes of a
 * release from before they said it. */
export function dayIn(notes: string): string | undefined {
  const head = notes.split("\n", 1)[0]!.split(": ", 1)[0]!
  const day = head.slice(head.lastIndexOf(" on ") + 4)
  return head.includes(" on ") && dayOf(day) !== undefined ? day : undefined
}

/** The version a Person means by `said`, while Banda's MAJOR is `major`
 * (ADR 0141, decision 1). While it is 0, `1751` is `0.1751.0` and
 * `1751.2` is `0.1751.2`, as `numberOf` writes them; from the launch
 * `1.123` is `1.123.0`, and a number of the years before it, `1751.2`,
 * still reads to `0.1751.2`, as no major is that high. A version said
 * whole, with or without its tag's `v`, is itself, a Dev from before the
 * count too. None for anything else: a lone number from the launch on
 * says no major. */
export function versionSaid(said: string, major: number): string | undefined {
  const text = said.trim().replace(/^v/, "")
  if (isVersion(text)) return text
  const parts = /^(0|[1-9]\d*)(?:\.(0|[1-9]\d*))?$/.exec(text)?.slice(1)
  if (!parts) return undefined
  const [first, second] = parts as [string, string | undefined]
  if (second === undefined) return major === 0 ? `0.${first}.0` : undefined
  // `0.1751`, or a major there is: the last `.0` left out.
  if (first === "0" || (major > 0 && Number(first) <= major))
    return `${first}.${second}.0`
  return `0.${first}.${second}`
}
