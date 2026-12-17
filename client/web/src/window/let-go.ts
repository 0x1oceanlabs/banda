/**
 * A Pane that leaves every workspace lets its module let go of what this
 * device keeps for it, as the browser's views; one moved, or drawn still,
 * has not left. What its Project's engine keeps, that engine lets go of
 * by itself as the workspaces say the Pane left, as a terminal its shell
 * (P1-8); on another machine, this machine's engine carries the word
 * there, and keeps it while that machine is away (ADR 0182). The toast
 * says so then; and that it never reaches a machine in no network of
 * this one's, as one this device reaches only over ssh. It is said only of
 * what ran there for that Pane (`PaneKind.running`) and no Pane shows any
 * more: not as a tab goes to another address (#3765), nor of a file's Pane
 * or an empty tile, which leave nothing running (#3936).
 */
import { useEffect, useRef } from "react"
import { type KeptHosts, paneHost } from "@banda/core"
import { toast } from "@banda/ui/components/sonner"
import { closedOf, identityOf, runningOf } from "../registry"
import { entries, type Entry, left, type Workspaces } from "../tiling/model"

export function useLetsGo(standing: Workspaces, kept: KeptHosts): void {
  const before = useRef(standing)
  useEffect(() => {
    for (const entry of left(before.current, standing, identityOf)) {
      closedOf(entry)
      const host = kept.hostOf(entry.project, paneHost(entry.pane))
      if (host && leavesRunning(entry, standing)) void toldWhere(kept, host)
    }
    before.current = standing
  }, [kept, standing])
}

/** Whether something `entry`, whose Pane left, kept running on its
 * Project's machine is in no Pane that stands. */
export function leavesRunning(entry: Entry, standing: Workspaces): boolean {
  const { project, pane } = entry
  const ran = runningOf(pane)
  if (!ran.length) return false
  const runs = entries(standing)
    .filter((one) => one.project === project && one.pane.kind === pane.kind)
    .flatMap((one) => runningOf(one.pane))
  return ran.some((id) => !runs.includes(id))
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
