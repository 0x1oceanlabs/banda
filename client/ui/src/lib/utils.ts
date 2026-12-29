/**
 * Class names merged as Tailwind resolves them. The shadcn CLI writes `cn`
 * imports through this alias (components.json), and `@banda/ui`'s own
 * components import it from here, so the merge knows Banda's own values:
 * the type scale's levels are font sizes, not colours (ADR 0113, decision
 * 3), the five corners are radii (ADR 0080, decision 6), and the
 * elevations are shadows (ADR 0113, decision 4). Without that,
 * `cn("text-muted-foreground", "text-meta")` drops the colour.
 */
import { RENAMED, TOKENS } from "@banda/contract/look"
import { createCn } from "cn/config"

/** The levels a list of tokens names, one for each size (`meta` for
 * `--meta-size`), as `@theme` names them `text-meta`. */
const levelsOf = (tokens: readonly string[]) =>
  tokens.flatMap((token) => /^([a-z]+)-size$/.exec(token)?.slice(1) ?? [])

/** The type scale's levels, and those that went and still land on one
 * (theme.css; ADR 0228, decision 1): sizes too, so one a branch still
 * writes keeps its colour. */
const LEVELS = [
  ...levelsOf(
    Object.entries(TOKENS).flatMap(([token, { group }]) =>
      group === "font" ? [token] : []
    )
  ),
  ...levelsOf(Object.keys(RENAMED)),
]

export const cn = createCn({
  extend: {
    theme: {
      radius: ["window", "tile", "card", "control", "small", "mark"],
      shadow: ["float", "lift", "tile", "focus", "panel"],
    },
    classGroups: { "font-size": [{ text: LEVELS }] },
  },
})
