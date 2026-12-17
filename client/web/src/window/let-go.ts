/**
 * A Pane that leaves every workspace lets its module let go of what this
 * device keeps for it, as the browser's views; one moved, or drawn still,
 * has not left. What its Project's engine keeps, that engine lets go of
 * by itself as the workspaces say the Pane left, as a terminal its shell
 * (P1-8); on another machine, this machine's engine carries the word
 * there, and keeps it while that machine is away (ADR 0182). The toast
 * says so then; and that it never reaches a machine in no network of
 * this one's, as one this device reaches only over ssh. A Pane that only
 * shows other args in its place, as a tab that went to another address,
 * closed nothing: its module hears of it, and no toast comes (#3765).
 */
import { useEffect, useRef } from "react"
import { type KeptHosts, paneHost } from "@banda/core"
import { toast } from "@banda/ui/components/sonner"
import { closedOf, identityOf, kindAct, showsOf } from "../registry"
import { entries, type Entry, left, type Workspaces } from "../tiling/model"

export function useLetsGo(standing: Workspaces, kept: KeptHosts): void {
  const before = useRef(standing)
  useEffect(() => {
    for (const entry of left(before.current, standing, identityOf)) {
      closedOf(entry)
      const host = kept.hostOf(entry.project, paneHost(entry.pane))
      if (
        host &&
        kindAct(entry.pane)?.at === "owner" &&
        !stands(entry, standing)
      )
        void toldWhere(kept, host)
    }
    before.current = standing
  }, [kept, standing])
}

/** Whether the place of `entry`, whose Pane left, only shows other args
 * of it: the same thing still (`PaneKind.shows`), or it showed none yet,
 * as a new Task's draft. Given another, as another terminal, it left the
 * first one behind. */
export const stands = (
  { id, project, pane }: Entry,
  standing: Workspaces
): boolean => {
  const thing = showsOf(pane)
  return entries(standing).some(
    (one) =>
      one.id === id &&
      one.project === project &&
      one.pane.kind === pane.kind &&
      (thing === null || showsOf(one.pane) === thing)
  )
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
