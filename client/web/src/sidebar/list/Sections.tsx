import { type ReactNode, useContext, useMemo } from "react"
import type { Engine, ProjectSummary } from "@banda/contract"
import { ScrollArea } from "@banda/ui/components/scroll-area"
import { DeleteDialog } from "./CardMenu"
import { Dismiss } from "./open"
import { PickList, useSidebarKeys } from "./PickList"
import { ProjectRows } from "./ProjectMenu"
import { SectionView } from "./SectionView"
import { inArcs, type Item } from "../model/flat"
import type { Settings } from "../model/settings"
import { useCurrent, useOpenPanes } from "../sources"
import { useOrdered } from "./useOrdered"
import { type SidebarView, useSidebarView, ViewContext } from "./view"

/** No card strays from a workspace where none is seen. */
const NONE: ReadonlySet<string> = new Set()

/**
 * The list in sections, the new window's (ADR 0188; #2742, row 2): every
 * place under one another, Pinned, Your turn, Open, Working, the open
 * Panes, then Later and the Archive, each under a head that folds it, and
 * none drawn with nothing in it. The Arcs' folder stands over them as one
 * card of glass, which does not scroll with them (#2742, rows 31 and 77),
 * and the keys walk both as one list. It is the sidebar's list as its tabs
 * show it, the same cards, pick, keys and acts, from the one answer
 * (`sidebarOf`), with no tabs, no groups and no other machine's part: each
 * card ends with its Project's sign. `look` is `sidebar.toml` as the Window resolves it.
 * Which card is the open one it reads from Here (`useCurrent`); it is
 * handed no verb. Over the card, in a window too narrow for both, it
 * lets itself go as the list over the Strip does, by the `Dismiss` its
 * place gives, for its keys as for its rows.
 */
export function Sections({
  engine,
  projects,
  look,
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
  /** What its place stands between the Arcs' folder and the list. */
  children?: ReactNode
}) {
  // No groups: each card names its Project.
  const settings: Settings = useMemo(() => ({ ...look, group: "none" }), [look])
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
  const { items } = ordering.ordered
  const [arcs, rest] = useMemo(
    () => [items.filter(inArcs), items.filter((item) => !inArcs(item))],
    [items]
  )
  const part = (items: readonly Item[]) => (
    <SectionView
      items={items}
      settings={settings}
      named={false}
      isCurrent={isCurrent}
      strayed={NONE}
      engine={engine}
      now={ordering.now}
    />
  )
  return (
    <ViewContext value={view}>
      <section
        ref={aside}
        onKeyDown={keys.onKeyDown}
        // Over the Arcs as over the list, the order keeps still.
        {...ordering.list}
        // The room above is for a ring, which `contain` would cut.
        className="-mt-1 flex min-h-0 flex-1 flex-col pt-1 [contain:layout_paint_style]"
      >
        {/* A Project's menu archives its Threads by their rows. */}
        <ProjectRows value={ordering.ordered.rows}>
          <PickList picking={keys.picking}>
            {arcs.length > 0 && (
              <div
                data-arcs=""
                // No Tab stop of its own as it scrolls: the list is one.
                tabIndex={-1}
                // More Arcs than half the place holds scroll in their card.
                className="mx-1.5 max-h-1/2 shrink-0 overflow-y-auto rounded-card bg-linear-to-b from-foreground/9 to-foreground/4 p-1 inset-ring inset-ring-foreground/12"
              >
                {part(arcs)}
              </div>
            )}
            {children}
            <ScrollArea ref={scrollsIn} stop={false} className="min-h-0 flex-1">
              <div className="px-1.5 pb-2">{part(rest)}</div>
            </ScrollArea>
          </PickList>
          <DeleteDialog />
        </ProjectRows>
      </section>
    </ViewContext>
  )
}
