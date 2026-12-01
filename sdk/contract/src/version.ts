/**
 * A release's version (ADR 0092, decision 5): `MAJOR.N.PATCH`, where N
 * counts main's commits up to the release's commit, so one commit has one
 * number in every build of it and in both apps. Before its step 4 a Dev
 * was `0.1.0-dev.N`, which every plain version is above.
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
