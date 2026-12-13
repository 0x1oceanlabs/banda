/**
 * The sidebar docked at the Window's left, with the edge that sizes and
 * hides it; over the Strip where the window is narrow (`docked.ts`).
 */
import type { ComponentProps } from "react"
import { Edge } from "../sidebar"
import { List } from "../phone"
import type { useDocked } from "./docked"

export function DockedList({
  shown,
  docked,
  ...list
}: {
  /** Whether it shows now: hidden, or under a zoomed Pane, it does not. */
  shown: boolean
  docked: ReturnType<typeof useDocked>
} & Pick<
  ComponentProps<typeof List>,
  "engine" | "projects" | "strayed" | "isCurrent"
>) {
  const { narrow, hiding, hideOver } = docked
  if (!shown) return null
  return (
    <>
      <List
        {...list}
        over={narrow}
        onDismiss={narrow ? hideOver : undefined}
        hiding={hiding}
      />
      {!narrow && (
        <Edge
          width={docked.sidebarWidth}
          columnMin={docked.columnMin}
          onWidth={docked.setSidebarWidth}
          onHide={docked.hideSidebar}
          onHiding={docked.setHiding}
        />
      )}
    </>
  )
}
