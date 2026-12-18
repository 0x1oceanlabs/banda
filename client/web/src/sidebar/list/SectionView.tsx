import { memo, type ReactElement, useContext, useMemo } from "react"
import type { Engine, ProjectId, ProjectSummary } from "@banda/contract"
import type { Machines } from "@banda/contract/sidebar"
import { CutTips } from "@banda/ui/components/fade-text"
import { Separator } from "@banda/ui/components/separator"
import { sameData, useThisNamed } from "@banda/core/react"
import { cn } from "@banda/ui/lib/utils"
import type { PaneState } from "@banda/ui/pane"
import { CheckIcon } from "lucide-react"
import { actsOf } from "../model/acts"
import { callWordOf } from "@banda/ui/lib/stand-words"
import { type CardView, LATER_BY_AGENT } from "../cards/model"
import { type CardAct, SignMenu } from "../cards/ThreadCard"
import { ChildArrow } from "../cards/parts"
import { EmptyPlace } from "./Empty"
import { closes, gapAbove, inBlock, type Item } from "../model/flat"
import { itemActionOf } from "../../window/items"
import { keyId } from "../model/keys"
import { blockKey } from "../model/panes"
import { rowKey } from "../model/rows"
import { EDGE } from "./MachineCard"
import { HerePart } from "./HostPart"
import { GroupHeader } from "./GroupHeader"
import { PaneRow } from "./PaneRow"
import { toPane } from "./PickList"
import { ProjectCard } from "../cards/ProjectCard"
import { ProjectMenu } from "./ProjectMenu"
import { ArcRow, NewArcRow } from "./ArcRow"
import { Dismiss } from "./open"
import { SectionHead } from "./SectionHead"
import type { Settings } from "../model/settings"
import { ThreadRow } from "./ThreadRow"
import { useActs, useArchiveAll } from "./useActs"
import { Expand, pickProps, pieceKey } from "./usePick"
import { inSections, pickedOf, useView, ViewContext } from "./view"
import { useKeyLabel } from "@banda/ui/hooks/use-key-of"

/** Your turn's head's key (`inbox.ts`). */
const TURN_HEAD = "turn:head"

/** A card's Project sign in its Project's menu, as the list hands it:
 * with its name it fills line 3's left; alone, in sections, it is a
 * line's end. */
const signMenu = (
  project: ProjectSummary,
  sign: ReactElement,
  alone?: boolean
) => (
  <ProjectMenu
    project={project}
    className={alone ? "flex shrink-0" : "flex min-w-0 flex-1"}
  >
    {sign}
  </ProjectMenu>
)

type CardItem = Extract<Item, { kind: "card" }>

type CardRowProps = {
  item: CardItem
  engine: Engine
  /** The Later clock the card's words read. */
  now: number
  view: CardView
  current: boolean
  picked: boolean
  strayed: boolean
  named: boolean
  machines: Machines
}

/** Whether a card is given what it was: its item is laid out anew at
 * each change of any list, and says the same while its Thread stands as
 * it stood, which the lists keep as it was (`keptLists`). */
function sameCard(was: CardRowProps, now: CardRowProps): boolean {
  return (Object.keys(was) as (keyof CardRowProps)[]).every((key) =>
    key === "item" ? sameData(was.item, now.item) : was[key] === now[key]
  )
}

/** The Sheet over the Panes, as the Top layer names its parts. */
const SHEET = '[data-top="sheet"]'

/**
 * One card of the list, with its acts, each naming the key in force that
 * does it on the pick: Z for Later, S for Archive and Unarchive; Wake,
 * its App's. It is drawn again only as what it shows changes, not at each
 * word of every Agent at work: fifty cards drawn at each were most of
 * what the window did while Agents wrote (#2448).
 */
const CardRow = memo(function CardRow({
  item,
  machines,
  ...placed
}: CardRowProps) {
  const keyFor = useKeyLabel()
  const actOn = useActs()
  const sidebar = useContext(ViewContext)
  const over = useContext(Dismiss) !== undefined
  const { row, child } = item.entry
  // A click on the open Task's card folds its Panes, and the next shows
  // them (#2742, row 8). From a Pane beside its Agent it goes to the
  // Agent first, as a click on any card does. Over the card, in a narrow
  // window, it only gives the card back, and under the Sheet it takes the
  // Sheet away. The second click of a double one, whose first may have
  // opened the Task, does nothing. The keys go on where they were.
  const key = blockKey(rowKey(row))
  const fold =
    placed.current && item.open?.folded !== undefined && !over
      ? (clicks: number) => {
          if (document.querySelector(SHEET)) return false
          if (clicks > 1) return true
          sidebar?.toggle(key)
          toPane()
          return true
        }
      : undefined
  const acts: CardAct[] = actsOf(row.stand, row.listed).map((act) => ({
    act,
    key: keyFor(
      act === "wake"
        ? (itemActionOf(row.listed, act)?.id ?? "")
        : keyId(act === "later" ? "later" : "archive")
    ),
    // Wake stands where the time says who put it off (ADR 0074).
    ...(act === "wake" && row.listed.later?.byAgent
      ? { note: LATER_BY_AGENT }
      : {}),
    run: (card) => actOn(row, act, { card }),
  }))
  return (
    <ThreadRow
      {...placed}
      row={row}
      place={item.stand}
      at={item.entry.at}
      machines={machines}
      {...(child ? { child } : {})}
      {...(item.panes ? { panes: item.panes } : {})}
      acts={acts}
      {...(item.open ? { block: { ...item.open, key, fold } } : {})}
    />
  )
}, sameCard)

/**
 * The tab in view (ADR 0098, decisions 3–6 and 24), as one flat list,
 * keyed, its heads and headers among its cards: Your turn under
 * its head, Open under a hairline, the Working shelf in grey with "+ N
 * more", which opens in place, each child at work under its parent with
 * ↳, past three "↳ + N more at work"; Later and the Archive by day; inbox
 * zero and an empty tab in words; and, grouped, each group under its
 * header, which folds it in the list's view. A card keeps its node from
 * one part to another, so its Mark plays its change as news. The list is drawn as it is: React
 * moves its rows by their keys, one that comes fades in, by CSS, and one
 * that goes is gone (decision 6).
 * Under the pointer, Your turn's head offers to archive every card there
 * that is done (decision 15). A Project that waits for the Person is a
 * card of its own first in Your turn, and this machine's Project's header
 * and sign have its menu (decision 16).
 */
export function SectionView({
  items,
  settings,
  named,
  isCurrent,
  strayed,
  engine,
  now,
}: {
  /** One machine's items of the list, as `sidebarOf` lays them out. */
  items: readonly Item[]
  settings: Settings
  /** A label above names their machine, as another machine's part. */
  named: boolean
  isCurrent: (project: ProjectId, pane: PaneState) => boolean
  /** The Threads that stand away from their Project's workspace (ADR
   * 0102, decision 6). */
  strayed: ReadonlySet<string>
  engine: Engine
  /** The Later clock the cards' words read. */
  now: number
}) {
  const sidebar = useContext(ViewContext)
  const picked = useView(pickedOf)
  const expand = useContext(Expand)
  // Its items are one machine's, whose stops' keys say it.
  const host = items[0]?.host
  // Grouped, a header names what each card then leaves out; each card
  // has as many lines as the Person picked.
  const sections = useView(inSections)
  const view = useMemo<CardView>(
    () => ({
      group: settings.group,
      lines: settings.bySection ? ("section" as const) : settings.card,
      sections,
    }),
    [settings.group, settings.card, settings.bySection, sections]
  )
  // Grouped by Project, this machine's groups stand under its own label,
  // as another's do, where the Person asked it named too (ADR 0095,
  // decision 4). The label names only this machine's cards: another's,
  // in the No Project group they share, still name theirs.
  const here = useThisNamed(settings.machines.thisToo)
  // The Panes' section is no machine's: no label names it.
  const label =
    !named && view.group === "project" && !items.every(closes)
      ? here
      : undefined
  const archiveAll = useArchiveAll()
  // Your turn's cards that are done, as drawn: not one that asks, failed
  // or woke.
  const done = items.flatMap((item) =>
    item.kind === "card" &&
    item.stand === "turn" &&
    callWordOf(item.entry.row.listed, now) === "Done"
      ? [item.entry.row]
      : []
  )
  const card = (item: CardItem) => {
    const { row } = item.entry
    return (
      <CardRow
        item={item}
        engine={engine}
        now={now}
        view={view}
        current={isCurrent(row.project.id, row.listed.pane)}
        picked={item.key === picked}
        strayed={strayed.has(row.listed.id)}
        named={named || (label !== undefined && row.host === undefined)}
        machines={settings.machines}
      />
    )
  }

  const piece = (item: Extract<Item, { kind: "piece" }>) => {
    const block = item.piece
    switch (block.kind) {
      case "head": {
        // Under the pointer, Your turn's head archives what is done there,
        // in one act; it has no key, and is hidden as the cards' acts are.
        const turn = block.key === TURN_HEAD && done.length > 0
        return (
          <div
            data-block={block.key}
            className="flex items-baseline gap-1 px-2 pt-2.5 pb-1 text-meta font-medium text-muted-foreground"
          >
            {block.label}
            {block.count !== undefined && (
              <span className="font-normal tabular-nums">· {block.count}</span>
            )}
            {turn && (
              <button
                type="button"
                aria-hidden
                tabIndex={-1}
                data-done-all=""
                className="ml-auto flex items-center gap-1 self-center rounded-small bg-foreground/7 px-1.5 text-meta font-normal text-muted-foreground outline-none hover:text-foreground"
                onMouseDown={(event) => event.preventDefault()}
                onClick={() => archiveAll(done)}
              >
                <CheckIcon className="size-3" />
                Archive {done.length} done
              </button>
            )}
          </div>
        )
      }
      case "divider":
        return <Separator className="mx-2 my-1.5 w-auto!" />
      case "arc": {
        const stop = pieceKey(host, item.key)
        const { row } = block
        return (
          <ArcRow
            arc={block}
            stop={stop}
            picked={stop === picked}
            current={isCurrent(row.project.id, row.listed.pane)}
          />
        )
      }
      case "new-arc": {
        const stop = pieceKey(host, item.key)
        return (
          <NewArcRow
            draft={block.draft}
            first={block.first}
            stop={stop}
            picked={stop === picked}
          />
        )
      }
      case "more": {
        // A stop of the pick, which → or Enter opens, as a click does: the
        // rest shows, or a parent's children past three, and its first card
        // is picked.
        const stop = pieceKey(host, item.key)
        const children = block.of === "children"
        return (
          <button
            type="button"
            {...pickProps(stop, stop === picked)}
            data-more=""
            data-unfold={children ? block.parent : undefined}
            tabIndex={-1}
            className={cn(
              "w-full rounded-control px-2 py-1 text-left text-meta text-muted-foreground/70 outline-none hover:text-foreground",
              children && "flex items-center gap-1.5"
            )}
            onMouseDown={(event) => event.preventDefault()}
            onClick={(event) => expand(event.currentTarget)}
          >
            {children ? (
              <>
                <ChildArrow className="w-2.5" />+ {block.count} more at work
              </>
            ) : block.of === "working" ? (
              `+ ${block.count} more`
            ) : block.of === "archive" ? (
              `All in the archive · ${block.count}`
            ) : (
              `Show ${block.count} older`
            )}
          </button>
        )
      }
      case "zero":
      case "empty":
        return <EmptyPlace place={block} />
      case "pane": {
        const stop = pieceKey(host, item.key)
        return (
          <PaneRow
            pane={block.pane}
            stop={stop}
            picked={stop === picked}
            under={block.under}
          />
        )
      }
      case "project": {
        const stop = pieceKey(host, item.key)
        return <ProjectCard call={block} stop={stop} picked={stop === picked} />
      }
      case "section": {
        const stop = pieceKey(host, item.key)
        return (
          <SectionHead section={block} stop={stop} picked={stop === picked} />
        )
      }
      case "group": {
        const { project } = block
        // A stop of the pick, which ← and → fold and unfold, and whose
        // menu Shift+F10 opens.
        const stop = pieceKey(host, item.key)
        const head = (
          <GroupHeader
            group={block}
            settings={settings}
            stop={stop}
            picked={stop === picked}
            onFold={() => sidebar?.toggle(block.key)}
          />
        )
        // Another machine's Project has no menu yet: each act would go to
        // this machine's engine.
        return project && block.host === undefined ? (
          <ProjectMenu project={project}>{head}</ProjectMenu>
        ) : (
          head
        )
      }
    }
  }

  const shown = (
    <div className="flex flex-col">
      {items.map((item, i) => {
        const gap = gapAbove(items[i - 1], item)
        // The scroller keeps what is read in place as rows come above
        // it, by a card, never by a head.
        const head =
          item.kind === "piece" &&
          (item.piece.kind === "head" ||
            item.piece.kind === "group" ||
            item.piece.kind === "section")
        return (
          <div
            key={item.key}
            data-key={item.key}
            data-place={item.place}
            data-open-task={inBlock(item) ? "" : undefined}
            style={gap > 0 ? { marginTop: gap } : undefined}
            // One that comes fades in; one that goes is gone.
            className={cn(
              "relative flow-root transition-opacity duration-(--dur) ease-(--ease) starting:opacity-0",
              head && "[overflow-anchor:none]",
              // The open Task and its Panes are one card, drawn by its
              // lines: each its part of the fill, the first and the last
              // its corners (#2742, row 8).
              inBlock(item) && [
                "bg-foreground/8",
                !inBlock(items[i - 1]) && "rounded-t-card",
                !inBlock(items[i + 1]) && "rounded-b-card",
              ]
            )}
          >
            {item.kind === "card" ? card(item) : piece(item)}
          </div>
        )
      })}
    </div>
  )
  return (
    // One tooltip shows any cut text whole, beside the sidebar; a card's
    // Project sign has the Project's menu.
    <CutTips edge={EDGE}>
      <SignMenu value={signMenu}>
        {label ? <HerePart named={label}>{shown}</HerePart> : shown}
      </SignMenu>
    </CutTips>
  )
}
