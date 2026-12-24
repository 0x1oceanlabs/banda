/**
 * The slash commands a message can start with, as the composer suggests
 * them: the Harness's with the engine's own `/clear`, and, as in T3 Code,
 * the window's own `/plan` and `/default`, which switch plan mode and send
 * nothing; and `/side`, whose words go to the Task's side chat (ADR 0209).
 */
import type { Offer, Skill, SlashCommand } from "@banda/contract/agents"
import type { Known } from "@banda/ui/lib/prompt"
import { useMemo } from "react"

/** A slash command the composer suggests. One of the window's own names
 * the plan mode it switches to, or is the side chat's. */
export type Suggested = SlashCommand & { planMode?: boolean; side?: true }

const OWN: Suggested[] = [
  {
    name: "plan",
    description: "Plan before changing anything",
    planMode: true,
  },
  {
    name: "default",
    description: "Stop planning and do the work",
    planMode: false,
  },
]

const SIDE: Suggested = {
  name: "side",
  description: "Ask beside the Task, which hears none of it",
  side: true,
}

/** Every slash command a message in the Thread can start with: the
 * window's own first, those of plan mode when the Harness can plan and
 * `/side` where a side chat opens (`side`), then those the engine says. One
 * of these named as one of the window's is left out. */
export function suggested(offer: Offer, side = false): Suggested[] {
  const own = [...(offer.plans ? OWN : []), ...(side ? [SIDE] : [])]
  const taken = new Set(own.map((command) => command.name))
  return [
    ...own,
    ...offer.slash_commands.filter((command) => !taken.has(command.name)),
  ]
}

/** The plan mode a whole message switches to when it is one of the
 * window's own slash commands, as `/plan`: it is not sent. */
export function ownCommand(
  text: string,
  commands: Suggested[]
): boolean | undefined {
  const name = /^\/(\S+)$/.exec(text.trim())?.[1]
  return commands.find((command) => command.name === name)?.planMode
}

/** What a message asks of the side chat, when it starts with `/side` where
 * one opens: the words after it, none to only open it. */
export function sideWords(
  text: string,
  commands?: Suggested[]
): string | undefined {
  if (commands && !commands.some((command) => command.side)) return undefined
  const found = /^\/side(?:\s+([\s\S]*))?$/.exec(text.trim())
  return found ? (found[1] ?? "") : undefined
}

/** Whether it is one of the window's own commands, not the Harness's. */
export const isOwn = (command: Suggested): boolean =>
  command.planMode !== undefined || command.side === true

/** The window's own command a message is, as `/plan`, by its words alone:
 * for a Thread whose commands are not known yet. */
export function ownWord(text: string): string | undefined {
  if (ownCommand(text, OWN) !== undefined) return text.trim()
  return sideWords(text) === undefined ? undefined : "/side"
}

/** The commands, or skills, that fit a word: by name exactly, then names
 * that start with it, then names and descriptions that hold it. */
export function matching<Named extends { name: string; description: string }>(
  commands: Named[],
  word: string
): Named[] {
  const lower = word.toLowerCase()
  const rank = ({ name, description }: Named) => {
    const named = name.toLowerCase()
    if (named === lower) return 0
    if (named.startsWith(lower)) return 1
    if (named.includes(lower)) return 2
    if (description.toLowerCase().includes(lower)) return 3
    return undefined
  }
  return commands
    .flatMap((command, order) => {
      const found = rank(command)
      return found === undefined ? [] : [{ command, order, rank: found }]
    })
    .sort((a, b) => a.rank - b.rank || a.order - b.order)
    .map((found) => found.command)
}

/** The command Banda adds to every Harness's: it clears the conversation
 * (#4733). */
const CLEAR = "clear"

/** The commands and skills a message's words are chips of, as the
 * composer and the Thread read them: the Harness's own commands and
 * Banda's `/clear`, not the window's, which go as words with more after
 * them. Until its Harness says commands of its own, none is known, nor a
 * slip. */
export function knownOf(commands: Suggested[], skills: Skill[]): Known {
  const own = commands.filter((command) => !isOwn(command))
  return {
    commands: own.some((command) => command.name !== CLEAR)
      ? new Set(own.map((command) => command.name))
      : undefined,
    skills: new Set(skills.map((skill) => skill.name)),
  }
}

/** The commands a Thread's composer suggests, and what its messages'
 * words are chips of, kept while its Harness offers the same. */
export function useOffered(
  offer: Offer,
  side: boolean
): {
  commands: Suggested[]
  known: Known
} {
  const commands = useMemo(() => suggested(offer, side), [offer, side])
  const known = useMemo(
    () => knownOf(commands, offer.skills),
    [commands, offer.skills]
  )
  return { commands, known }
}
