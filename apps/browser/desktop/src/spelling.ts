/**
 * Whether misspelled words are underlined, in the browser's pages and in
 * what the Person writes in Banda: `spelling` in browser.toml. Chromium
 * checks each language with a dictionary, and on Linux fetches the one of
 * the system's language from Google as a session has it to check, whether
 * its underlines are on or off. So no session has a language until the
 * file is known, and none while it says no.
 */
import { basename } from "node:path"
import { BROWSER_FILE } from "@banda/contract/browser"
import { fileOf, type Look } from "@banda/contract/look"
import type { Session } from "electron"

type Checks = Pick<
  Session,
  | "getSpellCheckerLanguages"
  | "setSpellCheckerLanguages"
  | "setSpellCheckerEnabled"
>

/** What browser.toml says of it, by `look`. Nothing while the file, or its
 * `spelling`, does not read: the look then has Banda's own value, on, for
 * a Person who may have turned it off. An engine older than this window
 * knows no `spelling`: it is as when the file leaves it out. */
export function saidBy({
  files,
  problems,
}: Pick<Look, "files" | "problems">): boolean | undefined {
  const unread = problems.some(
    ({ path, key }) =>
      basename(path) === BROWSER_FILE.name &&
      (key === undefined || key === "spelling")
  )
  if (unread) return undefined
  return fileOf(files, BROWSER_FILE).spelling ?? BROWSER_FILE.before.spelling
}

export class Spelling {
  /** Each session, with the languages Chromium gave it from the system's.
   * It gives them at every start, whatever was set before. */
  readonly #sessions: readonly (readonly [Checks, string[]])[]

  /** Holds `sessions` from checking, until `set`. */
  constructor(sessions: readonly Checks[]) {
    this.#sessions = sessions.map((each) => [
      each,
      each.getSpellCheckerLanguages(),
    ])
    this.set(false)
  }

  /** Checks, or stops, as browser.toml says. */
  set(on: boolean): void {
    for (const [session, languages] of this.#sessions) {
      session.setSpellCheckerLanguages(on ? languages : [])
      // After the languages: with none, Chromium turns this off itself. On
      // a Mac the system checks, by its own languages, and only this says.
      session.setSpellCheckerEnabled(on)
    }
  }
}
