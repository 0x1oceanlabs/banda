/**
 * How the limits' widget looks (ADR 0055, decision 2): `limits.look` in
 * harnesses.toml, which the engine reads as it answers. In the new window
 * the widget's settings in Edit bar write it (#3926). In the old one its
 * context menu does, a row run as an action, as every menu row is
 * (`harnesses.limits.look`): the widget is not where the action runs, so
 * why a write was refused is kept here for it.
 */
import type { LimitsLook } from "@banda/contract/harnesses"
import { rowsOf, tomlOf } from "@banda/contract/settings"
import { Store } from "@banda/core/react"
import type { useLook } from "@banda/ui/lib/look"
import { type Action, takes } from "@banda/ui/module"

const FILE = "harnesses.toml"
const KEY = "limits.look"

/** Its settings, as its card in Edit bar shows them. */
export const SETTINGS = { file: FILE, keys: [KEY] }

/** The look the file says now, as the window follows it (`useLook`). */
export const writtenIn: Parameters<typeof useLook<unknown>>[0] = (look) =>
  look.settings[FILE]?.[KEY]?.value

const control = rowsOf(FILE).find((row) => row.key === KEY)?.control

/** The looks the Person picks from, as the file's schema names them. */
export const LOOKS: readonly { look: LimitsLook; words: string }[] =
  control?.kind === "choice"
    ? control.options.map(({ value, title }) => ({
        look: value as LimitsLook,
        words: title ?? String(value),
      }))
    : []

/** Why the last pick was refused, in the settings' words: the harnesses
 * module's own, from its action to its widget. */
export const picked = new Store<{ refused: string } | null>(null)

/** Writes the look `look` names for the limits' widget. */
export const pickLook: Action = {
  id: "harnesses.limits.look",
  title: "Show the usage limits as",
  section: "Agents",
  unlisted: true,
  args: takes(
    {
      look: `how the widget shows them: ${LOOKS.map((one) => one.look).join(", ")}`,
    },
    ["look"]
  ),
  run: (window, args = {}) => {
    const look = LOOKS.find((one) => one.look === args.look)?.look
    if (!look) return
    void window.writeSetting(FILE, KEY, tomlOf(look)).then((refused) => {
      if (refused.length > 0) picked.set({ refused: refused.join(" ") })
    })
  },
}
