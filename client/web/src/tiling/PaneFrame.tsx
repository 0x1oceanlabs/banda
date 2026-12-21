import { Badge, badgeVariants } from "@banda/ui/components/badge"
import {
  memo,
  type ReactNode,
  useCallback,
  useContext,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  useSyncExternalStore,
} from "react"
import { ProjectAlone, ProjectName } from "@banda/ui/components/project-sign"
import type { ProjectId, ProjectSummary } from "@banda/contract"
import type { Named } from "@banda/contract/machines"
import { MachineIcon } from "@banda/ui/components/machine-icon"
import { seenNamed } from "@banda/ui/hooks/use-status"
import { Button } from "@banda/ui/components/button"
import { SURFACE } from "@banda/ui/components/surface"
import {
  Empty,
  EmptyContent,
  EmptyHeader,
  EmptyMedia,
  EmptyTitle,
} from "@banda/ui/components/empty"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuTrigger,
} from "@banda/ui/components/dropdown-menu"
import {
  HeaderSlot,
  PaneHeader,
  TileHeader,
} from "@banda/ui/components/pane-header"
import {
  type Label,
  onPage,
  type PaneProps,
  paneHost,
  type PaneState,
  type Place,
  within,
} from "@banda/ui/pane"
import { type OwnWindow, withHost } from "@banda/core"
import type { Args } from "@banda/ui/module"
import { holdTile, TileBox, TileContext } from "@banda/ui/lib/tile"
import {
  LayoutPanelLeftIcon,
  Minimize2Icon,
  SquareArrowDownLeftIcon,
  SquareArrowOutUpRightIcon,
} from "lucide-react"
import {
  hearLabels,
  kindOf,
  nameOf,
  sayLabel,
  showsOf,
  useLabel,
} from "../registry"
import {
  type KeptHosts,
  type Reach,
  reachWords,
  UNKNOWN,
  useMachineOf,
  usePaneOn,
  useReach,
  useWaitingFor,
} from "@banda/core/react"
import { sayComposer } from "../window/attach"
import { KeysHeldContext } from "./kept"
import { heightAt } from "./layout"
import type { Change, Plan } from "./arrange"
import { type Entry, focusEntry } from "./model"

import { type MenuFrame, PaneMenu, type Stand } from "./PaneMenu"
import { gateOf, PaneMount, usePaneHandles, useWelcome } from "./mount"
import { type PaneMenus, useKeptName } from "./kept"
import { PaneSlot } from "./PaneSlot"
import { useKeyLabel } from "@banda/ui/hooks/use-key-of"
import { PLAIN_TITLE, Title } from "../titles/Title"

/** What a framed Pane asks of the workspaces. */
export type Frame = {
  /** Done once the tile has the focus, where the window waits for it. */
  focus: (entry: string) => void | Promise<void>
  open: (
    project: ProjectId,
    pane: PaneState,
    from: string,
    place?: Place | "apart"
  ) => void
  update: (entry: string, pane: PaneState) => void
  /** The Pane said what it shows, or that it shows none: the engine
   * keeps it once it has stood, for every client to call the Pane by
   * (`naming.ts`); none where no arrangement holds the Pane, as the
   * drawer's. */
  name?: (entry: string) => void
  close: (entry: string) => void
  /** The header's ×, where a hand's close is not `close`: the new
   * window's card asks first before a program ends (`closing.ts`), and
   * a Pane that closes itself is not asked. Left out, `close`. */
  closeByHand?: (entry: string) => void
  /** Runs an action by its id, as a key would; with `from`, as a click in
   * that tile asks it, as a path clicked in a Thread (ADR 0134). */
  run: (action: string, args?: Args, from?: string) => void
  /** Sends the engine a change, as the mouse's sizing does; done once
   * it is drawn, or refused. */
  arrange: (plan: Plan) => Promise<void>
  /** Opens the Pane in a window of its own, or brings that window to the
   * front (ADR 0025, decision 9); none where a Pane cannot pop out. */
  popOut?: (entry: string) => void
  /** What `popOut` opens: the desktop's window, a browser's tab (#4610). */
  own?: OwnWindow
  /** Where a Pane stands on its workspace, for the Pane menu (ADR 0066);
   * none where Panes stand on no workspace, as the drawer's. */
  stand?: (entry: string) => Stand | undefined
}

/** Says an Agent opened the Pane and the Person has not looked at it. */
export function AgentMark({ className = "" }: { className?: string }) {
  return (
    <span
      role="status"
      title="An Agent opened this Pane"
      className={`size-2 shrink-0 rounded-full bg-attention ${className}`}
    >
      <span className="sr-only">Opened by an Agent</span>
    </span>
  )
}

/** By the title: a dot while the Pane's file has work not saved yet, and
 * a quiet "Saved" a moment after it is (ADR 0073, decision 8). */
function Edits({ edits }: { edits: Label["edits"] }) {
  if (edits === "unsaved")
    return (
      <span
        role="img"
        aria-label="Not saved yet"
        title="Not saved yet"
        className="size-1.5 shrink-0 rounded-full bg-foreground/70"
      />
    )
  if (edits === "saved")
    return (
      <span
        role="status"
        className="shrink-0 animate-in text-meta text-muted-foreground fade-in-0 motion-reduce:animate-none"
      >
        Saved
      </span>
    )
  return null
}

/** What a Tile hands its Pane to act on its place: the same functions for
 * as long as it stands for the same Pane (ADR 0088, decision 7). */
type Handle = Pick<
  PaneProps<PaneState["args"]>,
  "open" | "update" | "close" | "label" | "composer"
>

/** The handle of the Pane of kind `kind` at `entry` in `project`, a
 * Project of another host's when `host` names one (ADR 0081): what it
 * opens, and its own args, name no host, as the directory says which
 * machine has each Project (ADR 0106, decision 1), whatever host its args
 * were handed (`paneOn`, `KeptHosts.paneOn`), so the arrangement keeps
 * none, and a Project no machine lists yet is taken as that host's. What
 * is attached goes to the composer of the file's own Project, on whatever
 * machine it is (`attach.ts`). */
export function handleOf(
  frame: Frame,
  entry: string,
  project: ProjectId,
  kind: string,
  host: string | undefined,
  paneOn: KeptHosts["paneOn"]
): Handle {
  return {
    open: (pane, place, into = project) =>
      frame.open(into, paneOn(into, pane, host), entry, place),
    update: (args) => frame.update(entry, paneOn(project, { kind, args })),
    close: () => frame.close(entry),
    label: (label) => {
      if (sayLabel(entry, label)) frame.name?.(entry)
    },
    // Its composer, the same between draws, so the Pane says it once.
    composer: (take) => sayComposer(entry, project, take),
  }
}

/** A tile's own layout, with no surface: what the new window's card
 * draws its Panes in, on its one surface (ADR 0188). */
const FRAME =
  "group/tile relative flex min-h-0 flex-1 flex-col overflow-hidden [contain:layout_style] outline-none"

/** A tile's card, its focus frame and its states, as its `data-` say:
 * a Pane's, and the start an empty workspace shows (`Start`). */
export const TILE = `${FRAME} ${SURFACE} after:pointer-events-none after:absolute after:inset-0 after:bg-black after:opacity-(--tile-dim) data-alone:rounded-none data-alone:border-0 data-alone:shadow-none data-alone:outline-none data-away:border-dashed data-away:bg-transparent data-away:shadow-none data-marked:border-attention data-zoomed:fixed data-zoomed:inset-0 data-zoomed:z-10 data-zoomed:rounded-none data-zoomed:border-0 data-zoomed:shadow-none data-zoomed:outline-none data-[selected=true]:border-focus data-[selected=true]:outline-[length:calc(var(--tile-border)+var(--focus-ring))] data-[selected=true]:outline-offset-[calc(-1*var(--tile-border))] data-[selected=true]:outline-focus data-[selected=true]:outline-solid data-[selected=true]:[--tile-shadow:var(--focus-shadow)] data-[selected=true]:after:opacity-0`

const notHeld = () => false

/**
 * One tile: a header with the Pane's icon and title, and its Project when the
 * workspace mixes Projects, unless the Pane draws its own; under it, the Pane
 * itself. A Pane that shows an Item, as a Thread, has what its App shows of
 * it in the icon's place, as a Thread's Mark, and its Project before the
 * title (ADR 0031); what the Apps show there and after the Project is the
 * Slot `pane.header`'s (ADR 0062, decision 17). A Deck's bar of names sits
 * over its tile, outside it (`Tabs`). It is drawn again only as its own
 * props change, so a key that moves the focus draws the two tiles it moves
 * between (ADR 0088, decision 7).
 */
export const PaneFrame = memo(function PaneFrame({
  entry,
  modules,
  focused,
  selected = focused,
  marked,
  zoomed = false,
  height,
  item: listed = false,
  project,
  mixed,
  frame,
  actions,
  hidden = false,
  away = false,
  alone = false,
  noRoom = false,
  card,
  back,
}: {
  entry: Entry
  modules: readonly string[]
  focused: boolean
  /** Looks selected while the overview owns the keys. */
  selected?: boolean
  /** An Agent opened it, and the Person has not looked at it yet. */
  marked: boolean
  /** Over the whole window (`Alt+Shift+F`): its header says so, even a
   * Pane that draws its own, and takes it back. */
  zoomed?: boolean
  /** Its share of its column's height; left out, an even one. */
  height?: number
  /** It shows an Item, as its App lists what it shows: its header has the
   * Item's places for its Project and its title, which finds the Item. */
  item?: boolean
  /** The Project it is in; none while the list is read, which names none. */
  project: ProjectSummary | undefined
  /** The workspace mixes Projects, so each header names its Project. */
  mixed: boolean
  frame: Frame
  /** Buttons of its own in the header, beside the close button. */
  actions?: ReactNode
  /** Kept drawn, so the Pane keeps running, but not shown. */
  hidden?: boolean
  /** In a window of its own: its place keeps a stand-in that goes there. */
  away?: boolean
  /** It is that window's one Pane, drawn over the whole of it; the
   * frame's `popOut` brings it back. */
  alone?: boolean
  /** Nothing can be drawn beside it now, as in a narrow window or the
   * drawer: its Pane is told it is alone (`PaneProps.alone`). */
  noRoom?: boolean
  /** It is a part of the new window's card (ADR 0188), which is the one
   * surface: the tile draws no border, shadow, ring nor veil of its own,
   * so neither the border of one an Agent opened nor a stand-in's. How
   * its header is drawn there: its Agent's head (`lead`), the quiet line
   * of a tab's Pane (`tab`), or as a tile's, for a Pane alone (`whole`). */
  card?: "lead" | "tab" | "whole"
  /** The way back to the Task the card showed before, first in the head
   * of its lead (`next/Back.tsx`). */
  back?: ReactNode
}) {
  const keyFor = useKeyLabel()
  const kind = kindOf(entry.pane.kind)
  const element = useRef<HTMLElement>(null)
  const said = useLabel(entry.id)
  const named = useKeptName(entry.id, said === undefined)
  const { title, detail, edits, mark, Icon } = nameOf(entry.pane, said, named)
  // A Project of another host's is that host's engine's (ADR 0081): only
  // a kind that opens there does, on it; another says it is not there yet.
  // Its host is the one the directory says, its args' only as an
  // arrangement written before kept it; a Project no machine the Window
  // knows has shows why, and opens on none (ADR 0106, decision 1).
  const reach = useReach(entry.project, paneHost(entry.pane))
  // A Pane of a Project its machine just added is unknown until the list
  // that follows that machine says so (`useProjects`); one no machine has
  // stays unknown.
  const unknown = reach.host === null
  const there = reach.host ?? undefined
  // Why it cannot reach its machine, this one too (ADR 0124).
  const at = useMachineOf(entry.project, paneHost(entry.pane))
  const words = at && reachWords(at.key, at.shown, seenNamed)
  // Its host out of reach while the Pane shows: a pill under its header
  // says so, in a band of its own, so it covers none of the Pane (#955).
  // So where the Window has something to say of a machine it reaches, as
  // its update (ADR 0120, decision 7): the band is there for what the
  // Slot draws, and the Frame knows nothing of it.
  const pill = !away && reach.engine !== undefined
  // Another machine, by its name under its icon where its Pane cannot
  // show (ADR 0095, decision 7); its header names it in the Slot.
  const machine =
    there === undefined ? undefined : (reach.shown?.named ?? seenNamed(there))
  // The same function while the Window's hosts stay, so the handle does.
  const paneOn = usePaneOn()
  const handle = useMemo(
    () =>
      handleOf(frame, entry.id, entry.project, entry.pane.kind, there, paneOn),
    [frame, entry.id, entry.project, entry.pane.kind, there, paneOn]
  )
  const { closeByHand } = frame
  const close = useMemo(
    () => (closeByHand ? () => closeByHand(entry.id) : handle.close),
    [closeByHand, handle, entry.id]
  )
  const subject = showsOf(entry.pane)
  const { owner, onHost, runs } = useRunsFrom(entry, reach, frame.run)
  // What its own content runs, it asks by a click in it.
  const clicked = useCallback(
    (action: string, args?: Args) => frame.run(action, args, entry.id),
    [frame, entry.id]
  )
  const gate = gateOf(
    entry.pane,
    there === undefined ? undefined : runs,
    modules
  )
  // Where the Window has not heard its host, as after a restart while it
  // is away, a message waiting for it keeps what the header shows: its
  // Project, and that it shows an Item (ADR 0105, Q6). Not once heard: a
  // window that lists no Items, as a popped-out Pane's, keeps its header.
  const unheard =
    reach.shown?.state.state !== "live" && reach.shown?.asOf === undefined
  const kept = useWaitingFor(there, subject ?? null).find((wait) => wait.shows)
  const shows = unheard ? kept?.shows : undefined
  const item = listed || shows !== undefined
  const summary =
    project ??
    reach.shown?.projects.find((one) => one.id === entry.project) ??
    shows?.project
  // What the Slot in its header is given: the Pane alone. What fills it
  // finds the Item the Pane shows itself (#943).
  const slot = { project: entry.project, pane: entry.pane }
  // Its Tile, which the Tiling configures and its Pane reads (ADR 0088,
  // decision 4): the same for as long as it is drawn, so no Configure
  // draws it again.
  const [tile] = useState(() => new TileBox())
  useLayoutEffect(() => {
    const own = element.current
    return own ? holdTile(own, tile) : undefined
  }, [tile])

  // Focused, it takes the keys, and its Pane is told it has them; not
  // from a part the Person opened before any Pane had them, as Settings
  // just after a start, until it goes (#4563, #4838).
  const keys = useContext(KeysHeldContext)
  const held = useSyncExternalStore(
    keys.subscribe,
    () => keys.held(entry.id),
    notHeld
  )
  const takes = focused && !held
  // As it is drawn focused, not a frame later: a key pressed meanwhile
  // would go to the tile that had the focus.
  useLayoutEffect(() => {
    const own = element.current
    if (takes && own && !within(own, document.activeElement)) {
      own.focus({ preventScroll: true })
    }
  }, [takes])

  // A tile that has the focus already only hears its own echo.
  const take = useCallback(() => {
    if (!focused) frame.focus(entry.id)
  }, [focused, frame, entry.id])
  // A page it holds in the layer takes the keys as `onPage` says, with
  // nothing of the tile's own heard: by the focus as it is drawn, so no
  // click is taken for its echo.
  useLayoutEffect(
    () =>
      onPage((holder) => {
        if (element.current?.contains(holder)) take()
      }),
    [take]
  )
  // Banda's buttons at the header's end (ADR 0066): the Pane menu, or in a window
  // of its own, where nothing tiles, the way back.
  const popOut = frame.popOut
  const placed = !alone && frame.stand !== undefined
  const menu = useMemo(() => menuOf(frame, entry.id), [frame, entry.id])
  const header = useMemo(() => {
    const rows = placed && (
      <Rows entry={entry.id} frame={frame} menu={menu} zoomed={zoomed} />
    )
    const end = alone
      ? popOut && (
          <Button
            variant="ghost"
            size="icon-xs"
            aria-label="Back in its place"
            title="Back in its place in the workspace"
            className="shrink-0"
            onClick={() => popOut(entry.id)}
          >
            <SquareArrowDownLeftIcon />
          </Button>
        )
      : placed && (
          <DropdownMenu>
            <DropdownMenuTrigger
              render={
                <Button
                  variant="ghost"
                  size="icon-xs"
                  aria-label="Pane menu"
                  title="Pane menu, or a right click on the header"
                  className="shrink-0"
                />
              }
            >
              <LayoutPanelLeftIcon />
            </DropdownMenuTrigger>
            <DropdownMenuContent align="end" className="w-72">
              {rows}
            </DropdownMenuContent>
          </DropdownMenu>
        )
    return {
      // In whichever header the Pane has: the frame's, or its own.
      start: <PaneSlot project={entry.project} pane={entry.pane} at="start" />,
      actions: (
        <>
          {actions}
          {end}
        </>
      ),
      menu: rows || undefined,
      onWide: placed ? () => menu.run("column.maximize") : undefined,
      ...(card === "lead" || card === "tab" ? { form: card } : {}),
    }
  }, [
    actions,
    alone,
    card,
    placed,
    popOut,
    entry.id,
    entry.project,
    entry.pane,
    frame,
    menu,
    zoomed,
  ])
  return (
    <section
      ref={element}
      tabIndex={-1}
      aria-label={title}
      data-focused={focused}
      data-selected={selected}
      data-marked={marked || undefined}
      data-zoomed={zoomed || undefined}
      data-away={away || undefined}
      data-alone={alone || undefined}
      data-tile={entry.id}
      hidden={hidden}
      onPointerDownCapture={take}
      onFocusCapture={take}
      style={height === undefined ? undefined : { flex: heightAt(height) }}
      // Its layout is its own: what changes in it lays out nothing outside
      // it (ADR 0088, decision 8). Not its paint, as the focus frame and a
      // Deck's names sit outside it; nor its content's yet: contained, the
      // content would paint over the focus frame's round corners.
      className={card ? FRAME : TILE}
    >
      {/* On the border, where no page covers it. */}
      {/* A tab's Pane has it on its tab. */}
      {marked && card !== "tab" && (
        <AgentMark className="pointer-events-none absolute top-1.5 right-1.5 z-10" />
      )}
      <TileHeader value={header}>
        <HeaderSlot>
          {/* A stand-in draws the frame's header, as its Pane is not drawn. */}
          {(zoomed || away || kind?.header !== false) && (
            <PaneHeader
              title={title}
              // Its Mark stands in its icon's place while it says one, as
              // a terminal that calls (ADR 0161, decision 5): its App
              // draws it at the Slot's start.
              icon={item || mark ? undefined : Icon}
              onClose={close}
              className={kind?.header === "bare" ? "border-b-0" : undefined}
            >
              {card === "lead" && back}
              {item && (
                <>
                  {summary &&
                    (card === "lead" ? (
                      // The card's head names the Task: its Project is
                      // its sign alone (#2742, row 43).
                      <ProjectAlone project={summary} />
                    ) : (
                      <ProjectName
                        project={summary}
                        className="shrink-0 text-muted-foreground"
                      />
                    ))}
                  <PaneSlot {...slot} at="project" />
                </>
              )}
              {item && subject && reach.engine ? (
                <Title
                  project={entry.project}
                  thing={subject}
                  title={title}
                  focused={focused}
                />
              ) : (
                // A tab's Pane is named by its tab.
                card !== "tab" && <h2 className={PLAIN_TITLE}>{title}</h2>
              )}
              <Edits edits={edits} />
              {/* The detail takes what room the title leaves: a long
                  one, as a folder's path, gives way first. */}
              {detail && (
                <span className="max-w-fit min-w-0 flex-[1_1_0] truncate text-meta text-muted-foreground">
                  {detail}
                </span>
              )}
              {mixed && !item && summary && (
                <ProjectName
                  project={summary}
                  className={badgeVariants({ variant: "quiet" })}
                />
              )}
              {!item && <PaneSlot {...slot} at="project" />}
              {zoomed && (
                <Badge
                  variant="chip"
                  render={<button type="button" />}
                  title={keyFor("pane.zoom", "Back in its column")}
                  onClick={() => frame.run("pane.zoom")}
                >
                  <Minimize2Icon />
                  Zoomed
                </Badge>
              )}
              {/* How the Group's Thread stands, at its head's end in
                  the card: it takes the room the title leaves, so the
                  buttons stand right after it. */}
              {card === "lead" && (
                <span className="flex shrink-0 grow items-center justify-end gap-2 empty:hidden">
                  <PaneSlot {...slot} at="end" />
                </span>
              )}
            </PaneHeader>
          )}
          <div className="relative min-h-0 flex-1 has-[>[data-band]_[data-machine-pill]]:pt-8">
            {away ? (
              <Empty className="h-full">
                <EmptyHeader>
                  <EmptyMedia>
                    <SquareArrowOutUpRightIcon />
                  </EmptyMedia>
                  <EmptyTitle>In its own {frame.own}</EmptyTitle>
                </EmptyHeader>
                <EmptyContent>
                  <Button
                    variant="outline"
                    size="sm"
                    onClick={() => popOut?.(entry.id)}
                  >
                    Go to it
                  </Button>
                  {/* In the new window's card, the way back too (row 98):
                      it comes back where it stood, its window closed. */}
                  {card && (
                    <Button
                      variant="ghost"
                      size="sm"
                      onClick={() => menu.run("pane.pop-out")}
                    >
                      Back here
                    </Button>
                  )}
                </EmptyContent>
              </Empty>
            ) : unknown ? (
              <Elsewhere machine={undefined}>{UNKNOWN}</Elsewhere>
            ) : machine && !reach.shown ? (
              <Elsewhere machine={machine}>{words}</Elsewhere>
            ) : "why" in gate ? (
              <Elsewhere
                machine={machine}
                /* An App that machine's build lacks comes with its update,
                   which the Window offers in the Slot; a kind this window
                   opens on no other machine does not. */
                action={
                  machine &&
                  kind?.elsewhere && <PaneSlot {...slot} at="absent" />
                }
              >
                {gate.why}
              </Elsewhere>
            ) : !reach.engine ? (
              <Elsewhere machine={machine}>{words}</Elsewhere>
            ) : (
              <TileContext value={tile}>
                <Said entry={entry.id} />
                <PaneMount
                  kind={gate.opens}
                  engine={reach.engine}
                  project={entry.project}
                  pane={onHost}
                  id={entry.id}
                  owner={owner}
                  elsewhere={there !== undefined}
                  focused={takes}
                  // A card draws no veil (`FRAME`).
                  dimmed={!card && !selected}
                  alone={noRoom}
                  handle={handle}
                  run={clicked}
                />
              </TileContext>
            )}
            {/* Its host out of reach, it shows what it showed, and
                catches up once that host is back. What the pill says and
                does is the Window's, in the Slot: it knows the machines. */}
            {pill && (
              <div
                data-band=""
                className="pointer-events-none absolute inset-x-2 top-1 z-10 flex justify-center"
              >
                <PaneSlot {...slot} at="pill" />
              </div>
            )}
          </div>
        </HeaderSlot>
      </TileHeader>
    </section>
  )
})

/**
 * While a Pane is drawn here, what it says names it (`registry.tsx`);
 * once it is not, as one out in its own window or one whose machine is
 * out of reach, it says nothing here, and what the engine keeps of what
 * it said names it. In a layout effect, so it hears before the Pane's
 * first effect says, and is gone before its last one does: what a Pane
 * says as it goes forgets nothing the engine keeps.
 */
function Said({ entry }: { entry: string }) {
  useLayoutEffect(() => hearLabels(entry), [entry])
  return null
}

/** Why a Pane shows nothing here, under its host's icon: it is not there
 * yet, that host is not known yet, or it opens nowhere here. */
export function Elsewhere({
  machine,
  action,
  children,
}: {
  machine: Named | undefined
  /** What to do about it, under the words. */
  action?: ReactNode
  children: ReactNode
}) {
  return (
    <Empty className="h-full">
      <EmptyHeader>
        {machine && (
          <EmptyMedia>
            <MachineIcon icon={machine.icon} size={20} />
          </EmptyMedia>
        )}
        <EmptyTitle>{children}</EmptyTitle>
      </EmptyHeader>
      {action && <EmptyContent className="empty:hidden">{action}</EmptyContent>}
    </Empty>
  )
}

/**
 * What opens from the Pane `entry`, which its window reaches as `reach`:
 * the Frame asks it of the Pane itself, and a + beside it of what it
 * offers. `onHost` is the Pane with the host it is on in its args, as the
 * directory says: it reads that at once, as Here does, while the Thread
 * still asks. The arrangement never keeps it: what the Pane opens or
 * changes goes back without it (`handleOf`). Its owner is its Project, on
 * that host. What it runs goes through the one router from it, and whether
 * it shows on another machine is that machine's to say, by the Apps its
 * welcome lists, so who asks is drawn again as they change (ADR 0106,
 * law 3).
 */
export function useRunsFrom(
  { project, pane }: Entry,
  { host, engine }: Reach,
  run: Frame["run"]
) {
  const there = host ?? undefined
  const onHost = useMemo(() => withHost(pane, there), [pane, there])
  const owner = useMemo(() => ({ project, pane: onHost }), [project, onHost])
  const { runs } = usePaneHandles(owner, run, onHost)
  useWelcome(there === undefined ? undefined : engine)
  return { owner, onHost, runs }
}

/** What the Pane menu of `entry` asks: an action runs on the Pane, once
 * `focus` has given it the focus. */
export const menuOf = (
  frame: Frame,
  entry: string,
  focus = frame.focus
): MenuFrame => ({
  run: (action, args) =>
    void Promise.resolve(focus(entry)).then(() => frame.run(action, args)),
  popOut: frame.popOut && frame.own,
})

/**
 * The Pane menus where a list shows every workspace's Panes, as the
 * sidebar's rows (ADR 0143, decision 3): each the header's own rows, run
 * once its Pane has the focus, on whichever workspace it stands (`change`
 * takes the Strip there). Nothing is zoomed while a list shows, as a zoom
 * covers the window. In the new window (`card`) none that moves the Pane
 * where its card does not draw it (`PaneMenu`).
 */
export function useListedMenus(
  frame: Frame,
  change: (how: Change) => Promise<void>,
  card = false
): PaneMenus {
  return useCallback(
    (entry: string) => {
      const menu = menuOf(frame, entry, (id) =>
        change((w) => focusEntry(w, id))
      )
      return (
        <Rows
          entry={entry}
          frame={frame}
          menu={menu}
          zoomed={false}
          card={card}
        />
      )
    },
    [frame, change, card]
  )
}

/** The Pane menu's rows, with where the Pane stands as the menu opens. */
function Rows({
  entry,
  frame,
  menu,
  zoomed,
  card = false,
}: {
  entry: string
  frame: Frame
  menu: MenuFrame
  zoomed: boolean
  card?: boolean
}) {
  const stand = frame.stand?.(entry)
  return stand ? (
    <PaneMenu
      entry={entry}
      stand={stand}
      frame={menu}
      zoomed={zoomed}
      card={card}
    />
  ) : null
}
