/** How the Thread Pane shows a message's text (ADR 0010, decision 1). */
import { KINDS } from "@banda/ui/lib/prompt"

/** A picture in an Agent's words, as `![the bar, dark](/shots/bar.png)`. */
export const PICTURE = /!\[[^\]]*\]\([^)]*\)/

/** Code in words: a run of backticks, what it fences, and the same run. A
 * command with backticks in it is fenced by a longer run, as markdown's
 * code is: "Run command `` echo `date` ``". */
export const CODE = /(?<!`)(`+)(?!`)([\s\S]+?)(?<!`)\1(?!`)/

/** The first line of `text` with words in it, without the markup that
 * starts a heading, a list or a quote, or marks words bold or as code: a
 * plan's title, a sub-agent's report as its row says it. */
export function firstLine(text: string | undefined): string | undefined {
  const line = text
    ?.split("\n")
    .map((one) => one.trim())
    .find(Boolean)
  const plain = line
    ?.replace(/^(?:#{1,6}\s+|>\s*|[-*+]\s+|\d+[.)]\s+)+/, "")
    // Bold, emphasis and code marks, but an underscore inside a name; code
    // keeps every character it fences: `rm *.txt` is no emphasis.
    .replace(
      new RegExp(`${CODE.source}|\\*\\*|__|\`|(?<!\\w)[*_]|[*_](?!\\w)`, "g"),
      (_, fence?: string, code?: string) => (fence ? code!.trim() : "")
    )
    .trim()
  return plain || undefined
}

/** A plan's title: its first line, without markdown's marks. */
export function planTitle(text: string): string {
  return firstLine(text) ?? ""
}

/** Whether `text` holds words about a sub-agent, which may be a chip. */
export function namesSubagent(text: string): boolean {
  return text.search(KINDS.subagent.read) >= 0
}
