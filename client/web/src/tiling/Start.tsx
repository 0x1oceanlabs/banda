import { memo, useEffect, useMemo, useState } from "react"
import type { ProjectId } from "@banda/contract"
import { withHost } from "@banda/core"
import { useHere, useReach } from "@banda/core/react"
import type { Args } from "@banda/ui/module"
import { paneOf, type PaneState, type Place } from "@banda/ui/pane"
import { atStart, Choices, choicesOf, firstOf } from "../launcher"
import { KINDS } from "../registry"
import { gateOf, type Handle, PaneMount, usePaneHandles } from "./mount"
import { TILE } from "./PaneFrame"

/** The kind an empty workspace starts as: New Task's while Tasks run. */
const KIND = firstOf(KINDS)

/** Whether a part of the Top layer has the keys (`data-top`). */
const topHolds = () => document.activeElement?.closest("[data-top]") != null

/**
 * Whether a part of the Top layer holds the keys, as Settings opened just
 * as the workspace emptied: the start is drawn a moment after the key,
 * and takes no focus from it. It follows the focus out of that part.
 */
function useTopHolds(): boolean {
  const [holds, setHolds] = useState(topHolds)
  useEffect(() => {
    if (!holds) return
    const look = () => queueMicrotask(() => setHolds(topHolds()))
    document.addEventListener("focusout", look)
    return () => document.removeEventListener("focusout", look)
  }, [holds])
  return holds
}

/**
 * What the empty workspace on screen shows (ADR 0143, decision 2): the
 * first kind's start, New Task's, with its "or open" row, as + and
 * `Alt+N` open it, in the Project a Task of no Project starts in
 * (`Here.starts`). It stands in no arrangement: the workspace stays empty
 * to the engine and every other device until the Person starts something.
 * What the Pane changes of its args, as its draft or its Project, its
 * Strip keeps (`args`, `onArgs`); once they show something (`atStart`),
 * as a Task sent, or once it opens a Pane, that Pane opens on the
 * workspace (`onStart`), and this goes as the workspace has a Pane. Where
 * that kind does not open, as with its machine out of reach, the
 * workspace offers the kinds that do, as buttons.
 */
export const Start = memo(function Start({
  args,
  modules,
  live,
  run,
  onArgs,
  onStart,
}: {
  /** Its Pane's args as it changed them; none for its kind's start. */
  args: Args | undefined
  modules: readonly string[]
  /** It is on the workspace on screen, which takes the keys. */
  live: boolean
  run: (action: string, args?: Args) => void
  onArgs: (args: Args) => void
  onStart: (pane: PaneState, project: ProjectId) => void
}) {
  const project = useHere((here) => here.starts)
  const focused = useTopHolds() ? false : live
  const pane = useMemo(
    () => KIND?.start && paneOf(KIND, args ?? KIND.start),
    [args]
  )
  if (!pane)
    return (
      <Offered modules={modules} onPick={(next) => onStart(next, project)} />
    )
  return (
    <StartPane
      project={project}
      pane={pane}
      modules={modules}
      focused={focused}
      run={run}
      onArgs={onArgs}
      onStart={onStart}
    />
  )
})

function StartPane({
  project,
  pane,
  modules,
  focused,
  run,
  onArgs,
  onStart,
}: {
  project: ProjectId
  pane: PaneState
  modules: readonly string[]
  focused: boolean
  run: (action: string, args?: Args) => void
  onArgs: (args: Args) => void
  onStart: (pane: PaneState, project: ProjectId) => void
}) {
  const reach = useReach(project, undefined)
  const there = reach.host ?? undefined
  const onHost = useMemo(() => withHost(pane, there), [pane, there])
  const owner = useMemo(() => ({ project, pane: onHost }), [project, onHost])
  const { runs } = usePaneHandles(owner, run, onHost)
  const handle = useMemo<Handle>(
    () => ({
      open: (next: PaneState, _place?: Place | "apart", into = project) =>
        onStart(next, into),
      update: (next: Args) => {
        // Kept, so what was sent still shows should the Pane not land here.
        onArgs(next)
        const moved = { kind: pane.kind, args: next }
        if (KIND && !atStart(KIND, moved)) onStart(moved, project)
      },
      // It is no Pane yet: there is nothing to close.
      close: () => undefined,
    }),
    [pane.kind, project, onArgs, onStart]
  )
  const gate = gateOf(onHost, there === undefined ? undefined : runs, modules)
  if (!reach.engine || !("opens" in gate))
    return (
      <Offered modules={modules} onPick={(next) => onStart(next, project)} />
    )
  return (
    <section
      aria-label={gate.opens.title(pane.args)}
      data-start=""
      data-selected={focused}
      className={TILE}
    >
      <PaneMount
        kind={gate.opens}
        engine={reach.engine}
        project={project}
        pane={onHost}
        owner={owner}
        elsewhere={there !== undefined}
        focused={focused}
        handle={handle}
        run={run}
      />
    </section>
  )
}

/** The kinds of Pane that open here, as buttons, where no start does. */
function Offered({
  modules,
  onPick,
}: {
  modules: readonly string[]
  onPick: (pane: PaneState) => void
}) {
  return (
    <div className="flex flex-1 items-center justify-center">
      <Choices choices={choicesOf(KINDS, modules)} onPick={onPick} />
    </div>
  )
}
