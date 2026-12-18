import { ArcOrb } from "@banda/ui/components/arc-orb"
import { BandaMark } from "@banda/ui/components/banda-mark"
import { Badge } from "@banda/ui/components/badge"
import { Button } from "@banda/ui/components/button"
import { FadeText } from "@banda/ui/components/fade-text"
import { cn } from "@banda/ui/lib/utils"
import { ChevronDownIcon, PlusIcon } from "lucide-react"
import { useContext } from "react"
import { rowLook } from "../cards/row"
import { type ArcCalls, type Block, sectionKey } from "../model/inbox"
import { useInFocus } from "../sources"
import { CardMenu } from "./CardMenu"
import { useOpen } from "./open"
import { useNameField } from "./ThreadRow"
import { pickProps } from "./usePick"
import { ViewContext } from "./view"

/** The fold of the Arcs' folder, in the list's view. */
const FOLD = sectionKey("arcs")

/**
 * An Arc's line in the Arcs' folder (ADR 0187, decision 6; #2742, rows
 * 78, 90 and 91): its orb, its name, the main Arc's bold, and how many
 * of its messages the Person has not seen. The number is its engine's,
 * the folded folder's the lists' sum, with a plus where that is at least
 * so many: the line counts nothing. An Arc whose machine is out of reach
 * is dim. A click, or Enter on the pick, opens it as a Task's card opens
 * its Task (`pane.pick`); a right click opens its menu, the cards' own
 * (`CardMenu`, #3924), whose Rename… opens the field in the line. The
 * folder's first line ends with the chevron that folds it, and every other
 * keeps its room, so the counts stand in one column. While the list hides
 * the Tasks it leads (`[arcs] tasks`, row 17), one that asks the Person
 * shows the loudest one's mark before the count, as a folded Project's
 * header does (#4106); a click on it opens that Task, as its card would.
 */
export function ArcRow({
  arc,
  stop,
  picked,
  current,
}: {
  arc: Extract<Block, { kind: "arc" }>
  /** Its key among the list's stops. */
  stop: string
  picked: boolean
  /** It is the Task in focus. */
  current: boolean
}) {
  const open = useOpen()
  const view = useContext(ViewContext)
  const { row, count, partial, folds, calls } = arc
  const { listed } = row
  const away = listed.away === true
  const said = count !== undefined || partial
  const field = useNameField(
    row,
    "-ml-1.5 h-6 min-w-0 flex-1 text-ui font-normal"
  )
  const stopProps = {
    ...pickProps(stop, picked),
    // A row a click goes to, for the pick's Enter (`isRow`).
    "data-arc": listed.id,
    "data-current": current || undefined,
    tabIndex: -1,
    // Heard after its name, which stays the Arc's.
    "aria-description": calls && callsSaid(calls),
    className: cn(
      "flex min-h-7 min-w-0 flex-1 items-center gap-2 rounded-control px-2 text-left text-ui outline-none",
      away && "text-muted-foreground",
      listed.arc?.main && "font-semibold"
    ),
  }
  // Named in place, it is no button: a field stands in none.
  const held = (
    <>
      <ArcOrb dim={away} />
      {field ?? (
        <FadeText tip={listed.title} className="min-w-0 flex-1">
          {listed.title}
        </FadeText>
      )}
      {calls && (
        <span data-arc-calls="" title={callsSaid(calls)} className="flex">
          <BandaMark
            variant="agent"
            state={calls.mark}
            playful={0}
            className="size-3.5"
          />
        </span>
      )}
      {said && (
        <Badge
          data-arc-count=""
          aria-label={`${count ?? 0}${partial ? " or more" : ""} unread`}
          className="h-4 min-w-4 bg-foreground/85 px-1 text-meta font-semibold text-background tabular-nums"
        >
          {count ?? 0}
          {partial && "+"}
        </Badge>
      )}
    </>
  )
  const look = rowLook({ current })
  const line = (
    <div
      data-row-fill={look["data-row-fill"]}
      className={cn(look.className, "group/arc flex items-center gap-1 pr-1")}
    >
      {field ? (
        <div {...stopProps}>{held}</div>
      ) : (
        <button
          type="button"
          {...stopProps}
          // The focus stays where it was: on the list, or in a Pane.
          onMouseDown={(event) => event.preventDefault()}
          onClick={(event) => {
            // On its calls' mark, the Task that asks; else the Arc.
            const { project, listed: to } =
              calls &&
              event.target instanceof Element &&
              event.target.closest("[data-arc-calls]")
                ? calls.first
                : row
            open("pane.pick", { project: project.id, pane: to.pane })
          }}
        >
          {held}
        </button>
      )}
      {folds === undefined ? (
        <span aria-hidden className="size-5 shrink-0" />
      ) : (
        <Button
          variant="ghost"
          size="icon-xs"
          tabIndex={-1}
          aria-expanded={!folds}
          aria-label="The Arcs under it"
          title="The Arcs under it"
          data-arc-fold=""
          className="size-5 shrink-0 text-muted-foreground"
          onMouseDown={(event) => event.preventDefault()}
          onClick={() => view?.toggle(FOLD)}
        >
          <ChevronDownIcon
            className={cn(
              "size-3.5 transition-[rotate] duration-150 ease-(--ease)",
              !folds && "rotate-180"
            )}
          />
        </Button>
      )}
    </div>
  )
  return field ? line : <CardMenu row={row}>{line}</CardMenu>
}

/** What an Arc's calls' mark says, in its tip and to a screen reader. */
const callsSaid = ({ count, first }: ArcCalls): string =>
  count === 1 ? `${first.listed.title} asks you` : `${count} Tasks ask you`

/**
 * "New Arc", the last line of the Arcs' folder (#2742, row 73): a click,
 * or Enter on the pick, asks for one by its verb, whose page the agents'
 * App opens. While one is a `draft` the line says so, and goes to it.
 * The `first` Arc's line is "Arc", with its orb, as the main Arc's line
 * will be once its first message made it (#3892).
 */
export function NewArcRow({
  draft = "",
  first = false,
  stop,
  picked,
}: {
  /** The Pane that holds the draft, by its id. */
  draft?: string
  first?: boolean
  /** Its key among the list's stops. */
  stop: string
  picked: boolean
}) {
  const open = useOpen()
  const current = useInFocus(draft)
  const look = rowLook({ current })
  return (
    <button
      type="button"
      {...pickProps(stop, picked)}
      data-new-arc={first ? "first" : ""}
      data-current={current || undefined}
      data-row-fill={look["data-row-fill"]}
      tabIndex={-1}
      className={cn(
        look.className,
        "flex w-full items-center gap-2 px-2 text-left text-ui outline-none",
        first ? "font-semibold" : "text-muted-foreground hover:text-foreground",
        current && "text-foreground"
      )}
      // The focus stays where it was: on the list, or in a Pane.
      onMouseDown={(event) => event.preventDefault()}
      onClick={() =>
        draft ? open("pane.pick", { entry: draft }) : open("new.arc@1")
      }
    >
      {first ? (
        <ArcOrb />
      ) : (
        <PlusIcon aria-hidden className="size-4 shrink-0" />
      )}
      <span className="min-w-0 flex-1 truncate">
        {first ? "Arc" : "New Arc"}
      </span>
      {draft && !first && <span className="text-meta">draft</span>}
    </button>
  )
}
