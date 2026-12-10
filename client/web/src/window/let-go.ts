/**
 * A Pane that leaves every workspace lets its module let go of what this
 * device keeps for it, as the browser's views; one moved, or drawn still,
 * has not left. What its Project's engine keeps, that engine lets go of
 * by itself as the workspaces say the Pane left, as a terminal its shell
 * (P1-8); on another machine, this machine's engine carries the word
 * there, and keeps it while that machine is away (ADR 0182). The toast
 * says so then.
 */
import { useEffect, useRef } from "react"
import { type KeptHosts, paneHost } from "@banda/core"
import { toast } from "@banda/ui/components/sonner"
import { closedOf, identityOf, kindAct } from "../registry"
import { left, type Workspaces } from "../tiling/model"

export function useLetsGo(standing: Workspaces, kept: KeptHosts): void {
  const before = useRef(standing)
  useEffect(() => {
    for (const entry of left(before.current, standing, identityOf)) {
      closedOf(entry)
      const host = kept.hostOf(entry.project, paneHost(entry.pane))
      const shown = host ? kept.shown(host) : undefined
      const state = shown?.state.state
      if (
        shown &&
        (state === "away" || state === "stopped") &&
        kindAct(entry.pane)?.at === "owner"
      )
        toast(`Closes on ${shown.named.name} once it is back`)
    }
    before.current = standing
  }, [kept, standing])
}
