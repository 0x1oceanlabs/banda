/**
 * What a reply writes bare of a repository (ADR 0154, decision 1): a
 * number as `#2135`, and a commit's SHA short or whole as `4c69e82`.
 * Whether one names anything is not said here: the App that claims it
 * asks its engine (`LinkClaim.names`).
 */

/** `#` and a number. A colour of digits alone, as `#333`, reads as one,
 * and is a link where the repository has that number, as on GitHub. */
const NUMBER = "#\\d{1,9}"

/** Seven hexadecimal characters or more, as git writes a SHA. */
const SHA = "[0-9a-f]{7,64}"

/** Either, standing apart in a text: not inside a word, a path, an
 * address or a file's name. The two ends of a range, `a..b`, are apart. */
const IN_TEXT = new RegExp(
  `(?<![\\w#&/@:=-])(?<!(?<!\\.)\\.)(?:${NUMBER}|${SHA})(?![\\w/=-])(?!\\.[\\w/])`,
  "g"
)
const WHOLE_NUMBER = new RegExp(`^${NUMBER}$`)
const WHOLE_SHA = new RegExp(`^${SHA}$`)

/** The number `word` is, as `#42`; none for any other word. */
export function numberOf(word: string): number | null {
  return WHOLE_NUMBER.test(word) ? Number(word.slice(1)) : null
}

/** Whether `word` may be a commit's SHA: a hexadecimal with a digit and a
 * letter in it, as no number and nearly no word is. */
export function isSha(word: string): boolean {
  return WHOLE_SHA.test(word) && /\d/.test(word) && /[a-f]/.test(word)
}

/** The bare references in `text`, each with where it starts. */
export function textRefs(text: string): Array<{ start: number; text: string }> {
  const found = []
  for (const match of text.matchAll(IN_TEXT)) {
    const word = match[0]
    if (word.startsWith("#") || isSha(word))
      found.push({ start: match.index, text: word })
  }
  return found
}
