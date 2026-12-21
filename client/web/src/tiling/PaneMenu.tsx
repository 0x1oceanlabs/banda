import type { ComponentType } from "react"
import type { Args } from "@banda/ui/module"
import { useAfterMenu } from "@banda/ui/components/context-menu"
import {
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuShortcut,
} from "@banda/ui/components/dropdown-menu"
import {
  AppWindowIcon,
  Maximize2Icon,
  SquareArrowDownLeftIcon,
  XIcon,
} from "lucide-react"
import { useKeyLabel } from "@banda/ui/hooks/use-key-of"
import type { OwnWindow } from "@banda/core"

/** What the sidebar's Pane menu and the card's + offer for a Pane. */
export type Stand = {
  /** It is in a window of its own (ADR 0025, decision 9). */
  away: boolean
  /** What its Item's item actions offer here, as Later… or Wake now for
   * a Thread (ADR 0087, decision 12): each row, and what runs it. */
  items: readonly StandRow[]
  /** Of them, what opens beside it, which the card's + lists. */
  beside: readonly StandRow[]
}

/** A row of an item action the Pane menu offers, and its id and args. */
export type StandRow = {
  id: string
  title: string
  icon: ComponentType<{ className?: string }>
  args: Args
}

/** What the menu asks of the window. */
export type MenuFrame = {
  /** Runs an action by its id for this Pane, as its key would. */
  run: (action: string, args?: Args) => void
  /** What opens it in a window of its own, or brings it back, is: the
   * desktop's window, a browser's tab; none where a Pane cannot pop out. */
  popOut?: OwnWindow
}

/** The menu of a Pane in the sidebar. Zoom covers the list, so
 * a click here can only enter zoom (ADR 0188). */
export function PaneMenu({ stand, frame }: { stand: Stand; frame: MenuFrame }) {
  // A right click's menu gives the focus back first, then the row acts.
  const later = useAfterMenu()
  const run = (action: string, args?: Args) =>
    later(() => frame.run(action, args))
  const keyOf = useKeyLabel()
  return (
    <>
      <Row
        icon={Maximize2Icon}
        words="Zoom"
        keys={keyOf("pane.zoom")}
        act={() => run("pane.zoom")}
      />
      {frame.popOut && (
        <Row
          icon={stand.away ? SquareArrowDownLeftIcon : AppWindowIcon}
          words={
            stand.away ? "Back in its place" : `In its own ${frame.popOut}`
          }
          keys={keyOf("pane.pop-out")}
          act={() => run("pane.pop-out")}
        />
      )}
      {stand.items.length > 0 && <DropdownMenuSeparator />}
      {stand.items.map((item) => (
        <Row
          key={item.id}
          icon={item.icon}
          words={item.title}
          keys={keyOf(item.id)}
          act={() => run(item.id, item.args)}
        />
      ))}
      <DropdownMenuSeparator />
      <Row
        icon={XIcon}
        words="Close"
        keys={keyOf("pane.close")}
        act={() => run("pane.close")}
      />
    </>
  )
}

/** One row: its icon, its words, its key. */
function Row({
  icon: Icon,
  words,
  keys,
  act,
}: {
  icon: ComponentType<{ className?: string }>
  words: string
  keys?: string
  act: () => void
}) {
  return (
    <DropdownMenuItem onClick={act}>
      <Icon className="text-muted-foreground" />
      {words}
      {keys && <DropdownMenuShortcut>{keys}</DropdownMenuShortcut>}
    </DropdownMenuItem>
  )
}
