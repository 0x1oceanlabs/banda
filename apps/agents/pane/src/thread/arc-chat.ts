/**
 * The order of an Arc's chat (#5597; ADR 0187): a talk with an assistant.
 * What it says comes first, and what it did for that is one line after its
 * words, with the files it changed inside. Pure, so plain tests cover it.
 */
import type { Item } from "@banda/contract/agents"
import { isPersons, isReply } from "./state"
import { type Line, turnOf } from "./timeline"

/** Whether the Arc whose Agent is `self` said `item` itself: another Task's
 * message is one of its chat too, and none of its words. */
export function isOwn(item: Item, self?: string): boolean {
  return isReply(item) && (self === undefined || item.author.id === self)
}

/** What an Arc said that no fold hides, by the entries' IDs: first after
 * each message its Person wrote into a turn that ran, as it answers them
 * there though it worked on after, and last in each turn, though another
 * Task's message came after. */
export function staysOf(lines: readonly Line[], self?: string): string[] {
  const asked = new Set<string | undefined>()
  const last = new Map<string | undefined, string>()
  const answers = lines.flatMap((line) => {
    if (line.kind !== "item") return []
    const { item } = line
    if (isPersons(item)) asked.add(item.turn)
    if (!isOwn(item, self)) return []
    last.set(item.turn, item.id)
    return asked.delete(item.turn) ? [item.id] : []
  })
  return [...answers, ...last.values()]
}

/**
 * `lines` with each fold after the words its work led to: its turn's last
 * reply, or the last before its Person wrote into the turn again. One that
 * led to no words stays where it is. The files a turn changed go into its
 * last fold; a turn with none keeps their card.
 */
export function asTalk(lines: readonly Line[], self?: string): Line[] {
  const placed = lines.map((line, at) => ({ line, at }))
  // Each turn's last fold so far, and whether its words may still come.
  const folds = new Map<string, { its: (typeof placed)[0]; open: boolean }>()
  const inside = new Set<number>()
  for (const [at, line] of lines.entries()) {
    const turn = turnOf(line)
    if (turn === undefined) continue
    if (line.kind === "fold") folds.set(turn, { its: placed[at]!, open: true })
    const fold = folds.get(turn)
    if (!fold) continue
    const { its } = fold
    if (line.kind === "changes" && its.line.kind === "fold") {
      its.line = { ...its.line, lines: [...its.line.lines, line] }
      inside.add(at)
    } else if (line.kind === "item" && isPersons(line.item)) fold.open = false
    else if (
      fold.open &&
      (line.kind === "plan" || (line.kind === "item" && isOwn(line.item, self)))
    )
      // Right after it, before the line that followed it.
      its.at = at + 0.5
  }
  return placed
    .filter((_, at) => !inside.has(at))
    .sort((a, b) => a.at - b.at)
    .map(({ line }) => line)
}
