import { type ReactNode, useContext } from "react"
import type { Engine, ProjectSummary } from "@banda/contract"
import { ScrollArea } from "@banda/ui/components/scroll-area"
import { DeleteDialog } from "./CardMenu"
import { Dismiss } from "./open"
import { PickList, useSidebarKeys } from "./PickList"
import { SectionView } from "./SectionView"
import type { Settings } from "../model/settings"
import { useCurrent, useOpenPanes } from "../sources"
import { useOrdered } from "./useOrdered"
import { type SidebarView, useSidebarView, ViewContext } from "./view"

/**
 * The list in sections, the new window's (ADR 0188; #2742, row 2): every
 * place under one another, Pinned, Your turn, Open, Working, the open
 * Panes, then Later and the Archive, each under a head that folds it, and
 * none drawn with nothing in it. It is the sidebar's list as its tabs
 * show it, the same cards, pick, keys and acts, from the one answer
 * (`sidebarOf`), with the Project Sign on the group or on each card. `look` is
 * `sidebar.toml` as the Window resolves it.
 * Which card is the open one it reads from Here (`useCurrent`); it is
 * handed no verb. In a narrow window its keys and rows use `Dismiss`
 * to close the list over the card.
 */
export function Sections({
  engine,
  projects,
  look: settings,
  kept,
  passing = false,
  children,
}: {
  engine: Engine
  projects: ProjectSummary[]
  look: Settings
  /** Its view, which its place keeps as the list comes and goes. */
  kept: SidebarView
  /** It is there while the pointer is: a tab asked for waits for the list
   * that stays. */
  passing?: boolean
  /** What its place stands over the list, which does not scroll. */
  children?: ReactNode
}) {
  const { view, state, scrollsIn } = useSidebarView(false, kept)
  const ordering = useOrdered(projects, settings, state, useOpenPanes())
  const isCurrent = useCurrent()
  const { aside, ...keys } = useSidebarKeys(
    ordering,
    view,
    isCurrent,
    useContext(Dismiss),
    passing
  )
  return (
    <ViewContext value={view}>
      <section
        ref={aside}
        onKeyDown={keys.onKeyDown}
        {...ordering.list}
        // The room above is for a ring, which `contain` would cut.
        className="-mt-1 flex min-h-0 flex-1 flex-col pt-1 [contain:layout_paint_style]"
      >
        <PickList picking={keys.picking}>
          {children}
          <ScrollArea ref={scrollsIn} stop={false} className="min-h-0 flex-1">
            {/* Keep the whole pick's ring clear of the viewport's fade. */}
            <div className="px-1.5 pb-2 [&_[role=option]]:scroll-my-(--scroll-fade)">
              <SectionView
                items={ordering.ordered.items}
                settings={settings}
                isCurrent={isCurrent}
                engine={engine}
                now={ordering.now}
              />
            </div>
          </ScrollArea>
        </PickList>
        <DeleteDialog />
      </section>
    </ViewContext>
  )
}
