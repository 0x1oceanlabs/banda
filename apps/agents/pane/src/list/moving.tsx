/**
 * Moving a Thread to another Project, as the Person asks it from the
 * Thread menu (ADR 0098, decision 14; ADR 0116, decision 7; ADR 0125):
 * the Projects the dialog lists ({@link placesOf}, `MoveThread.tsx`), and
 * the ask ({@link move}), which the Thread's engine takes from there.
 * While this Window stays open it says how the move ended, and shows the
 * Thread where it went; the Thread itself says how far its move is, in
 * every window (`thread/Moving.tsx`).
 */
import type { Machine } from "@banda/core/react"
import type { ProjectId } from "@banda/contract"
import type { ThreadId } from "@banda/contract/agents"
import { toast } from "@banda/ui/components/sonner"
import { problem } from "@banda/ui/lib/words"
import type { MarkState } from "@banda/ui/lib/mark-state"
import type { WindowApi } from "@banda/ui/module"
import type { Listed } from "@banda/ui/pane"
import { mayArchive } from "@banda/ui/status"
import { paneOf } from "@banda/ui/pane"
import { threadPane } from "../ThreadPane"
import { ask, type End, type How } from "./move"
/** The Top layer part that moves a Thread, as `WindowApi.top` asks for
 * it: its args are the Thread's `project` and `item`, and `to`, the
 * Project it moves to, when what asked names one. */
export const MOVE = "agents.move"

/** A Thread the Person moves: where it is. */
export type Asked = { project: ProjectId; listed: Listed }

/** A Project a Thread may move to, and the machine it is on. */
export type Place = {
  project: ProjectId
  name: string
  folder: string
  /** Its machine's key in `hosts.toml`; none for this machine. */
  host?: string
}

/** The machines' Projects a Thread in `project` on `host` may move to,
 * as the dialog groups them: its own machine first, then the others as
 * the Window lists them, an away one with none. Not the Project it is
 * in, and none of No Project. */
export function placesOf<M extends Machine>(
  machines: readonly M[],
  project: ProjectId,
  host: string | undefined
): { machine: M; own: boolean; places: Place[] }[] {
  const groups = machines.map((machine) => ({
    machine,
    own: machine.host === host,
    places:
      machine.state === "away"
        ? []
        : machine.projects
            .filter((one) => one.id !== project && !one.scratch)
            .map(({ id, name, folder }) => ({
              project: id,
              name,
              folder,
              ...(machine.host !== undefined && { host: machine.host }),
            })),
  }))
  return [
    ...groups.filter((group) => group.own),
    ...groups.filter((group) => !group.own),
  ]
}

/** Whether a Thread works or asks: it moves once it is at rest. */
export const busy = (mark: MarkState) => !mayArchive({ mark })

/** How long an ask is quiet at first: a quick move only says its end. */
const QUIET = 400

/** "8 KB", "3.1 MB": a size a toast says. */
export function sized(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`
  if (bytes < 1024 * 1024) return `${Math.round(bytes / 1024)} KB`
  const mb = bytes / (1024 * 1024)
  return `${mb < 10 ? mb.toFixed(1) : Math.round(mb)} MB`
}

/** Shows the Thread in the Project it moved to, in place of the Panes
 * that showed it where it was. */
function follow(
  window: WindowApi,
  from: ProjectId,
  to: ProjectId,
  { id, harness, title }: Listed
) {
  window.run("pane.put-away", { project: from, item: id })
  window.run("pane.pick", {
    project: to,
    pane: paneOf(threadPane, {
      thread: id as ThreadId,
      harness: harness ?? "",
      title,
    }),
  })
}

/**
 * Asks the Thread's engine to move it to `to` (`ask`), and, while this
 * Window is open, says how it ended: moved, it is shown where it went;
 * else it stays, and its own line says why. A Thread at work moves when
 * its turn ends, or now with `how.stop`, whether or not a window is open.
 */
export async function move(
  window: WindowApi,
  { project, listed }: Asked,
  { from, to }: { from: End; to: End },
  how: How = {}
): Promise<void> {
  const thread = listed.id as ThreadId
  const id = `agents.move.${thread}`
  const where = from.host === to.host ? to.name : `${to.name} on ${to.machine}`
  const waits = busy(listed.mark) && !how.stop
  try {
    await ask({ thread, from, to }, how)
  } catch (error) {
    toast.error(problem(error, "Move"))
    return
  }
  // A quick move only says its end.
  const said = setTimeout(
    () =>
      waits
        ? toast(`Moves to ${where} when its turn ends`, { id })
        : toast(`Moving to ${where}…`, { id, duration: Infinity }),
    QUIET
  )
  let stop = () => {}
  const end = (words?: string) => {
    clearTimeout(said)
    stop()
    if (words) toast(words, { id, duration: 4000 })
    else toast.dismiss(id)
  }
  // Its engine says the moves it has yet to end: once this one is not
  // among them, the Thread left its Project or stays in it.
  stop = from.engine.stream(
    project,
    "agents.moving",
    {},
    (moving) => {
      // This move, not one asked since for another Project.
      if (
        moving.some(
          (one) => one.thread === thread && one.project === to.project
        )
      )
        return
      stop()
      from.engine.call("agents.tasks", {}, { project, once: true }).then(
        ({ tasks }) => {
          if (tasks.some((one) => one.id === thread))
            return end(`Not moved: the Task stays in ${from.name}.`)
          follow(window, project, to.project, listed)
          end(`Moved to ${where}`)
        },
        () => end()
      )
    },
    // Its machine went away: the move goes on there, unseen from here.
    () => end()
  )
}
