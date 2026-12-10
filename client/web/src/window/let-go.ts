/**
 * A Pane that leaves every workspace lets its module let go of what this
 * device keeps for it, as the browser's views; one moved, or drawn still,
 * has not left. What its Project's engine keeps, that engine lets go of
 * by itself as the workspaces say the Pane left, as a terminal its shell
 * (P1-8); on another machine, this machine's engine carries the word
 * there, and keeps it while that machine is away (ADR 0182). The toast
 * says so then; and that it never reaches a machine in no network of
 * this one's, as one this device reaches only over ssh.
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
      if (host && kindAct(entry.pane)?.at === "owner")
        void toldWhere(kept, host)
    }
    before.current = standing
  }, [kept, standing])
}

/** Says where a close of a Pane of host `host` goes, when not at once:
 * once that machine is back, while it is away; never, while it is in no
 * network of this machine's, which is what the Person can change. */
async function toldWhere(kept: KeptHosts, host: string) {
  const member = await kept.member(host)
  const shown = kept.shown(host)
  if (!shown) return
  const name = shown.named.name
  // One toast for a machine, however many of its Panes closed at once.
  const id = `closed-on-${host}`
  if (member === false)
    return toast(
      `Still running on ${name}: it is not in your network. Add it in Settings → Machines.`,
      { id }
    )
  const state = shown.state.state
  if (state === "away" || state === "stopped")
    toast(`Closes on ${name} once it is back`, { id })
}
