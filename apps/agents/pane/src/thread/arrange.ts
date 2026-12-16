/**
 * The action that writes how the sections of a Task's details stand,
 * `[details]` in agents.toml (#2742, row 50): the card's ⋯, a drag in it
 * and an Agent all run it.
 */
import { tomlOf } from "@banda/contract/settings"
import { toast } from "@banda/ui/components/sonner"
import { type Action, takes } from "@banda/ui/module"

export const ARRANGE = "agents.details.arrange"

/** Sections' ids in a row, each once. */
export const idsOf = (said: string): string[] => [
  ...new Set(said.split(/\s+/).filter(Boolean)),
]

export const arrangeDetails: Action = {
  id: ARRANGE,
  title: "Put the sections of a Task's details in order, or hide some",
  section: "Task",
  unlisted: true,
  args: takes({
    order:
      "every section's id, the first at the top, with a space between, as: agents.plan git.branch pulls.linked",
    hidden:
      "the ids of the ones not shown, with a space between; empty shows all",
  }),
  run: async (window, args = {}) => {
    // One after the other, as they are one file.
    for (const key of ["order", "hidden"] as const) {
      const said = args[key]
      if (typeof said !== "string") continue
      const wrong = await window.writeSetting(
        "agents.toml",
        `details.${key}`,
        tomlOf(idsOf(said))
      )
      if (wrong.length === 0) continue
      toast("The details stay as they were", { description: wrong.join(" ") })
      return
    }
  },
}
