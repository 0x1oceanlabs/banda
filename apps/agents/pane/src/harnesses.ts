/**
 * The Harnesses this computer can start, and who is signed in to each, as
 * the Panes show them: the machine's module `harnesses` (ADR 0040), which
 * names no Project.
 */
import type { HarnessView } from "@banda/contract/harnesses"

export {
  useAccount,
  useAccounts,
  useHarnesses,
} from "@banda/ui/hooks/use-harnesses"

/** What a sentence calls a Harness, `Claude` for Claude Code, or its ID
 * when this computer does not know it. */
export function harnessShort(harnesses: HarnessView[], id: string): string {
  return harnesses.find((harness) => harness.id === id)?.short ?? id
}

/** A Harness's name, or `unknown` when this computer does not know it:
 * its ID, unless the caller kept its name (ADR 0105, Q6). */
export function harnessName(
  harnesses: HarnessView[],
  id: string,
  unknown = id
): string {
  return harnesses.find((harness) => harness.id === id)?.name ?? unknown
}
