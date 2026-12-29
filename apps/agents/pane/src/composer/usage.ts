/**
 * What an Agent used, in words: how full its context is, and what its
 * session cost so far, for the composer's ring. Pure, so plain tests
 * cover it.
 */
import type { Cost, Usage } from "@banda/contract/agents"

const compact = new Intl.NumberFormat("en", { notation: "compact" })

/** The share of its context it used, in whole percent. */
export const shareOf = ({ used, size }: Usage): number =>
  size > 0 ? Math.round((used / size) * 100) : 0

/** "64% of the context used: 128K of 200K tokens". */
export const contextWords = (usage: Usage): string =>
  `${shareOf(usage)}% of the context used: ${compact.format(usage.used)} of ${compact.format(usage.size)} tokens`

/** "64% · 128K of 200K", as the ring's menu says it. */
export const usedWords = (usage: Usage): string =>
  `${shareOf(usage)}% · ${compact.format(usage.used)} of ${compact.format(usage.size)}`

/** "$1.24"; "1.24 credits" where the Harness names no currency `Intl`
 * takes, which are those of three letters. */
export const costWords = ({ amount, currency }: Cost): string => {
  try {
    const money = { style: "currency", currency } as const
    return new Intl.NumberFormat("en", money).format(amount)
  } catch {
    const plain = new Intl.NumberFormat("en", { maximumFractionDigits: 2 })
    return `${plain.format(amount)} ${currency}`.trim()
  }
}
