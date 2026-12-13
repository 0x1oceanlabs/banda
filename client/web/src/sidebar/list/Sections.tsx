import { useMemo } from "react"
import type { Engine, ProjectSummary } from "@banda/contract"
import { ScrollArea } from "@banda/ui/components/scroll-area"
import { DeleteDialog } from "./CardMenu"
import { PickList, useSidebarKeys } from "./PickList"
import { ProjectRows } from "./ProjectMenu"
import { SectionView } from "./SectionView"
import type { Settings } from "../model/settings"
import { useCurrent, useOpenPanes } from "../sources"
import { useOrdered } from "./useOrdered"
import { useSidebarView, ViewContext } from "./view"

/** No card strays from a workspace where none is seen. */
const NONE: ReadonlySet<string> = new Set()

/**
 * The list in sections, the new window's (ADR 0188; #2742, row 2): every
 * place under one another, Your turn, Open, Working, the open Panes, then
 * Later and the Archive, each under a head that folds it, and none drawn
 * with nothing in it. It is the sidebar's list as its tabs show it, the
 * same cards, pick, keys and acts, from the one answer (`sidebarOf`), with
 * no tabs, no groups and no other machine's part: each card ends with its
 * Project's sign. `look` is `sidebar.toml` as the Window resolves it; the
 * list in sections shows Open and Working whatever it says of the Inbox.
 * Which card is the open one it reads from Here (`useCurrent`); it is
 * handed no verb.
 */
export function Sections({
  engine,
  projects,
  look,
}: {
  engine: Engine
  projects: ProjectSummary[]
  look: Settings
}) {
  const settings: Settings = useMemo(
    () => ({
      ...look,
      group: "none",
      inbox: { ...look.inbox, open: true, working: true },
    }),
    [look]
  )
  const { view, state, scrollsIn } = useSidebarView(false, true)
  const sectioned = useMemo(() => ({ ...state, sections: true }), [state])
  const ordering = useOrdered(projects, settings, sectioned, useOpenPanes())
  const isCurrent = useCurrent()
  const { aside, ...keys } = useSidebarKeys(
    ordering,
    view,
    isCurrent,
    undefined
  )
  return (
    <ViewContext value={view}>
      <section
        aria-label="Tasks"
        ref={aside}
        onKeyDown={keys.onKeyDown}
        className="flex min-h-0 flex-1 flex-col [contain:layout_paint_style]"
      >
        {/* A Project's menu archives its Threads by their rows. */}
        <ProjectRows value={ordering.ordered.rows}>
          <ScrollArea
            ref={scrollsIn}
            stop={false}
            {...ordering.list}
            className="min-h-0 flex-1"
          >
            <div className="flex flex-col gap-1 px-1.5 pb-2">
              <PickList tab="inbox" picking={keys.picking}>
                <SectionView
                  items={ordering.ordered.items}
                  settings={settings}
                  named={false}
                  isCurrent={isCurrent}
                  strayed={NONE}
                  engine={engine}
                  now={ordering.now}
                />
              </PickList>
            </div>
          </ScrollArea>
          <DeleteDialog />
        </ProjectRows>
      </section>
    </ViewContext>
  )
}
