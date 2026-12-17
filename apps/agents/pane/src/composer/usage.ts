/**
 * What an Agent used, in words: how full its context is, and what its
 * session cost so far. The composer's ring and an Arc's details say it
 * alike. Pure, so plain tests cover it.
 */
import type { Cost, Usage } from "@banda/contract/agents"

const compact = new Intl.NumberFormat("en", { notation: "compact" })

/** The share of its context it used, in whole percent. */
export const shareOf = ({ used, size }: Usage): number =>
  size > 0 ? Math.round((used / size) * 100) : 0

/** "64% of the context used: 128K of 200K tokens". */
export const contextWords = (usage: Usage): string =>
  `${shareOf(usage)}% of the context used: ${compact.format(usage.used)} of ${compact.format(usage.size)} tokens`

/** "$1.24". */
export const costWords = ({ amount, currency }: Cost): string =>
  new Intl.NumberFormat("en", { style: "currency", currency }).format(amount)
