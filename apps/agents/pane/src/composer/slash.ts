/**
 * The slash commands a message can start with, as the composer suggests
 * them: the Harness's, and, as in T3 Code, the window's own `/plan` and
 * `/default`, which switch plan mode and send nothing.
 */
import type { Offer, Skill, SlashCommand } from "@banda/contract/agents"
import type { Known } from "@banda/ui/lib/prompt"
import { useMemo } from "react"

/** A slash command the composer suggests. One of the window's own names
 * the plan mode it switches to. */
export type Suggested = SlashCommand & { planMode?: boolean }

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

/** Every slash command a message in the Thread can start with: the
 * window's own first, when the Harness can plan, then the Harness's. One
 * of the Harness's named as one of the window's is left out. */
export function suggested(offer: Offer): Suggested[] {
  const own = offer.plans ? OWN : []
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

/** The commands and skills a message's words are chips of, as the
 * composer and the Thread read them: the Harness's own commands, not the
 * window's, which go as words with more after them. Until its Harness
 * says commands of its own, none is known, nor a slip. */
export function knownOf(commands: Suggested[], skills: Skill[]): Known {
  const own = commands.filter((command) => command.planMode === undefined)
  return {
    commands:
      own.length > 0 ? new Set(own.map((command) => command.name)) : undefined,
    skills: new Set(skills.map((skill) => skill.name)),
  }
}

/** The commands a Thread's composer suggests, and what its messages'
 * words are chips of, kept while its Harness offers the same. */
export function useOffered(offer: Offer): {
  commands: Suggested[]
  known: Known
} {
  const commands = useMemo(() => suggested(offer), [offer])
  const known = useMemo(
    () => knownOf(commands, offer.skills),
    [commands, offer.skills]
  )
  return { commands, known }
}
