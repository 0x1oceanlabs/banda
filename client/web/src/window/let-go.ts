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
 * or an empty tile, which leave nothing running (#3936). One who only
 * reads here closes no Pane of another machine, and is told of this
 * machine alone: they are told nothing (#3418).
 */
import { useEffect, useRef } from "react"
import { HERE, type KeptHosts, paneHost } from "@banda/core"
import { toast } from "@banda/ui/components/sonner"
import { closedOf, identityOf, runningOf } from "../registry"
import { yourRole } from "../settings/roles"
import { entries, type Entry, left, type Workspaces } from "../tiling/model"

export function useLetsGo(standing: Workspaces, kept: KeptHosts): void {
  const before = useRef(standing)
  useEffect(() => {
    // Asked once, however many Panes left at once.
    let reads: Promise<boolean> | undefined
    const onlyReads = () => (reads ??= readsOnly(kept))
    for (const entry of left(before.current, standing, identityOf)) {
      closedOf(entry)
      const host = kept.hostOf(entry.project, paneHost(entry.pane))
      if (host && leavesRunning(entry, standing))
        void toldWhere(kept, host, onlyReads)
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
 * network of this machine's, which is what the Person can change. Not to
 * one who only reads (`onlyReads`). */
export async function toldWhere(
  kept: KeptHosts,
  host: string,
  onlyReads: () => Promise<boolean>
) {
  const member = await kept.member(host)
  if (member !== false && !away(kept, host)) return
  if (await onlyReads()) return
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
  if (away(kept, host)) toast(`Closes on ${name} once it is back`, { id })
}

function away(kept: KeptHosts, host: string): boolean {
  const state = kept.shown(host)?.state.state
  return state === "away" || state === "stopped"
}

/** Whether the Person is a viewer of this machine, who only reads, as
 * its engine says; not where it does not say. */
export async function readsOnly(kept: KeptHosts): Promise<boolean> {
  const members = await kept
    .engine(HERE)
    .call("members.list", {})
    .catch(() => undefined)
  return members !== undefined && yourRole(members) === "viewer"
}
