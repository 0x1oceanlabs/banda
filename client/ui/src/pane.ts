/**
 * The Pane contract. A Pane is one tile of a workspace: the window places,
 * sizes and focuses it; the Pane shows one thing of one Project and reaches
 * the engine only through the API (docs/architecture.md, "Modules").
 *
 * A module offers its Panes as {@link PaneKind}s, and the window's registry
 * lists them. A Pane's `args` are its own small state; the window keeps
 * them with its workspaces, so a Pane comes back as it was.
 */
import type { ComponentType, ReactNode } from "react"
import type { LucideIcon } from "lucide-react"
import type { Engine, JsonValue, PersonId, ProjectId } from "@banda/contract"
import type { Inbox } from "@banda/contract/calls"
import type {
  ChangedLines,
  Doing,
  Shows,
  Stands,
  TaskCan,
  Woke,
} from "@banda/contract/agents"
import type { Pull } from "@banda/contract/pulls"
import {
  type PaneDevice,
  paneHost,
  type PaneState,
  type Place,
  type ProjectFile,
} from "@banda/core"
import type { MarkState } from "./components/banda-mark"
import type { Chip, WidgetMachine } from "./module"
import type { Chime } from "./sound/families"

/**
 * Marks where a program reads the keys, as in a terminal. Banda's Alt keys
 * still work there; everything else is the program's, and the window
 * hands it a key Banda takes when Ctrl is added: Ctrl+Alt+W reaches the
 * program as Alt+W. Spread it on the element: `<div {...PROGRAM_KEYS} />`.
 */
export const PROGRAM_KEYS = { "data-keys": "program" } as const

/** Where a program reads the keys, as a selector. */
export const IN_PROGRAM = "[data-keys=program]"

/**
 * The window keeps one element with this attribute over its workspaces. It
 * never moves, so what a Pane puts there is never drawn again: a browser's
 * page lives there and follows its Pane's slot (ADR 0013, decision 1).
 */
export const PANE_LAYER = "data-pane-layer"

/** The window's layer over its workspaces; none outside the window. */
export function paneLayer(): HTMLElement | null {
  return document.querySelector<HTMLElement>(`[${PANE_LAYER}]`)
}

/**
 * Ties what a Pane draws in the layer to its place in the tile: the place
 * carries `HOLDS`, the thing in the layer `HELD_BY`, both with one ID.
 * The window then counts the focus there as the tile's. The look's CSS
 * (styles/globals.css) names both: a tile that holds leaves its background
 * clear, and the thing held takes the tile's opacity on glass.
 */
export const HOLDS = "data-holds"
export const HELD_BY = "data-held-by"

/** The place in a tile that holds `element`, when it is in the layer. */
export function holderOf(element: Element | null): Element | null {
  const id = element?.closest(`[${HELD_BY}]`)?.getAttribute(HELD_BY)
  return id == null
    ? null
    : document.querySelector(`[${HOLDS}="${CSS.escape(id)}"]`)
}

/** Calls `take` with the place that holds a page in the layer as the page
 * takes the keys. It takes them as an iframe does, with no focus event of
 * its own: the focus leaves for it, or the window blurs as it takes it.
 * Returns what stops it. */
export function onPage(take: (holder: Element) => void): () => void {
  const reach = (element: Element | null) => {
    const holder = holderOf(element)
    if (holder) take(holder)
  }
  const onLeave = (event: FocusEvent) =>
    reach(event.relatedTarget instanceof Element ? event.relatedTarget : null)
  const onBlur = () => reach(document.activeElement)
  document.addEventListener("focusout", onLeave, true)
  window.addEventListener("blur", onBlur)
  return () => {
    document.removeEventListener("focusout", onLeave, true)
    window.removeEventListener("blur", onBlur)
  }
}

/** The tile of the Pane in front, which the window marks `data-focused`.
 * Each workspace keeps a tile focused: the one live, not `inert`, as a
 * workspace out of view is, is the one the focus can go to. The Drawer
 * has a tile in front of its own. */
export function tileInFront(root: ParentNode = document): HTMLElement | null {
  const tiles = root.querySelectorAll<HTMLElement>(
    "[data-tile][data-focused=true]"
  )
  return [...tiles].find((tile) => !tile.closest("[inert]")) ?? null
}

/** The focused Pane's tile; while the Sheet shows, the Sheet, which has
 * the keys (ADR 0102, decision 5). */
export function focusedTile(): HTMLElement | null {
  return document.querySelector<HTMLElement>("[data-sheet]") ?? tileInFront()
}

/** Whether `element` is in `tile`, or in the layer and held by it. */
export function within(tile: Element, element: Element | null): boolean {
  return (
    element != null &&
    (tile.contains(element) || tile.contains(holderOf(element)))
  )
}

/** Whether the keys wait for `element`, a part of a Pane: they are in it,
 * on its tile itself, as the window gives them to the Pane in front, or
 * nowhere. A part drawn or shown late takes them only then: a question
 * over the Pane, or a field of its own tile, may have them by now. */
export function keysWait(element: Element): boolean {
  const at = document.activeElement
  return (
    at === null ||
    at === document.body ||
    at === element.closest("[data-tile]") ||
    element.contains(at)
  )
}

/** What one tile shows, the host an arrangement written before named for
 * a Pane, and where a Pane opens: the core's (ADR 0089), named here too
 * for the modules that take them from here, until L3 splits this
 * package. No App writes a Pane's host: the directory says which machine
 * has each Project (ADR 0106, decision 1). */
export { paneHost, type PaneState, type Place }

/** Whether something runs from a Pane, as the router answers it (ADR
 * 0106, law 6): it does, or why not, in the Person's words, "Not on arc
 * yet". */
export type Runs = { runs: true } | { runs: false; why: string }

/**
 * What a Pane draws. A part of it that keeps its own Esc, as a list of
 * suggestions, stops the press there: what holds the Pane, as the drawer,
 * takes an Esc that comes out of it as its own, and a text field's always
 * has its default prevented.
 */
/** What a Pane hands the place that writes its messages (`PaneProps.writes`):
 * words to send or change, or a quote to answer. */
export type Written = { text: string; quote?: true }

/** What became of what the place wrote, as the Pane sent it: sent, or
 * why not, in words for a Person, which the place says. */
export type Sent = { sent: true } | { unsent: string }

/** What the place says of a message that did not go, where nothing said
 * more. */
export const NOT_SENT = { unsent: "Your message was not sent." } as const

/** The place that writes a Pane's messages (`PaneProps.writes`), both
 * ways: what the Pane hands it, and the Pane's own send it takes. */
export type WritesThere = {
  /** The place can show a tab over this Pane. The Pane behind a tab
   * stays mounted for an open form but leaves the box to the front. */
  tabs?: "front" | "behind"
  /** What the Pane would put in its composer: words put back, a quote. */
  put: (written: Written) => void
  /** Takes the Pane's send, which sends what the place wrote as the
   * Pane's composer would; it answers the call that lets it go. */
  takes: (send: (text: string) => Promise<Sent>) => () => void
  /** Whether a Question stands open in the Pane, whose form is the
   * Pane's: the place gives it its box's room meanwhile (#4513). */
  asking: (open: boolean) => void
}

/** What a Pane says it shows now (`PaneProps.label`). */
export type Label = {
  title: string
  detail: string | null
  /** Its file has work not saved yet, a dot by the title; or was saved a
   * moment ago, a quiet "Saved" (ADR 0073, decision 8). */
  edits?: "unsaved" | "saved"
  /** Its Mark, in its kind's icon's place in its header and where it is
   * listed, while it calls its Person or says it works, as a terminal
   * (ADR 0161, decision 5). A list draws it; in its header the frame
   * only leaves the icon out, and its App draws it at the start of the
   * Slot `pane.header`, as Threads does a Thread's. */
  mark?: MarkState
  /** A moment, in ms since the epoch, whose time ago stands on its row's
   * right: when it called, in its Mark's colour; else since when what it
   * runs has run, quiet and still. */
  since?: number
  /** How far it says it is, 0 to 100: a number on its row's right, in
   * the time's place. */
  progress?: number
  /** What it says of that, in a few words: its row's tooltip. */
  says?: string
  /** What closing the Pane ends, in a word or two, as the program that
   * runs in a terminal: "pnpm dev". The new window asks the Person once
   * before their hand closes it (#2742, row 56). It is a courtesy to the
   * hand and no right: an Agent's close and the CLI's are not asked, and
   * the engine checks nothing for it. */
  ends?: string
}

export type PaneProps<A> = {
  engine: Engine
  /** Other sessions for an across-machines Sheet in its combined view.
   * In the view of one machine only its own engine is given (ADR 0213). */
  machines?: readonly WidgetMachine[]
  project: ProjectId
  args: A
  /** This Pane's ID, as `workspaces.list` names it: a terminal tells what
   * runs in it, so `banda` opens a Pane from there (ADR 0134, decision 4).
   * None where no workspace holds it, as Quick Look or a dialog of the
   * settings. */
  id?: string
  /** Whether this tile has the focus: keys go to it. */
  focused: boolean
  /** Its tile darkens it, as `dim-inactive` says: what it draws in the
   * layer, over the tile's own veil, it darkens as much. */
  dimmed?: boolean
  /**
   * Opens a Pane of this Pane's Project, or of `project` when it is given; a
   * Pane already shown only gets the focus, unless it opens `instead` of
   * the opener. `apart`, it comes in sight beside this one, in the other tile
   * of the new window's side panel, which splits for it, and takes no
   * focus, as the file Files' Follow goes to (#4635); one of
   * its kind there shows it instead, and elsewhere nothing opens.
   */
  open: (pane: PaneState, place?: Place | "apart", project?: ProjectId) => void
  /** Keeps new args for this Pane. */
  update: (args: A) => void
  /** Closes this Pane, as one that finished its job does. */
  close: () => void
  /**
   * Says what the Pane shows now, for its header, tabs and the overview,
   * over its kind's title and detail; `null` takes them back. Drawn at
   * once, and kept by the engine beside the Pane's kind and args once it
   * has stood a moment, for every client to call the Pane by (ADR 0143,
   * decision 5): a terminal's title changes as often as what runs in it.
   * None where nothing names the Pane, as in a dialog of the settings.
   */
  label?: (label: Label | null) => void
  /** Runs an action by its id, as `WindowApi.run` does: "Add Project" from
   * a Project picker. None where no window runs actions, as in a test of a
   * part; a dialog of the settings runs only what it says it does. */
  run?: (action: string, args?: { [key: string]: JsonValue }) => void
  /**
   * Whether an action runs from this Pane, as `run` would run it with
   * `args`, or a Pane opens from it: the router asks whether the act's
   * App is on the owner's machine and its values can go there (ADR 0106,
   * law 6). A Pane asks what can run, never where it is. None where no
   * window routes, as in a dialog of the settings: then everything does.
   */
  runs?: (what: string | PaneState, args?: { [key: string]: JsonValue }) => Runs
  /** The device the Person is at (ADR 0106, law 1): what it can do, and
   * whether a file is one of this computer's. None where no window gives
   * it. */
  device?: PaneDevice
  /** The file at `path`, stamped with this Pane's Project (ADR 0106, law
   * 2): what a file crosses a boundary as, to a drag, the clipboard, the
   * Message box. None where no window gives it. */
  file?: (path: string) => ProjectFile
  /**
   * Says the Pane has a composer, and how it takes what an App puts in a
   * message (`WindowApi.attach`); `null` takes it back. A Thread says so.
   * `project`, whose files it takes where that is not the Pane's own: a new
   * Task's in No Project, once it has its folder (`PaneKind.folder`). None
   * where nothing attaches, as in a dialog of the settings.
   */
  composer?: (
    take: ((chips: readonly Chip[]) => void) | null,
    project?: ProjectId
  ) => void
  /**
   * It is drawn in the tile that floats over the desk (`WindowApi.peek`),
   * in no workspace: the focus stays where it was, and the tile opens it
   * as a Pane of its own. Quick Look is `files.file` drawn so (ADR 0073,
   * decision 7).
   */
  peek?: boolean
  /**
   * Nothing can be drawn beside this Pane now, so what it would open beside
   * itself, it shows over itself (ADR 0103, decision 21): a narrow window,
   * which hides the sidebar, the drawer, and Quick Look. A Thread shows its
   * sub-agent as a screen on top. None, or false, where a Pane can open
   * beside it.
   */
  alone?: boolean
  /**
   * The place that shows this Pane writes the messages, as the phone's
   * frame does (ADR 0202, decision 2): the Pane draws no field of its own
   * to write in, so nothing of it takes the focus, and what it would put
   * in one, as a message rewound or a quote, it hands here, and it hands
   * the place its send. None where the Pane writes its own.
   */
  writes?: WritesThere
  /**
   * What the Window offers in this Pane's place while it shows its kind's
   * start and is the Pane a new tile opens as (ADR 0143, decision 2): the
   * other Panes a tile can become, under "or open". A start screen draws
   * it as it is; picking one puts that Pane in this one's place. None once
   * the Pane shows a thing, and none for any other kind.
   */
  instead?: ReactNode
}

/** What a Pane may be a draft of that the first run looks for: an Arc. */
export type Draft = "arc"

export type PaneKind<A extends { [key: string]: JsonValue }> = {
  /** Unique, with its module's id first: `agents.task`. The window
   * hides it while the engine does not run that module (`Module`). */
  kind: string
  /** What a Pane of this kind is called, in a word, whatever it shows:
   * "Terminal". Settings names a rule of its kind by it. */
  name: string
  /** The words in its header. */
  title: (args: A) => string
  /** Quieter words after the title in its header, as a terminal's folder. */
  detail?: (args: A) => string | null
  /** One of lucide's icons: the window's tests copy its name into its
   * App's `window.json`, so `banda modules` gives it to a client that is
   * not the page (ADR 0143, decision 5). */
  icon: LucideIcon
  /** The icon of one with these args where it is not its kind's, as New's
   * plus till its Task starts (ADR 0231). */
  iconOf?: (args: A) => LucideIcon | undefined
  /** When set, a Person can open the Pane from the menu with these args. */
  start?: A
  /** A list that sits beside other Panes: its new column opens at the
   * narrowest of the Tiling's widths, a third of the screen unless
   * `tiling.toml` says other steps, where no rule of its kind says a
   * width (ADR 0127, decision 4). The engine gives it, to every caller,
   * and reads the flag from its App's `window.json`. */
  narrow?: boolean
  /** Its close ends what it shows, as a terminal's ends its program: a
   * closed Pane of it is not kept to come back (`workspaces.reopen`). A
   * kind that says nothing comes back with the args it had. The engine
   * reads the flag from its App's `window.json`. */
  gone?: true
  /** Whether it opens last on its Project's workspace, as an Agent's Thread
   * does in the row (ADR 0065, decision 9): the Tiling asks it only
   * there, by the Flow of its own file, and a rule of the kind in
   * `tiling.toml` may say otherwise (ADR 0127, decision 4). */
  home?: () => boolean
  /** Whether it opens as a Group of its own when no Group takes it in, as
   * an Agent's Thread does, so the Panes its Agent opens join a Group
   * already there (ADR 0065, decision 7). The engine reads it too, from its
   * App's `window.json`. */
  grouped?: true
  /** It opens for a Project of another host of `hosts.toml` too, on that
   * host's engine, which it reaches only through the API, as a Thread
   * does (ADR 0081, decision 4). Another kind there says it is not on
   * that host yet: it would reach this machine's files. A kind that
   * reaches that host only with some args says which, as a browser
   * whose tabs are all that machine's (ADR 0132, decision 1). */
  elsewhere?: true | ((args: A) => boolean)
  /** It comes as the Sheet, in the centre over the tiles, not as a tile,
   * as Settings and Usage do (ADR 0102, decision 5). */
  sheet?: true
  /** This Sheet opens on all machines, with one selectable (ADR 0213). */
  across?: true
  /**
   * False when the Pane draws its own header, as the browser's row of tabs
   * and address: the frame then draws none (`PaneHeader` draws one).
   * `"bare"` when the frame's header has no line under it, as a Thread's,
   * whose messages fade out under it instead (ADR 0031).
   */
  header?: false | "bare"
  /**
   * The one thing the Pane shows, such as its Thread, by the ID its
   * module lists it with (`Listed.id`): a Person who looks at the Pane sees
   * that thing, so it need not call them (ADR 0011). None for a Pane of no
   * one thing, as a list, or of one not yet made.
   */
  shows?: (args: A) => string | null
  /**
   * The Pane that shows `shows`, a thing that is there, as a place with
   * no window names it by that alone (ADR 0202, decision 2): its args,
   * made by its kind, never taken whole from a link. None where a kind is
   * not shown so: a link names no terminal.
   */
  named?: (shows: string) => A
  /**
   * What the Pane makes once the Person sends its first words, where the
   * first run waits for that draft: an Arc's (#3892). None for any other
   * Pane.
   */
  draft?: (args: A) => Draft | null
  /**
   * The Copy of its Project's folder it works in, by its name (ADR 0145,
   * decision 10), as a Task's that started in one: a Pane opened beside
   * it that acts in a folder (`inCopy`) takes it. A string `copy` in its
   * args, by default.
   */
  copy?: (args: A) => string | null
  /**
   * It acts in its Project's folder, so it may act in a Copy of it: with
   * a string `copy` in its args, the Window gives it its engine as that
   * Copy's (`Engine.in`), and opened with none of its own by a gesture
   * beside a Pane in a Copy, or by that Pane, it takes that Copy.
   */
  inCopy?: true
  /**
   * It works in its Project's folder, and takes no Copy of it as its
   * engine, as Files. Beside a new Task in No Project such a Pane, as one
   * that says `inCopy`, opens once the Task has its folder (`folder`).
   */
  inFolder?: true
  /**
   * The folder of its own that a new Task makes in No Project (ADR 0046,
   * decision 2): the Project it is, made on its machine's `engine` if none
   * is yet, and what the Pane's args are to keep of it, so asked again it
   * makes none. Asked as the first Pane that works in a folder opens beside it.
   * Refused, that Pane does not open. None for a kind that makes no folder,
   * and never asked of a Pane in a Project.
   */
  folder?: (
    args: A,
    engine: Engine
  ) => Promise<{ project: ProjectId; keeps?: Partial<A> }>
  /**
   * The args that make it this one Pane, where others change as it is
   * used, as a Diff's scope does: one Diff per Project, and per `copy` of
   * it. Args that change but keep these are the same Pane, which has not
   * left (`closed`). All its args, by default. The engine reads them from
   * its App's `window.json`: two arrangements that join show the Person
   * no second one.
   */
  own?: readonly (keyof A & string)[]
  /** What makes it this one Pane where no arg alone says it, in place of
   * `own`, as an issue by its number or its address. The window alone
   * knows it: the engine goes by all its args. */
  identity?: (args: A) => JsonValue
  /**
   * What its module lets go of in this window once the window draws the
   * Pane no more: it closed, its place shows another Pane or the same with
   * other args, or it went to a window of its own, or back from there. A
   * Pane drawn again, as when it moves to another column or workspace, or
   * out of sight on one, has not left. What its Project's machine keeps, as
   * a terminal's shell, that machine's engine lets go of by itself as the
   * workspaces say the Pane left (P1-8, ADR 0182).
   */
  closed?: (left: { project: ProjectId; args: A }) => void
  /**
   * What the Pane keeps running on its Project's machine, which ends there
   * as no Pane shows it, by its ID there: a terminal's shell, a browser's
   * tabs there, but one this window heard close. The Window says in a
   * toast where the Pane's close did not reach it (#3936). None for a kind
   * that says nothing, as a file's, which only shows what is there.
   */
  running?: (args: A) => readonly string[]
  /**
   * Whether words its Person did not send are kept for this Pane alone, as
   * a new Task's draft under a key its args hold: the Window then leaves
   * it open as its Project is removed, for them to take the words out
   * (#3970). Its args say it, the same on every device. None for a kind
   * that keeps none so.
   */
  unsent?: (args: A) => boolean
  /**
   * Whether it is a new one with nothing of its Person's in it yet: no
   * words, no file, no Project they chose (#5896). Its args say it, the
   * same on every device. The Window then draws no line for it, and keeps
   * one such at most, so a kind says it only where nothing would be lost.
   * None for a kind that always holds something.
   */
  empty?: (args: A) => boolean
  /**
   * What it shows once the Task it stands beside, in its Group, moved to
   * another Project (ADR 0150, decision 8): its args there, whose `copy`
   * the Window sets to the Copy of that Project's folder the Task works in
   * now, or takes away; or `null`, when what it showed is the other
   * Project's alone and it closes. A kind that says nothing, or
   * `undefined` for this Pane, stays as it is, on the Project the Task
   * left: a terminal where a program runs. A Pane that shows another
   * Item can ask whether that Item went to the same Project too.
   */
  moved?: (
    args: A,
    wentAlong?: (item: string) => boolean
  ) => A | null | undefined
  Pane: ComponentType<PaneProps<A>>
}

/** Declares a kind of Pane; keeps its args' type checked inside. */
export function definePane<A extends { [key: string]: JsonValue }>(
  kind: PaneKind<A>
): PaneKind<A> {
  return kind
}

/** A Pane's state, made from its kind. */
export function paneOf<A extends { [key: string]: JsonValue }>(
  kind: PaneKind<A>,
  args: A
): PaneState {
  return { kind: kind.kind, args }
}

/**
 * What the Threads call their Person for, all together: the loudest
 * state, as Banda's mark shows it, and how many are the Person's turn.
 * The bar shows it (`status.ts`, `attentionOf`).
 */
export type Attention = { mark: MarkState; waiting: number }

/** Nothing calls for the Person. */
export const QUIET: Attention = { mark: "rest", waiting: 0 }

/** What a failed turn calls with when its Harness gave no reason: a card
 * then says only "Failed". */
export const NO_REASON = "The turn failed"

/**
 * One thing a module lists in the sidebar for a Project: a Thread, for the
 * agents module (ADR 0008). The module says what each one is; the window
 * arranges them as the Person's sidebar settings say. One whose mark is
 * `done`, `asking` or `failed` calls its Person: the window tells them
 * where they will notice it (ADR 0011).
 */
export type Listed = {
  id: string
  title: string
  /** It is no Task: an open Pane that calls its Person, as a terminal
   * whose command ended (ADR 0161, decision 1), by the ID its Pane shows
   * (`PaneKind.shows`). The Window tells of its call and shows its Mark
   * as a Task's, and keeps it out of what lists Tasks: it has no card,
   * and no count takes it. */
  task?: false
  /** The Copy of its Project's folder it works in, by its name (ADR
   * 0145); none for what works in the folder. Deleting it asks about
   * what is only there. */
  copy?: string
  /** It is an Arc (ADR 0185): its `place` among its Person's, compared
   * as text (ADR 0227, decision 6), none from an engine from before; and
   * how many messages its Agent wrote them that they have not seen, as
   * its engine counted them (ADR 0187, decision 8); none at 0. The
   * Window counts no message itself. `of` is whose it is, where it is
   * another member's, by the ID `members.list` of its machine has (#5370;
   * `ownArc`). `every` says that it asked to be told of every Task
   * (ADR 0220), of all it hears: every Project, or those of `hears`. None
   * for an ordinary Task. */
  arc?: {
    place?: string
    unread?: number
    of?: PersonId
    every?: true
    hears?: readonly ProjectId[]
  }
  mark: MarkState
  /** When it last changed, in milliseconds since the epoch. */
  changed: number
  /** When the work that runs now began; a timer counts from it. */
  began?: number
  /** What the work that runs now does, and since when (ADR 0099,
   * decision 11): a tool call of its kind and what it works on, a
   * thought, or its reply. None while none runs. */
  doing?: Doing
  /** When the work that runs now last said anything, in milliseconds
   * since the epoch: what "No events for 6m" counts from. */
  stepped?: number
  /** When a usage limit the work that runs now waits on lets it go on,
   * in milliseconds since the epoch. */
  limitUntil?: number
  /** What of all that its Mark shows, as its engine says by its own
   * clock (ADR 0169, decisions 1 and 3): `doesOf` reads it. None of what
   * is no Task. */
  shows?: Shows
  /** How many lines its last work that ended added and removed in files,
   * which its card shows as "+38 −9" (ADR 0098, decision 8). None when
   * that work changed no line. */
  changedLines?: ChangedLines
  /** The Task is set to plan before making changes (ADR 0206). */
  planMode?: boolean
  /** How far its Plan is (ADR 0163). None while it has no Plan. */
  plan?: PlanProgress
  /** What it waits on (ADR 0168): a fact Banda watches for its Agent, by
   * the label its row says, "#595", since when, and what its Agent meant
   * to do as it ends, where it said (#3446). Whether it stands Waits on
   * its engine says (`stands`), and never on its `news`, what an Arc asked
   * to be told of other Tasks. None for one that waits on nothing. */
  waitsOn?: readonly {
    label: string
    since: number
    words?: string
    news?: true
  }[]
  /** What its Agent told its Person (`notify`) as its turn went into the
   * wait (ADR 0168): a card says it after "Waits on". */
  waitNote?: string
  /** Where its engine says it stands, and why when it is its Person's
   * turn (ADR 0169): `standOf` reads it, and a Task's `mark` is made of
   * it. A mark of its Person's on its way draws it ahead, and the
   * engine's word wins. None of what is no Task, and of a Task another
   * App put a louder mark on (`folded`): that stands by its mark. */
  stands?: Stands
  /** The pull requests it links, the most urgent first, as the pulls App
   * lists them (ADR 0076): its card shows them on line 2's right (ADR
   * 0098, decision 8). The App's item on a Thread carries them, and the
   * sidebar puts them on that Thread's row. None while it links none. */
  pulls?: readonly Pull[]
  /** Its direct sub-agents while it works (ADR 0103, decisions 13 and
   * 32): how many work and how many failed since its turn began, the
   * Mark's satellites, and what its card's line 2 says of those at work,
   * "3 sub-agents at work". */
  subagents?: ListedSubagents
  /** Its Crew at work, the latest started (ADR 0103, step 4): its title,
   * the phase it is in, and how many of that phase's agents are done of
   * those called so far. None while no Crew of it works. */
  crew?: ListedCrew
  /**
   * What calls the Person, in a few words: what it asks, why it failed.
   * A toast or a system notification says it too.
   */
  calls?: string
  /** What names the sub-agent whose Question calls, its first one's (ADR
   * 0103, decision 33); none for the Agent's own. */
  asker?: string
  /** Its first Question asks to let in a message from an Agent of a
   * Project its Person has not trusted (ADR 0166, decision 3): its card
   * says Held, and `calls` who wrote and what. */
  heldMessage?: true
  /** What it was last asked to do; its first line shows when nothing calls. */
  said?: string
  /** Who does the work: a Harness's name. */
  by?: string
  /** That Harness's id, which picks its logo where Banda has one. */
  harness?: string
  /** The Agent that works in it, as a Thread's own: what it opens, as a
   * tab, opens beside its Pane (ADR 0029, decision 4). */
  agent?: string
  /** The Thread whose Agent started it through Banda, by its id: it is
   * that Thread's child (ADR 0098, decision 24). None for one its Person
   * started, and for a fork. */
  parent?: string
  /** The Agent whose Thread it is about, when another module lists it:
   * the sidebar draws it on that Thread's row, not on a row of its own,
   * and the window tells its Person of it as of any (ADR 0029, decision
   * 6). */
  on?: string
  /** Its title before the Person last renamed it, which "Previous title"
   * brings back (ADR 0077); none before a rename. */
  was?: string
  /** Whether the Person has seen what it last finished: false while that
   * calls them, true once seen, which "Mark as unread" takes back (ADR
   * 0077, decision 6). None while it has nothing finished to see. */
  seen?: boolean
  /** It has done a piece of work, though it may be at work again. None
   * while it has not, or where it failed. */
  finished?: true
  /** In Archive (ADR 0096). `mine` is only the reader's, `closed` is
   * closed for everyone until Reopen (#3425). A plain archive, as on
   * an older engine, is true. */
  archived?: true | "mine" | "closed"
  /** The command of this Close, for an Undo of this one alone (#5081). */
  closeId?: string
  /** When its Person archived it, by its host's clock as `changed` is:
   * the Archive counts from it (ADR 0098, decision 5). */
  archivedAt?: number
  /** What a click on it opens. */
  pane: PaneState
  /** The other machine of `hosts.toml` that lists it, by its key, as the
   * Window marks what each machine lists (ADR 0081, decision 4); none for
   * this machine's. Its App never says it. What opens it, or acts on it,
   * goes to its Project's machine by its Project alone (ADR 0106,
   * decision 1); a notice and the Banda menu name that machine by it (ADR
   * 0095, decision 8). */
  host?: string
  /** Its machine, another of `hosts.toml`, is out of the Window's reach,
   * away or stopped, and it stands as that machine last said it, until it
   * says it again (ADR 0098, decision 18). The Window marks it; its App
   * never says it. */
  away?: true
  /** Its machine's engine said what this window cannot read, so it stands
   * as last heard, as `away` does, until that machine's build changes
   * (#2026). The Window marks it; its App never says it. */
  unfit?: true
  /** Its latest Later (ADR 0074): the sidebar puts it away while it
   * sleeps. */
  later?: ListedLater
  /** When its Person pinned it, as its host keeps it (#3205): the list in
   * sections draws it in Pinned, the first pinned first. */
  pinned?: number
  /** What its Person may do with it, archive, delete or pin it, as its
   * engine says by the rules its commands ask (P1-11): `may` reads it.
   * None from an engine that does not say it, and of what is no Task. */
  can?: TaskCan
  /** Whether its Person may change it at all, as its engine says:
   * `mayChange` reads it. False for a viewer there. None as `can` is. */
  manages?: boolean
  /**
   * What answers its call there and then, as buttons on its toast (ADR
   * 0056, decision 3): each an action by its id and args, Allow and Deny
   * of a Question, Try again of a failed turn.
   */
  answers?: readonly Answering[]
  /** The Questions that wait, the first asked first: its row says that
   * one, and its Person is told of each (`Call.asks`). */
  asks?: readonly ListedAsk[]
  /** What of it waits for its Person, whatever its mark says: each open
   * Question, the first asked first, then each step of its Plan that
   * waits. An Arc's desk and its one count are made of these
   * (`forYou`). None where nothing waits. */
  needs?: readonly Need[]
}

/** One thing of a Task's that waits for its Person (`Listed.needs`): a
 * Question, by its item, in the words it calls with and when it was
 * asked; or a `step` of its Plan, by its place there, with what the
 * Person is to do `under` it. `item` is where in the Task it is: the
 * Question, or the item the step last changed at, where it has one.
 * `who` names who asks where it is not the Task's own Agent: a
 * sub-agent, a Crew's agent or a side chat. */
export type Need = {
  id: string
  item?: string
  who?: string
  words: string
  at?: number
  step?: true
  under?: string
}

/** A Question that waits, as `Listed` says the first; `by` names it as
 * `Stands.by` does. */
export type ListedAsk = { by: string } & Pick<
  Listed,
  "calls" | "asker" | "heldMessage" | "answers"
>

/** One way to answer a call: an action, by its id, with its args. */
export type Answering = {
  label: string
  action: string
  args?: { [key: string]: JsonValue }
}

/**
 * A Thread put away until a time, until its turn ends, or Someday, as its
 * module keeps it (ADR 0074; ADR 0098, decision 12). It sleeps until
 * `until`, unless `woke` says what woke it first.
 */
/** A listed Thread's direct sub-agents (`Listed.subagents`). */
export type ListedSubagents = { working: number; failed: number; said?: string }

/** A listed Thread's Crew at work (`Listed.crew`). */
export type ListedCrew = {
  title: string
  phase: string
  done: number
  of: number
}

export type ListedLater = {
  /** When it was put off, in ms since the epoch. */
  at: number
  /** When it wakes; none: when its turn ends, or never by itself with
   * `someday`. */
  until?: number
  /** The failed turn to try again then. Undo can restore only this one. */
  resume?: string
  /** Put off with no time: it sleeps until something wakes it (ADR 0098, decision 12). */
  someday?: true
  /** Its own Agent put it off, not its Person. */
  byAgent?: boolean
  /** What woke it, and when: its time, or what came first. */
  woke?: Woke
  /** Its Person saw it wake by itself, as its host keeps the mark. */
  wokeSeen?: true
}

/** What every module lists for each Project, for the sidebar. */
export type Lists = Readonly<Record<ProjectId, readonly Listed[]>>

/**
 * One thing that calls its Person now, as the lists say it (ADR 0011):
 * of a Project, by a key that stays the thing's.
 */
export type Call = {
  /** `project:about`, one per thing. */
  key: string
  project: ProjectId
  /** The thing, as its Pane names it (`PaneKind.shows`). */
  about: string
  chime: Chime
  title: string
  /** What it said, in a line: what it asks, why it failed, its task. */
  detail?: string
  /** What names the sub-agent that asks (`Listed.asker`). */
  asker?: string
  /** It asks to let in a held message (`Listed.heldMessage`). */
  heldMessage?: true
  /** What answering the call opens. */
  pane: PaneState
  /** The other machine it is on, by its key in `hosts.toml`, as the Window
   * marked it (`Listed.host`); none for this machine's. */
  host?: string
  /** When it last changed, in ms since the epoch. */
  since: number
  /** What answers it there and then (`Listed.answers`). */
  answers?: readonly Answering[]
  /** Its engine says that it calls (`Listed.stands`), and so whether to
   * tell of it (ADR 0196). Not a terminal, nor a Task by what another App
   * says of it, as a tab of the Window's that waits. */
  byEngine?: true
  /** What calls, as its engine names it (`Stands.by`): none of an engine
   * from before. */
  by?: string
  /** The Questions it calls for, this one too, each a call to tell of by
   * itself, under a key of its own (ADR 0198): what counts or draws calls
   * has one for a thing. */
  asks?: readonly Call[]
}

/** The thing `agent` works in, as a Thread its Agent's, and its Project;
 * none when no module lists one. */
export function listedOf(
  lists: Lists,
  agent: string
): { project: ProjectId; listed: Listed } | null {
  for (const [project, listed] of Object.entries(lists)) {
    const found = listed.find((each) => each.agent === agent)
    if (found) return { project: project as ProjectId, listed: found }
  }
  return null
}

/** What a Watch says about one Project: its list, from which the window
 * reads what calls the Person (`status.ts`). */
export type Report = {
  listed: readonly Listed[]
  /** What left the Project for another since the Watch read its list,
   * each once: the Window puts the Panes that showed it again where it
   * went (ADR 0150, decision 7). */
  left?: readonly Left[]
}

/** A thing a Watch listed that moved to another Project, on this
 * machine or another. */
export type Left = {
  /** Its ID in the Project it left (`Listed.id`). */
  item: string
  to: ProjectId
  /** When it left, where its App says: one that comes back and leaves
   * again is another leave. */
  at?: number
}

export type WatchProps = {
  engine: Engine
  project: ProjectId
  /** The other host of `hosts.toml` whose engine it is, by its name
   * (ADR 0081, decision 4); none for this machine's. */
  host?: string
  /**
   * Says what the Project lists now; called on each change, first once
   * the module has read its list. What calls in the first
   * report already was, and is no news (ADR 0011, decision 6). Another
   * machine's Tasks stand as last heard until then, so one whose engine
   * refuses the list reports an empty one.
   */
  report: (report: Report) => void
}

/**
 * How a module tells the window what the sidebar lists of its work in a
 * Project, and so what calls the Person, while none of its Panes may show. The
 * window draws one per Project for as long as the engine runs the module; it
 * draws nothing itself.
 */
export type Watch = {
  Watch: ComponentType<WatchProps>
}

/** A piece of a machine's `calls.inbox` about one Project's list of one
 * module: its list, what changed in it, or what its work does now. */
export type InboxPiece = Extract<Inbox, { module: string }>

/**
 * How a module's lists come from its machine's inbox, one stream for all
 * its Projects (`calls.inbox`, P4-5b), where its engine says them: what it
 * keeps of a Project from the pieces, and what it reports of that, as a
 * Watch does with no read of its own. The window draws its `Watch` for each
 * Project the inbox said a list of, and the module's `watches` only for an
 * engine from before, which has no inbox (#4968).
 */
export type Inboxed<View = unknown> = {
  /** What it keeps of a Project after `piece`: none where it cannot tell,
   * as a change before its list. */
  take: (view: View | undefined, piece: InboxPiece) => View | undefined
  Watch: ComponentType<WatchProps & { view: View }>
  /** Said by every engine with an inbox, one from before it said which
   * Apps' lists it carries (`takes`) too: another module is drawn from
   * its Watches there. */
  always?: true
}

/** How far a Task's Plan is (ADR 0163): how many of its steps are done,
 * and whether one waits for the Person, which gives the count the
 * attention's colour. */
export type PlanProgress = {
  done: number
  of: number
  waits: boolean
  /** The step done now, in its words, where one is. */
  doing?: string
}
