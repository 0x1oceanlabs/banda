import { useMemo } from "react"
import type { ProjectId } from "@banda/contract"
import { useReach } from "@banda/core/react"
import type { Args } from "@banda/ui/module"
import type { PaneState, Place } from "@banda/ui/pane"
import { Choices, choicesOf, firstOf } from "../launcher"
import { KINDS } from "../registry"
import { gateOf, type Handle, PaneMount, usePaneHandles } from "./mount"
import { TILE } from "./PaneFrame"

/**
 * What an empty workspace shows (ADR 0143, decision 2): the first kind's
 * start, New Task's, with its "or open" row, as + and `Alt+N` open it. It
 * stands in no arrangement: the workspace stays empty to the engine and
 * every other device until the Person starts something. What the Pane
 * changes of its args, as its draft or its Project, its Strip keeps
 * (`args`, `onArgs`); once they show something (`PaneKind.shows`), as a
 * Task sent, or once it opens a Pane, that Pane opens on the workspace
 * (`onStart`), and this goes as the workspace has a Pane. Where that kind
 * does not open, as with its machine out of reach, the workspace offers
 * the kinds that do, as buttons.
 */
export function Start({
  project,
  args,
  modules,
  focused,
  run,
  onArgs,
  onStart,
}: {
  /** Where it starts: the workspace's Project, else the home one. */
  project: ProjectId
  /** Its Pane's args as it changed them; none for its kind's start. */
  args: Args | undefined
  modules: readonly string[]
  /** It is on the workspace on screen, which takes the keys. */
  focused: boolean
  run: (action: string, args?: Args) => void
  onArgs: (args: Args) => void
  onStart: (pane: PaneState, project: ProjectId) => void
}) {
  const kind = firstOf(KINDS)
  const reach = useReach(project, undefined)
  const there = reach.host ?? undefined
  const pane = useMemo<PaneState | undefined>(() => {
    const shown = args ?? kind?.start
    return kind && shown && { kind: kind.kind, args: shown }
  }, [kind, args])
  const owner = useMemo(
    () => ({ project, pane: pane ?? { kind: "", args: {} } }),
    [project, pane]
  )
  const { runs } = usePaneHandles(owner, run, pane)
  const handle = useMemo<Handle>(
    () => ({
      open: (next: PaneState, _place?: Place, into = project) =>
        onStart(next, into),
      update: (next: Args) => {
        // Kept, so what was sent still shows should the Pane not land here.
        onArgs(next)
        if (kind && (kind.shows?.(next) ?? null) !== null)
          onStart({ kind: kind.kind, args: next }, project)
      },
      // It is no Pane yet: there is nothing to close.
      close: () => undefined,
    }),
    [kind, project, onArgs, onStart]
  )
  const gate =
    pane && gateOf(pane, there === undefined ? undefined : runs, modules)
  if (!kind || !pane || !reach.engine || !gate || !("opens" in gate))
    return (
      <div className="flex flex-1 items-center justify-center">
        <Choices
          choices={choicesOf(KINDS, modules)}
          onPick={(next) => onStart(next, project)}
        />
      </div>
    )
  return (
    <section
      aria-label={kind.title(pane.args)}
      data-start=""
      data-selected={focused}
      className={TILE}
    >
      <PaneMount
        kind={gate.opens}
        engine={reach.engine}
        project={project}
        pane={pane}
        owner={owner}
        elsewhere={there !== undefined}
        focused={focused}
        handle={handle}
        run={run}
      />
    </section>
  )
}
