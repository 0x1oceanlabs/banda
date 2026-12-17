import { type ComponentProps, type ReactNode, useContext } from "react"
import type { Engine } from "@banda/contract"
import type { Machines } from "@banda/contract/sidebar"
import { HostsContext, useShownOf } from "@banda/core/react"
import { useHarnesses } from "@banda/ui/hooks/use-harnesses"
import { useNaming } from "@banda/ui/lib/naming"
import { TitleField } from "../../titles/Title"
import type { Row } from "../model/rows"
import { CardMenu } from "./CardMenu"
import { ThreadCard } from "../cards/ThreadCard"
import type { CardOf } from "../cards/model"
import { useCard } from "./useCard"
import { inSections, useView } from "./view"

/** Where a Thread's card is drawn, and how: what its card is made of but
 * its machine, which `useCard` reads, the sidebar's row, and how it is
 * drawn. */
type Placed = Omit<CardOf, "row" | "machine" | "away" | "stopped"> & {
  row: Row
} & Pick<
    ComponentProps<typeof ThreadCard>,
    "current" | "picked" | "acts" | "block"
  >

/** The field that names `row` in its place, as its menu's Rename… opens
 * it: a card's and an Arc's line's; none while it is not being named, nor
 * for another machine's. */
export function useNameField(row: Row, className: string): ReactNode {
  const project = row.project.id
  const naming = useNaming(project, row.listed.id, "row")
  if (!naming || row.host !== undefined) return undefined
  return (
    <TitleField
      project={project}
      listed={row.listed}
      naming={naming}
      className={className}
    />
  )
}

/**
 * A Thread's card, the same on every machine (ADR 0098, decision 18),
 * named as `[machines]` asks (`useCard`): another machine's dims where it
 * stands while the Window does not reach it, its time standing as of when
 * it was last heard (`ThreadCard`), and has its Harness's emblem from that
 * machine's engine. This machine's has its menu (`CardMenu`,
 * ADR 0098, decision 14), whose Rename… opens the field in the card
 * itself. Every card has its acts under the pointer (ADR 0098, decision
 * 10), which go to its host's engine. In the list in sections another
 * machine's has the menu too, with what its host does: a Task pinned
 * there is unpinned here (#3773).
 */
export function ThreadRow({
  engine,
  named,
  machines,
  acts,
  block,
  ...placed
}: Placed & {
  /** This machine's engine. */
  engine: Engine
  /** A label above names its machine. */
  named: boolean
  /** How the machines are named (`[machines]` in `sidebar.toml`). */
  machines: Machines
}) {
  const { row } = placed
  const mine = row.host === undefined
  const sections = useView(inSections)
  const field = useNameField(row, "-my-0.5 -ml-1.5 h-6 text-ui")
  const kept = useContext(HostsContext)
  // Its machine's engine is made anew as the Window reaches it again: the
  // card, drawn only as what it shows changes, is drawn then too.
  useShownOf(row.host)
  const harnesses = useHarnesses(
    row.host === undefined ? engine : kept.engine(row.host)
  )
  const card = useCard(placed, { named, machines })
  const drawn = (
    <ThreadCard
      card={card}
      row={row}
      current={placed.current}
      picked={placed.picked}
      acts={acts}
      block={block}
      harnesses={harnesses}
      field={field}
    />
  )
  if (field || (!mine && !sections)) return drawn
  return <CardMenu row={row}>{drawn}</CardMenu>
}
