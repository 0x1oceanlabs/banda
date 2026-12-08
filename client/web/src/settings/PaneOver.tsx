/**
 * The Pane a section opened over the settings (`SectionProps.open`), in a
 * dialog: the terminal a sign-in runs in, in its Project on the machine
 * the section shows, mounted as every Pane is (ADR 0106, decision 1).
 */
import { useContext, useMemo } from "react"
import type { Engine, ProjectId } from "@banda/contract"
import { Dialog, DialogContent, DialogTitle } from "@banda/ui/components/dialog"
import type { PaneState } from "@banda/ui/pane"
import type { SectionProps } from "@banda/ui/settings"
import { PaneMount, RoutingContext, routingOnly } from "../tiling/mount"
import { kindOf } from "../registry"

/** A Pane a section shows over the settings, and its Project. */
export type Over = { pane: PaneState; project: ProjectId }

/** The one act of the window's that a Pane over the settings runs: a link
 * it prints opens in this device's browser, through the router as any
 * Pane's. */
const LINK_OPEN = "link.open"

/** The Pane over the settings; of the window's actions it runs only the
 * link's. */
export function PaneOver({
  over,
  engine,
  run,
  onShow,
}: {
  over: Over | undefined
  engine: Engine
  run: SectionProps["run"]
  onShow: (over: Over | undefined) => void
}) {
  const routing = useContext(RoutingContext)
  const only = useMemo(
    () => ({
      routing: routingOnly(routing, LINK_OPEN),
      run: (action: string, args?: Parameters<NonNullable<typeof run>>[1]) => {
        if (action === LINK_OPEN) run?.(action, args)
      },
    }),
    [routing, run]
  )
  // The same owner while the Project stays, so the Pane keeps the handles
  // it was given.
  const project = over?.project
  const owner = useMemo(
    () => (project === undefined ? undefined : { project }),
    [project]
  )
  const kind = over && kindOf(over.pane.kind)
  const close = () => onShow(undefined)
  return (
    <Dialog open={kind !== undefined} onOpenChange={(open) => !open && close()}>
      <DialogContent className="flex h-[70vh] flex-col sm:max-w-3xl">
        {over && kind && owner && (
          <>
            <DialogTitle>{kind.title(over.pane.args)}</DialogTitle>
            <div className="min-h-0 flex-1">
              <RoutingContext value={only.routing}>
                <PaneMount
                  kind={kind}
                  engine={engine}
                  project={over.project}
                  pane={over.pane}
                  owner={owner}
                  focused
                  handle={{
                    open: (pane) => onShow({ ...over, pane }),
                    update: (args) =>
                      onShow({ ...over, pane: { ...over.pane, args } }),
                    close,
                  }}
                  run={only.run}
                />
              </RoutingContext>
            </div>
          </>
        )}
      </DialogContent>
    </Dialog>
  )
}
