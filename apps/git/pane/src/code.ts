/**
 * The addresses of code on GitHub the Diff shows (ADR 0154, decisions 4
 * and 7): a commit's, and a compare of two commits, as a pull request's
 * Code names its files. Each opens the Project's Diff in that scope; a
 * commit the folder lacks is fetched from the repository the address
 * names. Pure, so plain tests cover it.
 */
import { asUrl } from "@banda/ui/lib/as-url"
import type { Scope } from "./scope"

const SHA = "([0-9a-f]{7,64})"
const WHOLE = "([0-9a-f]{40}|[0-9a-f]{64})"
const REPO = "/([\\w.-]+)/([\\w.-]+)"
const COMMIT = new RegExp(`^${REPO}/commit/${SHA}/?$`, "i")
// Only commits: a compare of branches is the browser's, as their tips
// here may not be GitHub's.
const COMPARE = new RegExp(`^${REPO}/compare/${WHOLE}\\.\\.\\.${WHOLE}/?$`, "i")

/** A scope of code on GitHub: a commit's, or a compare's. */
export type Code = Extract<Scope, { kind: "commit" | "compare" }>

/** The scope the code at `address` is, or none for an address that is no
 * commit's or compare's on github.com. */
export function codeOf(address: string): Code | null {
  const url = asUrl(address)
  if (url?.hostname !== "github.com") return null
  const commit = COMMIT.exec(url.pathname)
  if (commit) {
    const [, owner, name, sha] = commit
    return { kind: "commit", sha, subject: "", from: repoOf(owner, name) }
  }
  const compare = COMPARE.exec(url.pathname)
  if (compare) {
    const [, owner, name, base, head] = compare
    return { kind: "compare", base, head, from: repoOf(owner, name) }
  }
  return null
}

const repoOf = (owner: string, name: string) =>
  `https://github.com/${owner}/${name}`
