/**
 * Find in the Thread, as T3 Code's Mod+F (ADR 0010, decision 9): which
 * lines hold the words, so a folded one opens to show them. Pure, so
 * plain tests cover it; the Pane marks the words themselves where they
 * show.
 */
import type { Item, Subagent, SubagentId } from "@banda/contract/agents"
import { answeredOf, headline } from "../asking/asking"
import { said } from "../entries/parts/calls"
import { fileChange } from "../entries/parts/changes"
import { parts as shownOf } from "../entries/parts/diff"
import { wordsOf as laneWordsOf } from "./subagents"
import type { Line, Wake } from "./timeline"

/** The Thread's sub-agents, whose rows Find reads: by their ID, and the
 * model their Thread runs on, by its name, which a row names only when its
 * own is another. */
export type Lanes = {
  byId: ReadonlyMap<SubagentId, Subagent>
  model?: string
}

/** The words an item folds under its own line include a thought, a sent
 * message, what a tool call read and printed, and the lines a change's
 * diff shows, with the file's folder and its name, which are
 * drawn apart. A call with a picture may say its text on its line
 * instead (`ToolCall`), so that text is left out: Find opens nothing for
 * words it could not mark. A command its line says by its purpose folds
 * the command. */
function foldedOf({ body }: Item): string {
  if (body.kind === "thought" || body.kind === "sent") return body.text
  if (body.kind !== "tool") return ""
  const { command } = said(body, "done")
  const pictured = body.content.some((part) => part.kind === "image")
  const words = body.content.flatMap((part) => {
    if (part.kind === "text") return pictured ? [] : [part.text]
    if (part.kind !== "diff") return []
    const slash = part.path.lastIndexOf("/") + 1
    const { lines } = fileChange(part.path, part.old, part.new)
    return [
      part.path.slice(0, slash),
      part.path.slice(slash),
      ...shownOf(lines).flatMap((line) =>
        line.kind === "gap" ? [] : [line.text]
      ),
    ]
  })
  return [command ?? "", ...words, body.output?.text ?? ""].join("\n")
}

/** The words an item shows. */
function wordsOf({ body }: Item): string {
  switch (body.kind) {
    case "message":
    case "thought":
    case "notice":
      return body.text
    // What a call folds is found once its entry opens: see `folds`.
    case "tool":
      return body.about ?? body.title
    case "question": {
      // Its card says its first line, and once answered its line says
      // what was decided too (#3439): Find marks no words they hide.
      if (body.state === "open") return headline(body.title)
      const { asked, decided } = answeredOf(body)
      return `${asked}\n${decided}`
    }
    case "visual":
      return body.title
    case "issue":
      return `${body.title}\n${body.body}`
    case "plan":
      return body.steps.map((step) => step.text).join("\n")
    case "moved":
      return ""
    // Find reads a sub-agent's record, not its anchor (ADR 0103, Open
    // questions): see `has`.
    case "subagent":
    case "crew":
      return ""
    case "messaged":
      return body.text ?? ""
    case "sent":
      // The destination is visible even while the message is folded.
      return body.to.title
  }
}

/** Each item's words in lower case: an item that does not change keeps
 * the same object, so only the one that grows is read again. */
const lowered = new WeakMap<Item, string>()

/** The same for what each item folds. */
const loweredFolded = new WeakMap<Item, string>()

/** From this many letters a query opens the entries that fold it: one or
 * two letters are in nearly every call's output, and would open them
 * all. */
const OPENS_FROM = 3

/** Whether `item` folds `query` under its own line. Messages participate
 * in Find even for one character, as they do on the receiving side. */
export function folds(item: Item, query: string): boolean {
  if (!query || (item.body.kind !== "sent" && query.length < OPENS_FROM))
    return false
  let words = loweredFolded.get(item)
  if (words === undefined) {
    words = foldedOf(item).toLocaleLowerCase()
    loweredFolded.set(item, words)
  }
  return words.includes(query.toLocaleLowerCase())
}

/** Each sub-agent's words in lower case, by its record, and the model
 * they were read beside: its anchor stays the same entry while it
 * changes, and a record that changes is a new object. */
const loweredLanes = new WeakMap<Subagent, { model?: string; words: string }>()

/** The words of the row sub-agent `lane` shows, in lower case. */
function laneWords(lane: Subagent, { byId, model }: Lanes): string {
  const was = loweredLanes.get(lane)
  if (was && was.model === model) return was.words
  const words = laneWordsOf(lane, [...byId.values()], model).toLocaleLowerCase()
  loweredLanes.set(lane, { model, words })
  return words
}

function has(item: Item, wanted: string, lanes: Lanes | undefined): boolean {
  if (item.body.kind === "subagent") {
    const lane = lanes?.byId.get(item.body.subagent)
    return lane !== undefined && laneWords(lane, lanes!).includes(wanted)
  }
  let words = lowered.get(item)
  if (words === undefined) {
    words = wordsOf(item).toLocaleLowerCase()
    lowered.set(item, words)
  }
  return words.includes(wanted) || folds(item, wanted)
}

/** Whether `line` holds `query`, in any case; nothing holds no words. A
 * sub-agent's row holds its label, role and how it ended, read from
 * `lanes`, the Thread's sub-agents. */
export function holds(line: Line, query: string, lanes?: Lanes): boolean {
  if (!query) return false
  const wanted = query.toLocaleLowerCase()
  switch (line.kind) {
    case "item":
    case "plan":
    case "letter":
      return has(line.item, wanted, lanes)
    case "work":
    case "subagents":
      return line.items.some((item) => has(item, wanted, lanes))
    case "fold":
      return line.lines.some((inner) => holds(inner, query, lanes))
    case "looked":
      return line.wakes.some((wake) => wakeHolds(wake, query, lanes))
    default:
      return false
  }
}

/** Whether `wake` holds `query`, in what opened it or in what it did. */
export function wakeHolds(wake: Wake, query: string, lanes?: Lanes): boolean {
  const { opener, lines } = wake
  return (
    (!!opener && holds({ kind: "item", item: opener }, query, lanes)) ||
    lines.some((line) => holds(line, query, lanes))
  )
}
