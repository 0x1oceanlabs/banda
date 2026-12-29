/**
 * The question before an Arc is archived or turned back into a Task (ADR
 * 0227, decisions 2 and 8), asked where anything is lost: what becomes of
 * its Tasks, and the Arc they are handed on to. The delete's is the
 * Window's own (`DeleteDialog`), with the same part in it.
 */
import { useMachines, useStore } from "@banda/core/react"
import { ArcLeaving } from "@banda/ui/components/arc-leaving"
import { Button } from "@banda/ui/components/button"
import {
  AlertDialog,
  DialogContent,
  DialogFooter,
} from "@banda/ui/components/dialog"
import { type Found, workOf } from "@banda/ui/lib/arc-leaving"
import type { Lists } from "@banda/ui/pane"
import { may } from "@banda/ui/status"
import { itemOf, type TopPart, type TopProps } from "@banda/ui/module"
import { CircleAlertIcon } from "lucide-react"
import { useState } from "react"
import { handWork, type How, LEAVING } from "./leaving"

const SAYS: Record<How, [title: (name: string) => string, act: string]> = {
  archive: [(name) => `Archive “${name}”?`, "Archive"],
  close: [(name) => `Close “${name}” for everyone?`, "Close"],
  back: [(name) => `Turn “${name}” back into a Task?`, "Turn back"],
}

const itself = (lists: Lists) => lists

/** It, for the Arc its args name; none when that is none the Window lists,
 * as one that left meanwhile. */
export const leavingArc: TopPart = {
  id: LEAVING,
  Part: (props) => {
    const arc = itemOf(props.window, props.args)
    // Asked of another Arc, it begins anew.
    return arc ? <Leaving key={arc.listed.id} {...props} arc={arc} /> : null
  },
}

function Leaving({
  window,
  args,
  arc,
  onClose,
  onYes,
}: TopProps & { arc: Found }) {
  const lists = useStore(window.items, itself)
  const machines = useMachines() ?? window.machines()
  const work = workOf(lists, machines, arc)
  // What it alone heard of as it was asked, as the Arc picked may hear it
  // since; the Tasks as they are, as it may start one, and some may have gone.
  const [hears] = useState(work.leaves.hears)
  const leaves = { leads: work.leaves.leads, hears }
  const [to, setTo] = useState<Found>()
  const [why, setWhy] = useState<string>()
  const [busy, setBusy] = useState(false)
  const [title, act] = SAYS[args.how as How]
  const cancel = () => {
    if (!busy) onClose()
  }
  const leave = async () => {
    // At work since it asked: it would stay, with its work gone.
    if (
      args.how !== "back" &&
      !may(arc.listed, args.how as "archive" | "close")
    )
      return setWhy(
        `“${arc.listed.title}” is at work: it stays until it is done.`
      )
    if (to) {
      setBusy(true)
      const now = work.others.find(({ listed }) => listed.id === to.listed.id)
      const refused = await handWork(window, arc, leaves, now ?? to)
      if (refused !== undefined) {
        setBusy(false)
        return setWhy(refused)
      }
    }
    onYes()
  }
  return (
    <AlertDialog open onOpenChange={(open) => !open && cancel()}>
      <DialogContent showCloseButton={false}>
        <ArcLeaving
          title={title(arc.listed.title)}
          leaves={leaves}
          others={work.others}
          to={to}
          onPick={setTo}
          nameOf={(project) =>
            window
              .machines()
              .flatMap(({ projects }) => projects)
              .find(({ id }) => id === project)?.name
          }
        />
        {why !== undefined && (
          <p role="alert" className="flex gap-2">
            <CircleAlertIcon className="mt-0.5 size-4 shrink-0 text-destructive" />
            <span>{why}</span>
          </p>
        )}
        <DialogFooter>
          <Button
            type="button"
            variant="outline"
            autoFocus
            disabled={busy}
            onClick={cancel}
          >
            Cancel
          </Button>
          <Button type="button" disabled={busy} onClick={() => void leave()}>
            {act}
          </Button>
        </DialogFooter>
      </DialogContent>
    </AlertDialog>
  )
}
