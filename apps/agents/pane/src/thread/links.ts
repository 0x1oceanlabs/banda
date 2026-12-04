/**
 * How a web link in a Thread opens: one an App claims in that App (ADR
 * 0154, decision 2), else as the router says for its Project (ADR 0106,
 * law 3): in Banda's browser where that runs, else, and with
 * Ctrl always, in this device's. Each goes through the router, so no link
 * leaves the Pane past it: an address of another machine's own, as
 * `localhost` on arc, says whose it is instead (`link.open`).
 */
import { claimOf, type LinkClaim } from "@banda/ui/lib/claims"
import { linkHint, outsideHint } from "@banda/ui/lib/links"
import type { PaneProps } from "@banda/ui/pane"
import type { ProjectId } from "@banda/contract"
import type { ThreadArgs } from "./session"

type Handles = Pick<PaneProps<ThreadArgs>, "run" | "runs">

export type ThreadLinks = {
  /** Opens `address` in Banda, or, with `outside`, in this device's
   * browser. */
  open: (address: string, outside: boolean) => void
  /** Whether it opens in Banda: in the App that claims it, or in
   * Banda's browser. */
  inBanda: (address: string) => boolean
  /** Whether it opens from this device at all. */
  opensHere: (address: string) => boolean
  /** What it says under the pointer. */
  title: (address: string) => string
}

/** The web links of a Thread in `project`, from what its Pane holds: one
 * an App `claims` opens in that App (ADR 0154, decision 3). */
export function linksOf(
  { run, runs }: Handles,
  project: ProjectId,
  claims: readonly LinkClaim[] = []
): ThreadLinks {
  const claimed = (address: string) =>
    run === undefined ? undefined : claimOf(claims, address, project, runs)
  const inBanda = (address: string) =>
    run !== undefined &&
    (claimed(address) !== undefined ||
      runs?.("browser.open", { address, project }).runs !== false)
  const refused = (address: string) => {
    const opens = runs?.("link.open", { url: address })
    return opens && !opens.runs ? opens.why : undefined
  }
  return {
    inBanda,
    opensHere: (address) => refused(address) === undefined,
    open: (address, outside) => {
      const claim = outside ? undefined : claimed(address)
      if (claim) run?.(claim.action, { address, project })
      else if (!outside && inBanda(address))
        run?.("browser.open", { address, project })
      else run?.("link.open", { url: address })
    },
    title: (address) =>
      inBanda(address)
        ? linkHint(address)
        : (refused(address) ?? outsideHint(address)),
  }
}
