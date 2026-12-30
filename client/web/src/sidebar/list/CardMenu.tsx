/**
 * A card's menu (ADR 0098, decision 14): one menu, by where its Thread
 * stands, which a right click on the card opens where the pointer is, and
 * Shift+F10 or the Menu key at the card picked (`openCardMenu`). Its rows
 * are the card's acts, by the same ways as its buttons and its keys, each
 * with the sidebar's key in force: Archive is told in its toast, whose
 * Undo takes it back, and Archive on a card that asks says why in a
 * toast, as S does. Delete…, in the Archive alone, asks first (`DeleteDialog`). What
 * a Thread's App does, it does by its item actions (ADR 0087, decision
 * 12), found by what each does.
 */
import {
  Fragment,
  type ReactElement,
  type RefObject,
  useContext,
  useEffect,
  useRef,
  useState,
} from "react"
import type { ProjectSummary } from "@banda/contract"
import type { OwnWindow } from "@banda/core"
import { ArcLeaving } from "@banda/ui/components/arc-leaving"
import { Button } from "@banda/ui/components/button"
import {
  ContextMenu,
  ContextMenuContent,
  ContextMenuTrigger,
  useAfterMenu,
} from "@banda/ui/components/context-menu"
import {
  AlertDialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@banda/ui/components/dialog"
import {
  DropdownMenuGroup,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuSeparator,
  DropdownMenuSub,
  DropdownMenuSubContent,
  DropdownMenuSubTrigger,
} from "@banda/ui/components/dropdown-menu"
import { MachineMark } from "@banda/ui/components/machine-icon"
import { ProjectSign } from "@banda/ui/components/project-sign"
import {
  type Machine,
  useEngineOf,
  useHere,
  useMachines,
  useRun,
  useRuns,
} from "@banda/core/react"
import { useKeyLabel } from "@banda/ui/hooks/use-key-of"
import { type Found, loses } from "@banda/ui/lib/arc-leaving"
import { projectLabel } from "@banda/ui/lib/projects"
import type { Listed } from "@banda/ui/pane"
import { atRest, may, mayChange, type Stand } from "@banda/ui/status"
import {
  AppWindowIcon,
  CircleDotIcon,
  CircleIcon,
  CircleSlashIcon,
  Columns2Icon,
  CopyIcon,
  FolderInputIcon,
  FolderOpenIcon,
  FolderPlusIcon,
  GitForkIcon,
  MessagesSquareIcon,
  LoaderIcon,
  type LucideIcon,
  PencilIcon,
  PinIcon,
  PinOffIcon,
  SquareArrowOutUpRightIcon,
  SquareIcon,
  TimerOffIcon,
  Trash2Icon,
} from "lucide-react"
import {
  ArcAsk,
  ArcItem,
  MenuRow,
  useArcOffer,
  useMenuProjects,
} from "../../titles/ThreadMenu"
import { itemKey, type Row } from "../model/rows"
import { ACT_LOOK } from "../cards/ThreadCard"
import { type Does, keyId } from "../model/keys"
import { useLeaves } from "../sources"
import { useOpen } from "./open"
import { inSections, useView, ViewContext, type ViewState } from "./view"
import { useActs, useDoing } from "./useActs"

/** A row of the card's menu, by what it does. */
export type Entry =
  | "open"
  | "beside"
  | "window"
  | "archive"
  | "close"
  | "unarchive"
  | "later"
  | "done"
  | "wake"
  | "stop-waiting"
  | "unread"
  | "read"
  | "stop"
  | "pin"
  | "unpin"
  | "rename"
  | "fork"
  | "side"
  | "move"
  | "make"
  | "arc"
  | "copy"
  | "folder"
  | "delete"

/**
 * The card's menu by where its Thread stands (ADR 0098, decision 14), in
 * groups a line apart: Open, Open beside, Side chat; Archive, Later…, Stop waiting
 * while it waits on something (#3323), Mark as unread or read; Pin or
 * Unpin, where the list has a section for it (`pins`); Rename…,
 * Fork, Move to Project; Copy as Markdown, Show folder. In the Archive, Unarchive in Archive's place, no Pin, and Delete… last; in
 * Later, Wake now, then Later… for another time; at work, Later…, Later —
 * when done and Stop. One that asks has no Mark as unread, as `U` leaves a
 * question until it is answered, and one at work or that asks does not
 * fork, which its host refuses then; it moves, once its turn ends (ADR
 * 0125). Move to Project needs another Project on this machine or another
 * (ADR 0116, decision 1). A closed Task must reopen first (#3425).
 * One in No Project (`scratch`)
 * has Make a Project from it… (ADR 0046), whatever it does. Under it,
 * Make this Arc…, where the menu offers it (`arc`, #2742, row 74). An
 * Arc's line in the Arcs' section has those that fit a chat kept there
 * (`TASKS`, #3924). One on
 * another machine (`far`) has what its host does, and nothing of this
 * machine's folders nor the title's field, which its card has not. Pure,
 * so plain tests cover it.
 */
export function entriesOf(
  stand: Stand,
  listed: Pick<
    Listed,
    | "can"
    | "manages"
    | "mark"
    | "seen"
    | "waitsOn"
    | "pinned"
    | "arc"
    | "archived"
  >,
  {
    moves,
    scratch,
    pins,
    arc,
    far,
    windows,
    outside = true,
  }: {
    moves: boolean
    scratch?: boolean
    pins?: boolean
    arc?: boolean
    far?: boolean
    /** Whether a Task opens in a window of its own in place of beside:
     * the new window, on the desktop (#4263). */
    windows?: OwnWindow
    /** Whether this device opens a folder in the system's app: a browser
     * tab does not (#4447). */
    outside?: boolean
  }
): Entry[][] {
  const unread: Entry[] =
    listed.mark === "asking" || listed.seen === undefined
      ? []
      : [listed.seen ? "unread" : "read"]
  // Stop waiting, after Later…, while it waits on something (#3323).
  const waits: Entry[] = listed.waitsOn?.length ? ["stop-waiting"] : []
  // Archive only where its engine says it may be: never
  // what asks or works.
  const archives: Entry[] = may(listed, "archive") ? ["archive"] : []
  // A held message from an untrusted Project can call on a closed Task.
  const closed = listed.archived === "closed"
  const active = !closed && stand !== "archived"
  const acts: Entry[] = closed
    ? []
    : stand === "archived"
      ? ["unarchive"]
      : stand === "later"
        ? ["wake", "later", ...waits]
        : stand === "working"
          ? ["later", "done", ...waits, "stop"]
          : [...archives, "later", ...waits, ...unread]
  const pin: Entry[] =
    pins && active && may(listed, "pin")
      ? [listed.pinned === undefined ? "pin" : "unpin"]
      : []
  const naming: Entry[] = [
    "rename",
    ...(atRest(listed) ? ["fork" as const] : []),
    ...(moves && !closed ? ["move" as const] : []),
    ...(scratch ? ["make" as const] : []),
    ...(arc ? ["arc" as const] : []),
  ]
  const groups: Entry[][] = [
    [
      "open",
      windows ? "window" : "beside",
      ...(active ? ["side" as const] : []),
    ],
    acts,
    active && may(listed, "close") ? ["close"] : [],
    pin,
    naming,
    ["copy", ...(outside ? ["folder" as const] : [])],
    stand === "archived" && may(listed, "delete") ? ["delete"] : [],
  ]
  const line = isLine(stand, listed, pins)
  const has = (entry: Entry) =>
    !(far && HERE.has(entry)) &&
    !(line && TASKS.has(entry)) &&
    (mayChange(listed) || READS.has(entry))
  return groups
    .map((group) => group.filter(has))
    .filter((group) => group.length > 0)
}

/** Whether it is a line of the Arcs' section, which the list with Pinned
 * (`pins`) has, and an archived Arc has left. */
const isLine = (stand: Stand, { arc }: Pick<Listed, "arc">, pins?: boolean) =>
  pins === true && arc !== undefined && stand !== "archived"

/** What an Arc's line has not (#3924): the section is its place, and what
 * makes a Task is not asked of an Arc here. */
const TASKS: ReadonlySet<Entry> = new Set(["pin", "unpin", "fork", "make"])

/** What changes nothing of the Task: all that one who only reads it has
 * (#4286). */
const READS: ReadonlySet<Entry> = new Set([
  "open",
  "beside",
  "window",
  "copy",
  "folder",
])

/** What only a Task of this machine has: what works on its folders, and
 * the title's field. */
const HERE: ReadonlySet<Entry> = new Set(["rename", "move", "make", "folder"])

/** Each row's words, icon and the sidebar's key that does it on the pick,
 * if one does. */
const LOOK: Readonly<
  Record<Exclude<Entry, "arc">, { title: string; icon: LucideIcon; key?: Does }>
> = {
  open: { title: "Open", icon: SquareArrowOutUpRightIcon, key: "open" },
  beside: { title: "Open beside", icon: Columns2Icon, key: "beside" },
  window: { title: "Open in a new window", icon: AppWindowIcon, key: "beside" },
  archive: { title: "Archive", icon: ACT_LOOK.archive.icon, key: "archive" },
  close: { title: "Close for everyone", icon: CircleSlashIcon },
  unarchive: {
    title: "Unarchive",
    icon: ACT_LOOK.unarchive.icon,
    key: "archive",
  },
  later: { title: "Later…", icon: ACT_LOOK.later.icon, key: "later" },
  done: { title: "Later — when done", icon: LoaderIcon },
  wake: { title: "Wake now", icon: ACT_LOOK.wake.icon },
  "stop-waiting": { title: "Stop waiting", icon: TimerOffIcon },
  unread: { title: "Mark as unread", icon: CircleDotIcon, key: "unread" },
  read: { title: "Mark as read", icon: CircleIcon, key: "unread" },
  stop: { title: "Stop", icon: SquareIcon },
  pin: { title: "Pin", icon: PinIcon, key: "pin" },
  unpin: { title: "Unpin", icon: PinOffIcon, key: "pin" },
  rename: { title: "Rename…", icon: PencilIcon, key: "rename" },
  fork: { title: "Fork", icon: GitForkIcon },
  side: { title: "Side chat", icon: MessagesSquareIcon },
  move: { title: "Move to Project", icon: FolderInputIcon },
  make: { title: "Make a Project from it…", icon: FolderPlusIcon },
  copy: { title: "Copy as Markdown", icon: CopyIcon },
  folder: { title: "Show folder", icon: FolderOpenIcon },
  delete: { title: "Delete…", icon: Trash2Icon, key: "delete" },
}

/** The Projects a Thread of `from` may move to: this machine's others,
 * neither another Thread's No Project nor one whose folder is gone. */
function movesTo(
  projects: readonly ProjectSummary[],
  from: string
): ProjectSummary[] {
  return projects.filter(
    (one) => one.id !== from && !one.scratch && !one.missing && !one.archived
  )
}

/** Another machine a Thread may move to (ADR 0116, decision 1): its name
 * and icon, whether it is away, and its Projects, none while it is. */
export type There = Pick<Machine, "host" | "named" | "projects"> & {
  away: boolean
}

/** The other machines the Window reaches, as "Move to Project" lists
 * them under this machine's Projects: each under its name, an away one
 * with no Projects. Pure, so a plain test covers it. */
export function machinesTo(machines: readonly Machine[] | undefined): There[] {
  return (machines ?? [])
    .filter((machine) => machine.host !== undefined)
    .map(({ host, named, state, projects }) => ({
      host,
      named,
      away: state === "away",
      projects: state === "away" ? [] : projects,
    }))
}

/**
 * The card `children` with its menu around it: a right click opens it
 * where the pointer is, and `openCardMenu` at the card.
 */
export function CardMenu({
  row,
  children,
}: {
  row: Row
  children: ReactElement
}) {
  const card = useRef<HTMLDivElement>(null)
  return (
    <ContextMenu>
      <ContextMenuTrigger ref={card}>{children}</ContextMenuTrigger>
      <ContextMenuContent
        aria-label={row.listed.arc ? "Arc menu" : "Task menu"}
        className="min-w-60"
      >
        <Entries row={row} card={card} />
      </ContextMenuContent>
    </ContextMenu>
  )
}

/** The menu's rows for `row`, worked out only while it is open; `card`
 * is where the Later picker opens. */
function Entries({
  row,
  card,
}: {
  row: Row
  card: RefObject<HTMLDivElement | null>
}) {
  const keyFor = useKeyLabel()
  const later = useAfterMenu()
  const open = useOpen()
  const run = useRun()
  const doing = useDoing()
  const actOn = useActs()
  // Delete… asks in the list's view, as the key Delete does.
  const view = useContext(ViewContext)
  const sections = useView(inSections)
  const projects = movesTo(useMenuProjects(), row.project.id)
  const there = machinesTo(useMachines())
  const { listed } = row
  const project = row.project.id
  // As the Person's last input in the list was: a right click, or a key.
  const on = () => ({ card: card.current ?? document.documentElement })
  // What each row does: a Pane opens, the card goes where the Person put
  // it, or its App does it.
  const runs: Record<Exclude<Entry, "move" | "arc">, () => void> = {
    open: () => open("pane.pick", { project, pane: listed.pane }),
    beside: () => open("pane.beside", { project, pane: listed.pane }),
    window: () => open("pane.pop-out", { project, pane: listed.pane }),
    archive: () => actOn(row, "archive", on()),
    close: () => actOn(row, "close", on()),
    unarchive: () => actOn(row, "unarchive", on()),
    // The picker takes the focus once the menu has gone.
    later: () => later(() => actOn(row, "later", on())),
    done: () => actOn(row, "later", { ...on(), done: true }),
    wake: () => actOn(row, "wake", on()),
    "stop-waiting": () => doing(row, "stop-waiting"),
    unread: () => actOn(row, "unread", on()),
    read: () => actOn(row, "unread", on()),
    stop: () => doing(row, "stop"),
    pin: () => doing(row, "pin", { pinned: true }),
    unpin: () => doing(row, "pin", { pinned: false }),
    // Its field takes the focus once the menu has gone.
    rename: () => later(() => doing(row, "rename", { from: "row" })),
    fork: () => doing(row, "fork"),
    side: () => doing(row, "side"),
    // Its dialog takes the focus once the menu has gone.
    make: () => later(() => doing(row, "make-project")),
    copy: () => doing(row, "copy"),
    folder: () => run("file.outside", { file: row.project.folder }),
    // The dialog takes the focus once the menu has gone.
    delete: () => later(() => view?.ask(row)),
  }
  const offer = useArcOffer(listed)
  const windows = useHere((here) => here.windows)
  const routes = useRuns()
  const [asking, setAsking] = useState(false)
  if (asking) return <ArcAsk project={project} listed={listed} />
  const line = isLine(row.stand, listed, sections)
  const groups = entriesOf(row.stand, listed, {
    moves: projects.length > 0 || there.length > 0,
    scratch: row.project.scratch,
    far: row.host !== undefined,
    // Pinned is a section of the list in sections alone.
    pins: sections,
    arc: offer !== undefined,
    windows,
    outside: routes("file.outside", { file: row.project.folder }).runs,
  })
  return groups.map((group, at) => (
    <Fragment key={group.join()}>
      {at > 0 && <DropdownMenuSeparator />}
      {group.map((entry) => {
        if (entry === "arc")
          return (
            offer && (
              <ArcItem
                key={entry}
                project={project}
                listed={listed}
                offer={offer}
                onAsk={() => setAsking(true)}
              />
            )
          )
        const look = LOOK[entry]
        const { icon: Icon, key } = look
        const title =
          entry === "window" ? `Open in a new ${windows}` : look.title
        if (entry === "move")
          return (
            <DropdownMenuSub key={entry}>
              <DropdownMenuSubTrigger>
                <Icon />
                {title}
              </DropdownMenuSubTrigger>
              <DropdownMenuSubContent className="max-w-72 min-w-48">
                {projects.map((to) => (
                  <DropdownMenuItem
                    key={to.id}
                    // An Arc's opens a dialog, as another machine's.
                    onClick={() =>
                      later(() => doing(row, "move", { to: to.id }))
                    }
                  >
                    <ProjectSign project={to} size={14} />
                    <span className="truncate">{projectLabel(to)}</span>
                  </DropdownMenuItem>
                ))}
                {/* Each other machine under its name (ADR 0116, decision
                    1): its Project opens Move Thread, which says first
                    what goes and what stays. */}
                {there.map((machine, at) => (
                  <DropdownMenuGroup key={machine.host}>
                    {(at > 0 || projects.length > 0) && (
                      <DropdownMenuSeparator />
                    )}
                    <DropdownMenuLabel className="flex items-center">
                      {machine.named && (
                        <MachineMark named={machine.named} form="full" />
                      )}
                      {machine.away && (
                        <span className="ml-auto pl-4">away</span>
                      )}
                    </DropdownMenuLabel>
                    {machine.projects.map((to) => (
                      <DropdownMenuItem
                        key={to.id}
                        // Its dialog takes the focus once the menu has gone.
                        onClick={() =>
                          later(() => doing(row, "move", { to: to.id }))
                        }
                      >
                        <ProjectSign project={to} size={14} />
                        <span className="truncate">{projectLabel(to)}</span>
                      </DropdownMenuItem>
                    ))}
                  </DropdownMenuGroup>
                ))}
              </DropdownMenuSubContent>
            </DropdownMenuSub>
          )
        return (
          <MenuRow
            key={entry}
            icon={Icon}
            title={title}
            // Of the list's keys an Arc's line hears the one that opens it.
            shortcut={
              key && (!line || key === "open") ? keyFor(keyId(key)) : undefined
            }
            danger={entry === "delete"}
            onClick={runs[entry]}
          />
        )
      })}
    </Fragment>
  ))
}

/**
 * Opens the menu of `card`, as Shift+F10 and the Menu key do on the card
 * picked: at the card, under its first line's start, as a right click
 * there would, so a menu opened from the keys stands by the card it is
 * of. A card with no menu, one being named or, in the list of tabs,
 * another machine's, opens none.
 */
export function openCardMenu(card: Element): void {
  const box = card.getBoundingClientRect()
  card.dispatchEvent(
    new MouseEvent("contextmenu", {
      bubbles: true,
      cancelable: true,
      button: 2,
      clientX: box.left + 8,
      clientY: box.bottom,
    })
  )
}

/** The card whose Thread Delete asks about. */
const deletingOf = (view: ViewState) => view.deleting

/**
 * Asks whether to delete the Thread of the card the list's view asks
 * about (ADR 0098, decision 14), the one picked by `Delete` or the one
 * whose menu's Delete… was chosen: "Delete “Title”?", Cancel the default.
 * Delete asks its App to, on its host. Closed, the focus goes back where
 * it was, the list.
 */
export function DeleteDialog() {
  const view = useContext(ViewContext)
  const row = useView(deletingOf)
  // Its words stay as it fades out.
  const [said, setSaid] = useState(row)
  if (row && row !== said) setSaid(row)
  return (
    <AlertDialog
      open={row !== undefined}
      onOpenChange={(open) => {
        if (!open) view?.ask(undefined)
      }}
    >
      <DialogContent showCloseButton={false}>
        {said && <DeleteAsk key={itemKey(said)} row={said} />}
      </DialogContent>
    </AlertDialog>
  )
}

/** What the dialog asks of `row`: an Arc that leads Tasks says what
 * becomes of them first, and to which Arc they go (ADR 0227, decision 8). */
function DeleteAsk({ row }: { row: Row }) {
  const view = useContext(ViewContext)
  const asks = useView(deletingOf) !== undefined
  const doing = useDoing()
  const { listed } = row
  const lost = useLost(row)
  const arc = useLeaves(row)
  const [to, setTo] = useState<Found>()
  const title = `Delete “${listed.title}”?`
  const words = arc
    ? deleteArcWords(listed, lost)
    : deleteWords(listed.copy, lost)
  // Cancel, Delete or Esc take the question away.
  const done = () => view?.ask(undefined)
  const act = (more?: object) => {
    done()
    if (asks) doing(row, "delete", { ...more, ...(to && { to: to.listed.id }) })
  }
  return (
    <>
      {arc && loses(arc.leaves) ? (
        <ArcLeaving
          title={title}
          leaves={arc.leaves}
          others={arc.others}
          to={to}
          onPick={setTo}
          // In the Archive it hears of no Project, so none is named; one put
          // there for its Person alone says how many.
          nameOf={() => undefined}
        >
          <p className="text-muted-foreground">{words}</p>
        </ArcLeaving>
      ) : (
        <DialogHeader>
          <DialogTitle>{title}</DialogTitle>
          <DialogDescription>{words}</DialogDescription>
        </DialogHeader>
      )}
      <DialogFooter>
        <Button type="button" variant="outline" autoFocus onClick={done}>
          Cancel
        </Button>
        {/* The button that loses nothing more keeps its place and its
            look as the count arrives; the one that loses the Copy's
            work comes after it, never under the pointer. */}
        <Button
          type="button"
          variant={lost.state === "work" ? "outline" : "destructive"}
          disabled={lost.state === "asking"}
          onClick={() => act()}
        >
          {lost.state === "work" ? "Delete, keep the copy" : "Delete"}
        </Button>
        {lost.state === "work" && (
          <Button
            type="button"
            variant="destructive"
            onClick={() => act({ lose: true })}
          >
            Delete both
          </Button>
        )}
      </DialogFooter>
    </>
  )
}

/** The dialog's sentences for an Arc: what it waits on goes, and what it
 * wrote in files stays. */
export function deleteArcWords(
  { copy, waitsOn = [] }: Pick<Listed, "copy" | "waitsOn">,
  lost: LostSaid
): string {
  const waits = waitsOn
    .filter(({ news }) => !news)
    .map(({ label }) => label)
    .join(", ")
  const stays = "Its goals and Memory stay as files."
  if (copy === undefined)
    return `Its messages go${waits && `, and what it waits on: ${waits}`}. ${stays} This can't be undone.`
  return `${waits && `What it waits on goes: ${waits}. `}${stays} ${deleteWords(copy, lost)}`
}

/** What its host says deleting a Thread would lose of its Copy: not asked,
 * as it has none; asked and not answered yet; nothing; work, in words; or
 * not known, as its host is away or could not count. */
export type LostSaid =
  | { state: "none" | "asking" | "nothing" | "unknown" }
  | { state: "work"; words: string }

/** The dialog's sentence, for a Thread in the Copy `copy`, or in none. */
export function deleteWords(copy: string | undefined, lost: LostSaid): string {
  if (copy === undefined) return "Its messages go. This can't be undone."
  switch (lost.state) {
    case "work":
      return `Its copy ${copy} has work that is nowhere else: ${lost.words}.`
    case "nothing":
      return "Its messages and its copy go. This can't be undone."
    case "asking":
      return `Its messages go. Looking at what its copy ${copy} holds…`
    default:
      // Not known: the engine keeps a Copy that has work.
      return `Its messages go, and its copy ${copy} too, unless it has work that is nowhere else. This can't be undone.`
  }
}

/**
 * What deleting `row`'s Thread would lose of its Copy (ADR 0145, decision
 * 5), as its host counts it (`projects.copy_lost`). Until it answers the
 * dialog waits; when it cannot, the dialog says the Copy stays if it has
 * work, as the engine keeps one unless told to lose it.
 */
function useLost(row: Row): LostSaid {
  const engineOf = useEngineOf()
  const [said, setSaid] = useState<{ of: Row; lost: LostSaid }>()
  const copy = row.listed.copy
  useEffect(() => {
    if (copy === undefined) return
    let current = true
    const say = (lost: LostSaid) => {
      if (current) setSaid({ of: row, lost })
    }
    const unknown = (error: unknown) => {
      console.warn("what a Task's Copy would lose is not known", error)
      say({ state: "unknown" })
    }
    const project = row.project.id
    try {
      engineOf(project, row.listed.pane)
        .call("projects.copy_lost", { project, name: copy })
        .then((counted) => {
          const words = lostWords(counted)
          say(words ? { state: "work", words } : { state: "nothing" })
        }, unknown)
    } catch (error) {
      // Its host is out of reach: the delete says so itself.
      unknown(error)
    }
    return () => {
      current = false
    }
  }, [row, copy, engineOf])
  if (copy === undefined) return { state: "none" }
  return said && said.of === row ? said.lost : { state: "asking" }
}

/** What `lost` counts, in words; none when it counts nothing. */
export function lostWords(lost: {
  changed: number
  commits: number
}): string | undefined {
  const files =
    lost.changed === 0
      ? undefined
      : `${lost.changed} ${lost.changed === 1 ? "file" : "files"} changed, not committed`
  const commits =
    lost.commits === 0
      ? undefined
      : lost.commits === 1
        ? "1 commit that is nowhere else"
        : `${lost.commits} commits that are nowhere else`
  return [files, commits].filter(Boolean).join(", and ") || undefined
}
