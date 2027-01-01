/**
 * A module's window part, as it declares itself (ADR 0022, decision 1):
 * its one id, and what it offers the window. The window builds its
 * registries from these and names the modules in one list alone; what a
 * module's engine part offers, its `methods!` table says.
 */
import type { LucideIcon } from "lucide-react"
import type { ComponentType, ReactNode } from "react"
import type { Engine, ProjectId, ProjectSummary } from "@banda/contract"
import type { Args, HereStore, Machine, Queue, Readable } from "@banda/core"
import type { Key } from "./lib/keys"
import { ZOOM_KEYS, zoomId } from "./lib/zoom"
import type { Notify } from "@banda/contract/look"
import type { Named } from "@banda/contract/machines"
import type { Said } from "@banda/contract/notifications"
import type {
  Call,
  Inboxed,
  Listed,
  Lists,
  PaneKind,
  PaneState,
  Watch,
} from "./pane"
import type { SoundSettings } from "./sound/settings"
import type { Section } from "./settings"
import type { Filler } from "./slots"
import type { Verb } from "./intents"
import { actInScope } from "./hooks/use-scope"

export {
  type Bytes,
  definePreviewer,
  type Magic,
  type Match,
  type PreviewFile,
  type Previewer,
  type PreviewProps,
} from "./previewer"
import type { LinkClaim } from "./lib/claims"
import type { Previewer } from "./previewer"

/**
 * Where the Person's eyes are, for a thing that calls (ADR 0011): on its
 * Pane, with the window in front; on the window, its Pane on screen, at
 * least half of its Tile in view (ADR 0087, decision 9), or not; or
 * elsewhere.
 */
export type Sight = "looking" | "on-screen" | "in-window" | "away"

/** A thing, as a Pane shows it and the lists name it. */
export type Thing = { project: ProjectId; about: string }

/**
 * What an App puts into a Thread's message (ADR 0073, decision 14; ADR
 * 0034, decision 9): a file, as `@` names one; some of its lines; and the
 * Person's words on them. The composer writes the path from its Project's
 * folder when it is inside, as `@` does.
 */
export type Chip = {
  /** The file's whole path; a folder's ends with `/`. */
  path: string
  /** The Project the file is in: what names it to the Message box of a
   * Thread on the same machine (ADR 0106, laws 2 and 3). None for a file
   * no Project has, which only a Message box in focus takes. */
  project?: ProjectId
  /** The lines it is about, the first and the last, from 1. */
  lines?: readonly [from: number, to: number]
  /** What the Person says of them. */
  comment?: string
  /** The lines as they read when picked, which the message quotes. */
  text?: string
}

/** A Pane's args, and what an action is run with besides the window: the
 * core's (ADR 0089), named here too for the modules that take it from
 * here, until L3 splits this package. */
export type { Args }

/** What a registry holds of a kind of Pane: its args' type forgotten. */
export type AnyPaneKind = PaneKind<Args>

/**
 * What a module's action may ask of the window (ADR 0022, decision 3).
 * What a module needs that this lacks is added here, not reached around.
 */
export type WindowApi = {
  /** Shows a new Pane right of the focused one, with its width, and
   * focuses it: in `project`, else in the Project the Person is in, the
   * focused Pane's or, on an empty workspace, the workspace's. It is a new
   * tile each time, as a browser's new window, even when another shows
   * the same Pane. With `focus: false` the focus stays where it is, as
   * for a tab an Agent opened. With `beside`, an Agent's ID, it shows
   * right of the Pane of the thing that Agent works in, where a
   * workspace shows one (`beside`). With `again: false` a Pane already
   * shown gets the focus instead, as a Pane's own `open`: one its kind
   * names the same (`PaneKind.own`), as the Project's one Diff; with
   * `update` too, it shows these args, as a file's Pane the line a link
   * names. With `toggle`, the Pane in focus closes instead when it is
   * this one, as its kind names it: Mod+D's Diff. One whose kind says
   * `home` opens on its Project's workspace (ADR 0065). With `drawer` it
   * is the drawer's Pane instead, dropped, in place of any the drawer
   * held (ADR 0025, decision 8).
   */
  open: (
    pane: PaneState,
    project?: ProjectId,
    how?: {
      focus?: boolean
      beside?: string
      again?: false
      update?: true
      toggle?: true
      drawer?: true
    }
  ) => void
  /** Here (ADR 0087, decision 4): where the Person is in this Window. An
   * act reads it as it runs (`here.get()`), the Tiling's last change in
   * it, so keys pressed faster than the window draws each act where the
   * last one left the Person; what runs outside React follows it. A
   * widget reads it by selector (`useHere`). */
  here: HereStore
  /** Where the thing `agent` works in is, as a Thread its Agent's (ADR
   * 0029, decision 4); none when no module lists one. */
  beside: (agent: string) => Beside | null
  /** Hears the Tiling (#4369): calls `listener` once the Window drew a
   * change of its workspaces, as a Pane moved with the focus where it
   * was, which `here` tells not; a reader reads `beside` again. */
  tiled: { subscribe: (listener: () => void) => () => void }
  /** What every module lists now, as the sidebar shows it (ADR 0008):
   * the Window's items (ADR 0088, decision 7), for what runs outside
   * React. Its listeners hear each change, and a put-off Thread waking,
   * which changes what calls (ADR 0074). */
  items: Readable<Lists>
  /** What calls the Person now, as the Window works it out once: the
   * Tasks that call, and the Panes that call and are no Task, as a
   * terminal whose command ended (ADR 0161, decision 1). Its listeners
   * hear after each change of the items, with both new. */
  calls: Readable<readonly Call[]>
  /** Runs an action by its id, a module's or the window's, as its key
   * would: how one module asks another for what it does, and how it goes
   * to a Pane, by the Window's `pane.pick` (ADR 0087, decision 7). */
  run: (action: string, args?: Args) => void
  /**
   * The session of the machine that owns a Project (ADR 0089, decision
   * 5), where every act an App makes goes: this machine's engine for its
   * own Projects, else that host's, as the Window's directory says which
   * machine has the Project, never this machine's in its place (ADR 0081;
   * ADR 0106, decision 1). `pane` of it is read only where its args name
   * a host as an arrangement written before kept it. A host the Window
   * does not reach now refuses at once: it throws `Unreachable`, in the
   * words its Panes' pill says ("arc is away"), and nothing waits to run
   * by itself once it is back. A host the Window does not know, as one
   * taken out of hosts.toml, refuses so too: "This window does not reach
   * arc"; and so does a Project no machine the Window knows has.
   */
  sessionOf: (project: ProjectId, pane?: Pick<PaneState, "args">) => Engine
  /** What waits for a machine that is away (ADR 0105): a message to a
   * started Thread, sent with "Send when back". It goes once the Window
   * reaches that machine again; past its time it comes back to its App,
   * which hears it (`onBack`) and puts its words back into the draft. */
  waiting: Queue
  /** Where the Person looks for `thing` (ADR 0056, decision 1), as the
   * calls part works it out (`sightOf`): from Here and what the Tiles of
   * the workspace on screen show, measured as it is asked (ADR 0087,
   * decision 9); for none, whether at the Window or away. Only for the
   * part that tells the Person, a counted case until who is told moves
   * to the host (E9): any other part reads Here. */
  sight: (thing?: Thing) => Sight
  /** The Projects open in the window. */
  projects: () => readonly ProjectSummary[]
  /** The machines the Window reaches, with their Projects, as a new
   * Thread's picker groups them (`KeptHosts.machines`): this machine
   * first, with no `host` and the name its engine says it has, once it
   * said one; then each other machine it shows, live or away. What an
   * act that goes from one machine to another reads, as a Thread's move
   * (ADR 0116). */
  machines: () => readonly Machine[]
  /** Shows a part of an App's in the Window's Top layer (`Module.top`),
   * by its id, with `args`: a dialog an action opens, one at a time, as
   * the Top layer holds one (ADR 0087). `null` takes it away. One that
   * asks its Person whether to go on says so to `answer`: its first word
   * counts, and one that goes away with none said no. */
  top: (
    part: string | null,
    args?: Args,
    answer?: (yes: boolean) => void
  ) => void
  /** How the look says to tell and to sound: `[notify]` and `[sound]`. */
  look: () => { notify: Notify; sound: SoundSettings }
  /** Whether Banda's Quiet is on (ADR 0098, decision 21): nothing is told
   * while it is, and the Inbox still fills. Only for the part that tells
   * the Person. */
  quiet: () => boolean
  /** What the machines the Window reaches say to tell the Person of
   * (ADR 0196, decision 3): whether the one of `host`, this one with
   * none, decides so for its Tasks, and what each says of them. Only for
   * the part that tells the Person. */
  telling: {
    decides: (host?: string) => boolean
    hear: (heard: (said: Said) => void) => () => void
  }
  /** Whether the Person looks at Banda on another device now, as a
   * machine the Window reaches says (ADR 0124, decision 10): a window
   * they do not look at tells of nothing while they do. Only for the
   * part that tells the Person. */
  elsewhere: () => boolean
  /** Sets `key` in the settings' file `file` (ADR 0016), as `limits.look`
   * in `harnesses.toml`, to `value`, written in TOML (`tomlOf`); what was
   * wrong, if refused. The file is the one source: what reads it hears
   * the change as any other. */
  writeSetting: (file: string, key: string, value: string) => Promise<string[]>
  /**
   * Puts `chips` into a Thread's message (ADR 0073, decision 14), and goes
   * to that Thread: the focused Pane's, if it has a composer; else the one
   * that had the focus last in the focused Pane's Project. With none, a
   * toast says so.
   */
  attach: (chips: Chip | readonly Chip[]) => void
  /**
   * Shows `pane` of `project` in a tile that floats over the desk and
   * leaves the tiling as it is (ADR 0073, decision 7): Quick Look, one per
   * window. A Pane of the same kind there already takes these args and is
   * not drawn again; the Pane is told it peeks (`PaneProps.peek`). Its tile
   * opens it in the workspace, and Esc closes it; `null` closes it too.
   * `whole`: over the whole window at once, the sidebar and the Bar too,
   * on a backdrop with no tile, as a chat's blocks open (#3671).
   */
  peek: (
    pane: PaneState | null,
    project?: ProjectId,
    how?: { whole?: boolean }
  ) => void
}

/** What `WindowApi.beside` finds: the thing's Project, and the Panes of
 * the columns left and right of its Pane, each from the top; none when
 * no workspace shows its Pane. */
export type Beside = {
  project: ProjectId
  left: readonly PaneState[] | null
  right: readonly PaneState[] | null
}

/**
 * One thing the Person can do (ADR 0005, decision 2): keys, buttons, the
 * Banda menu and its key sheet run the same actions. A module's run on
 * the `WindowApi`; the window's own on more of the window.
 */
export type Action<Context = WindowApi> = {
  /** Unique, with its owner first: `workspace.close`. */
  id: string
  /** The words a menu, a tooltip and the palette show. */
  title: string
  /** Its sign in the Banda menu; its section's, where it has none. */
  icon?: ComponentType<{ className?: string }>
  /** The key sheet's section that lists it: `Threads`, `Panes`. */
  section: string
  /** The keys that run it: its own, then the Person's (`keys.toml`). */
  keys?: readonly Key[]
  /** The family it is one of, as the key sheet folds them: the
   * family's title, `Focus a Pane` for left, right, up and down. */
  family?: string
  /** Its key works while a dialog is open, as the Banda menu's own do;
   * any other key there is the dialog's. */
  overDialogs?: true
  /** Present only on operations kept for `banda act`. The look can
   * recognize a saved line freeing a former shortcut (#5050). */
  formerKeys?: readonly Key[]
  /** Only a binding of this operation follows the key to its new owner.
   * `banda act` still runs the operation the caller named. */
  keysTo?: string
  /** Run by its id alone, with the args another module gives: the Banda
   * menu and its key sheet leave it out. */
  unlisted?: true
  /** The Banda menu offers it while empty, before any action is chosen
   * often, as T3 Code's palette offers its own: an App's, in the modules'
   * order, before the window's own. */
  usual?: true
  /** The Banda menu and its key sheet never choose it by themselves, nor
   * as the pointer passes over it: the arrows or a click do. For what
   * costs the Person something by an Enter meant for another row. */
  byHand?: true
  /** The verb of Banda's it answers (ADR 0157): who asks for `new.task@1`
   * gets this action and names no App. One action answers a verb, and it
   * declares the verb's args as its own, or none. */
  answers?: Verb
  /** Where its key works (ADR 0071, decision 1): a scope's id, as the
   * composer's; none for the window's, everywhere. `scoped` makes one. */
  scope?: string
  /** What it takes (ADR 0071, decision 2): what a line of keys.toml,
   * the key sheet and an Agent may give it, as a JSON Schema, as the
   * engine's tools give theirs; `takes` writes one. */
  args?: ArgsSchema
  /** From a Pane of another machine than the Project its args name, it
   * runs with this alone of them: the one thing they name, by its ID
   * (`Act.names`). None for an action that then does not run. */
  names?: (args: Args) => Args | undefined
  /** Its key acts as the Person: it sends words to an Agent, or runs or
   * opens something outside Banda (ADR 0083, decision 3). Only the Person
   * binds it so: `true` whatever it is given, or the args that make it
   * so, as `task.new`'s `ask`. */
  runsAsPerson?: true | readonly string[]
  /** Whether its key is its own now. While it is not, the key goes on to
   * the Pane, as `F2` to a terminal's program while no Thread has the
   * focus. Its key is always its own, by default. */
  when?: (context: Context) => boolean
  /** A browser's page keeps its key, as `Ctrl+Z`, the page's own Undo:
   * main never takes it from a page for the window (ADR 0071, decision
   * 4), so `when` leaves it to a page too. */
  pageKeeps?: true
  /** An action with a dependent step reports its write as it sends it.
   * The Window waits for the host's reply before that step (#5081). */
  run: (
    context: Context,
    args?: Args,
    report?: (write: Promise<boolean>) => void
  ) => void
}

/**
 * Where a key works besides the whole window (ADR 0071, decision 1): a
 * kind of Pane, or a field in one, where a key that types is the field's.
 * Its element is `useScope`'s.
 */
export type Scope = {
  id: string
  /** Its name in the key sheet: `Composer`. */
  title: string
  field?: true
  /** Its keys work with the mod still held too, when no key of the
   * window's takes the press: the launcher's letters after Alt+N (ADR
   * 0025, decision 4). */
  modHeld?: true
}

/** An action of a scope: its key works while the focus is in the scope,
 * whose element runs it (`useScope`); the Banda menu runs it there too. */
export function scoped(
  scope: string,
  action: Omit<Action, "scope" | "run">
): Action {
  return {
    ...action,
    scope,
    run: (_, args) => void actInScope(scope, action.id, args),
  }
}

/** A Pane's zoom as actions of its scope (ADR 0037, decision 6; ADR
 * 0071, decision 1): `prefix.zoom-in`, `-out` and `-reset`, Ctrl or ⌘
 * with + − 0, titled for `what`, as "the terminal". */
export function zoomActions(
  scope: string,
  prefix: string,
  what: string,
  section: string
): Action[] {
  return ZOOM_KEYS.map(({ does, title, keys }) =>
    scoped(scope, {
      id: zoomId(prefix, does),
      title: title(what),
      section,
      keys,
    })
  )
}

/** What an action takes, as a JSON Schema: each arg by its name. */
export type ArgsSchema = {
  type: "object"
  properties: {
    [name: string]: {
      type: "string" | "number" | "boolean"
      description: string
    }
  }
  required?: readonly string[]
  additionalProperties: false
}

/** What one arg is: a string, by what it says; else a number, or a flag,
 * true or false. */
type Takes = string | { number: string } | { flag: string }

/** An action's args (ADR 0071, decision 2): each by its name and what it
 * is, a string unless it says it is a number or a flag; `required` it
 * must have. */
export function takes(
  properties: { [name: string]: Takes },
  required?: readonly string[]
): ArgsSchema {
  return {
    type: "object",
    properties: Object.fromEntries(
      Object.entries(properties).map(([name, about]) => [
        name,
        typeof about === "string"
          ? { type: "string", description: about }
          : "number" in about
            ? { type: "number", description: about.number }
            : { type: "boolean", description: about.flag },
      ])
    ),
    ...(required && { required }),
    additionalProperties: false,
  }
}

/**
 * An action that takes one Item (ADR 0087, decision 12), as renaming or
 * putting a Thread off: its App's, or Banda's own, as archiving it. Its args
 * name the Item by its `project` and its id, `item`; with none, it takes
 * the one the Pane in focus shows (`itemOf`). The Thread menu lists the
 * row of each that applies, the App's first, at a Thread's title and at
 * its row; the Pane menu and the Banda menu's Tab list those offered
 * there. Its owner is found by the first word of its Item's Pane kind
 * (ADR 0022, decision 5).
 */
export type ItemAction<Context = WindowApi> = Action<Context> & {
  /** Where the Thread menu lists it: with the rows that name the Item, or
   * after them. */
  group: "name" | "other"
  /** Its row for `item`, as it stands `at`; none where it does not apply
   * now. */
  row: (item: Listed, at: ItemAt) => ItemRow | null
  /** What Banda's own parts ask it for, as the title's field asks to
   * rename, and the Later's picker to put off: a stand-in for the intents
   * that take its place with B8 (#862), counted till then. */
  does?:
    | "rename"
    | "suggest"
    | "later"
    | "wake"
    | "stop-waiting"
    | "archive"
    | "pin"
    | "place"
    | "delete"
    | "move"
    | "stop"
    | "fork"
    | "side"
    | "copy"
    | "make-project"
    | "unread"
    | "unseen"
  /** Where else its row is: the Pane menu, the Banda menu's Tab, and the
   * card's +, for what opens beside the Item. Those leave out a row that
   * is off. */
  offered?: readonly ("pane" | "menu" | "beside")[]
  /** It runs once the menu has gone, as what takes the focus must: a
   * field, a picker. */
  later?: true
  /** Its args name the Item: `project` and `item`, then its own. */
  args: ArgsSchema
}

/** How an item action shows in a menu, for one Item. */
export type ItemRow = {
  title: string
  icon: ComponentType<{ className?: string }>
  /** There, but off, as Later for a Thread that asks. */
  off?: true
}

/** What the Window knows of an Item besides what its App lists, as a menu
 * shows its rows. */
export type ItemAt = {
  /** Its Project, where this machine has it. */
  project?: ProjectSummary
  /** The clock the menu reads it by. */
  now: number
}

/** What an item action takes: its Item, as `itemOf` reads it, and
 * `more` of its own. */
export function itemArgs(more: { [name: string]: Takes } = {}): ArgsSchema {
  return takes({
    project: "the Project of the Item it acts on",
    item: "the Item's id in its Project, as a Task's; none for the one in focus",
    ...more,
  })
}

/**
 * The Item `args` name, as a list holds it: by its `project` and its id,
 * `item`; with no id, the one the Pane in focus shows (Here). None when
 * no list holds it.
 */
export function itemOf(
  window: Pick<WindowApi, "here" | "items">,
  args?: Args
): { project: ProjectId; listed: Listed } | undefined {
  const named = args?.item
  const { pane } = window.here.get()
  const at =
    typeof named !== "string"
      ? pane?.subject && { project: pane.project, id: pane.subject }
      : typeof args?.project === "string"
        ? { project: args.project as ProjectId, id: named }
        : undefined
  if (!at) return undefined
  const listed = window.items.get()[at.project]?.find((one) => one.id === at.id)
  return listed && { project: at.project, listed }
}

/** What an act done in the menu did, which leaves its source (`here`). */
export type Did = { did: string; back: true }

/** What choosing a row of the Banda menu, or one of its acts, does: one of
 * these. */
type Does = {
  /** Runs, once the menu has closed. */
  run: (window: WindowApi) => void
  /** Goes into this source: its rows alone, under its label in the field;
   * ⌫ comes back. */
  inside: Source
  /** Does it while the menu stays, which then says what it did, or why it
   * was refused (`Refused`); with `back`, it then goes a step back, as
   * a Question answered is done with. */
  here: () => Promise<string | Did>
  /** Waits for a key, `asks` for it in the field, and does with it as
   * `here`; refused, it waits for another. For the Window's "Add a key…"
   * alone, till a source draws a field of its own (#5863, slice 5). */
  takes: { asks: string; take: (key: Key) => Promise<string> }
}
export type MenuDoes = {
  [One in keyof Does]: Pick<Does, One> & {
    [Other in Exclude<keyof Does, One>]?: undefined
  }
}[keyof Does]

/** One thing `Tab` lists for a row of the Banda menu. Its `key` there,
 * as `Enter` for the row's first, does it too, and counts the row as
 * chosen; one with no key does something else with it, and does not. */
export type MenuAct = {
  title: string
  key?: Key
  /** Before the title. */
  icon?: ReactNode
} & MenuDoes

/** A row a module's source gives the Banda menu (ADR 0022, decision 4). */
export type MenuRow = {
  /** Dotted, its module's id first (`agents.file.<project>.<path>`): what
   * the menu counts as chosen often and lately. */
  id: string
  title: string
  /** After the title, dimmer: where it is, what it is on. */
  detail?: ReactNode
  /** Offered before a word is typed; in a source that offers what is used
   * most (`Source.used`), `kept` is so always, and `first` leads it. */
  usual?: true | "kept" | "first"
  /** Chosen by the arrows or a click alone (`Action.byHand`). */
  byHand?: true
  /** From 1 to 9, in a source that is `numbered`: what chooses it, and its
   * sign where it has no `icon`. */
  number?: number
  /** Its words are never cut: they take the lines they need, as an answer
   * the Person gives by them. */
  whole?: true
  /** Its heading inside its source, as the key sheet's sections. */
  heading?: string
  /** The menu finds it by these too, after its title, in a source that
   * says all its rows (`Source.sift`). */
  words?: readonly string[]
  /** Before the title. */
  icon?: ReactNode
  /** At its end, dimmer: how what it leads to stands now, as the theme in
   * force. */
  aside?: ReactNode
  /** The keys that do it, at its end; in a search over every source its
   * kind (`Source.kind`) stands there. */
  keys?: ReactNode
  /** The one in force of several: ticked, and where the menu stands as it
   * looks into its source. */
  chosen?: boolean
  /** Whether it is on, for one that is turned on and off (`here`): drawn as
   * a switch at its end. */
  on?: boolean
  /** Keeps the words `here` sent, where it was refused once the Person had
   * left the step they typed them in: before that the field has them. */
  unsent?: () => void
  /** What `Enter` does with it, in a word, as Start or Use; with none, the
   * title of its act by that key, or Open. */
  verb?: string
  /** What `Tab` lists: what `Enter` does among them, if it says so. A
   * function is asked for the row chosen alone. */
  acts?: readonly MenuAct[] | (() => readonly MenuAct[])
} & MenuDoes

/** The act that looks into an Item in the Banda menu (`Module.leads`). */
export type Led = Pick<MenuAct, "title" | "icon"> & {
  inside: Source
  /** Enter opens the Item still; `→` and `Tab` look into it. */
  beside?: true
}

/** Where the Banda menu looks: the Project the Person is in, or the one
 * they went into (`entered`). Not Here, where the Person is, which it
 * starts from. */
export type MenuAt = {
  engine: Engine
  project: ProjectId
  /** The Project's folder, where it has one. */
  folder?: string
  /** The Copy of it the Pane in focus works in (ADR 0145, decision 10):
   * what is found in the Project's folder is found in that Copy's, which
   * a source asks through `engine.in(copy)`. */
  copy?: string
  entered: boolean
  /** The source the menu shows alone, by its id, as quick open shows the
   * Project's files, or one a row goes into: it may show rows before any
   * word is typed. */
  only?: string
}

/** What a source gone into says besides its rows (`FindProps.found`). */
export type Over = {
  head?: ReactNode
  placeholder?: string
  /** What is typed is itself what a row takes, and is over with it as in a
   * source that is `numbered`; there a number goes into the field too, and
   * chooses only while it stands there alone. */
  typed?: true
}

export type FindProps = {
  /** What the Person typed, trimmed. */
  words: string
  at: MenuAt
  /** Of a source an Item leads into (`Module.leads`): the Item, as the Window
   * lists it now. */
  of?: Listed
  /** Says the rows that fit, now or later; each call replaces the last.
   * Said in a layout effect, they show with the words they fit. `asking`
   * where an answer for these words is still to come: with no row yet,
   * the menu then does not say that nothing is there. `over`, of a
   * source gone into, is what stands over its rows, and the field's words;
   * kept the same while it says the same. */
  found: (rows: readonly MenuRow[], asking?: boolean, over?: Over) => void
}

/**
 * Where the Banda menu finds a module's rows (ADR 0022, decision 4), as
 * a Watch: the window draws its `Find` while the menu may show it and
 * the engine runs the module. The menu keeps what is its own: the field,
 * the keys, the groups' order and the ranking.
 */
export type Source = {
  /** Dotted, its module's id first: `files.find`. A place the menu goes
   * into: gone into again from further in, it stands there once, anew. */
  id: string
  /** The heading its rows go under; none for the rows after every group,
   * as New Thread with the words. */
  label: string
  /** What one of its rows is, "Task": at a row's end in a search, where
   * the rows of every source stand in one list. */
  kind?: string
  /** It says all its rows, whatever is typed: the menu finds among them,
   * by their titles and `words`, and shows this many at most beside other
   * sources'. It is drawn only while the menu is open. */
  sift?: number
  /** The heading before a word is typed, where it is another. */
  usualLabel?: string
  /** Before a word is typed it offers its rows used most among the usual
   * ones, as many as are usual, a usual one always first. */
  used?: true
  /** The field's words, once gone into; with none, Search and its
   * `label`. */
  placeholder?: string
  /** The words the field starts with, `""` too, where they are what its rows
   * act with: the menu keeps what is typed there, as one goes on into a row
   * and as one comes back out, and where a row leads into the same source
   * anew. With none each step starts empty. */
  words?: string
  /** Gone into, a number typed first chooses the row that has it
   * (`MenuRow.number`), and does nothing yet. What is typed or
   * done there is over with it: no words of it start a Task, and its rows
   * come first no other time. */
  numbered?: true
  /** The Project it looks in once gone into, on whichever machine has it;
   * with none, the one the Person is in. */
  on?: ProjectId
  /** A Project: gone into, every source looks in it, in place of this one
   * alone. */
  project?: ProjectId
  /** What `banda menu <route>` goes into, for a route of this source's. */
  route?: (
    route: string,
    projects: readonly ProjectSummary[]
  ) => Source | undefined
  Find: ComponentType<FindProps>
}

/** What the window gives a widget on the bar, the same to each, the
 * window's own as a module's. Where the Person is, it reads from Here
 * (`useHere`); it acts by running an action (`useRun`), as a menu row
 * does. */
export type WidgetProps = {
  engine: Engine
  projects: readonly ProjectSummary[]
  /** The other machines the Window shows, live or away, each with its
   * session, as a Pane of one of its Projects has it (ADR 0106, decision
   * 1; ADR 0120, decision 5). */
  machines: readonly WidgetMachine[]
}

/** Another machine, as a widget is given it. */
export type WidgetMachine = {
  /** Its key in `hosts.toml`. */
  name: string
  /** Its name and icon (ADR 0095). */
  named: Named
  /** Its session: what the widget asks of it goes to its engine. */
  engine: Engine
  /** The Window does not reach it now: what it said stands as it was. */
  away: boolean
  /** When the Window last heard it, in ms since the epoch, while it is
   * away: what it said is as of then. */
  asOf?: number
}

/**
 * A module's item on the bar (ADR 0024, decision 3): an icon, maybe a
 * number, in the bar's muted text. It draws nothing while it has nothing
 * to say. Where it stands is the look's `[bar]`.
 */
export type Widget = {
  /** Unique, its module's id first: `harnesses.limits`. */
  id: string
  /** What the Person calls it where they arrange the Bar: "Limits". */
  name: string
  /** It stands for the widget there while it draws nothing (#3920): a
   * widget with nothing to say now is seen, and can be moved. */
  icon: LucideIcon
  /** When it shows, for one that may draw nothing: "shows only while
   * there is one". */
  when?: string
  /** What it shows, in a line, as `banda modules` and the skill say it:
   * how the Person tells which id to write in `[bar]`. */
  about: string
  /** Its own settings: the keys of a settings file its card in Edit bar
   * shows (#3926), in this order, each drawn from the file's schema. The
   * card it opens elsewhere ends with the way there (`WidgetFoot`, `WidgetGear`). */
  settings?: { file: string; keys: readonly string[] }
  Widget: ComponentType<WidgetProps>
  /** It has a form that stays in a narrow Bar and in a phone's header
   * (ADR 0087, decision 11); a widget without it is reached there by its
   * action. Nothing reads it yet: the forms that do come with the phone
   * (W4). */
  compact?: true
}

/** A part of an App the Window draws in its Top layer while an action
 * asked for it (`WindowApi.top`): a dialog. The Window keeps what was
 * asked, so the App keeps no store for it. */
export type TopPart = { id: string; Part: ComponentType<TopProps> }

/** What a Top layer part is drawn with: what the Window offers a module,
 * the args it was asked with, how it goes away, and how it says yes to who
 * asked (`WindowApi.top`). */
export type TopProps = {
  window: WindowApi
  args: Args
  onClose: () => void
  onYes: () => void
}

export type Module = {
  /**
   * The module's one id: its engine module's name, its `app.toml`'s
   * id, and the first word of its Panes' kinds (ADR 0022, decision 5).
   */
  id: string
  /**
   * Whether the engine runs a part of it. Its Panes and Watches then show
   * only while the engine runs it; a module with no engine part, as the
   * browser, is always on.
   */
  engine: boolean
  /**
   * Its acts are this device's, as the browser's pages are (ADR 0062,
   * decision 12): no other machine's values reach them, so one asked on
   * another machine's Project is not there yet (ADR 0106, law 3).
   */
  device?: true
  /** Its kinds of Pane, in the order the launcher offers them. */
  panes: readonly AnyPaneKind[]
  /** What it tells the bar and the sidebar about each Project. */
  watches: readonly Watch[]
  /** What it tells them of each Project from its machine's inbox, where
   * the engine says its lists there: then its `watches` are drawn only for
   * an engine from before (P4-5b). */
  inbox?: Inboxed
  /** What the Person can do with it, by a key or the Banda menu. */
  actions: readonly Action[]
  /** The scopes its actions' keys work in (ADR 0071, decision 1). */
  scopes: readonly Scope[]
  /** What it gives the Banda menu to find. */
  sources: readonly Source[]
  /** What it shows on the bar, where the look's `[bar]` puts it. */
  bar: readonly Widget[]
  /** What it puts in the Slots of other Apps' things (ADR 0082, decision
   * 8): Git its rows in a Thread's details card, Threads a Thread's Mark
   * in its Pane's header. */
  slots: readonly Filler[]
  /** How it draws kinds of file, wherever a file is shown (ADR 0073,
   * decision 6). */
  previewers: readonly Previewer[]
  /** The web addresses it opens in Banda, as `pulls` a pull request's
   * (ADR 0154, decision 2): a link a Pane follows opens there. */
  links: readonly LinkClaim[]
  /** What the Person can do to one of the Items it lists (ADR 0087,
   * decision 12): its rows in the Thread menu, the Pane menu and the
   * Banda menu, in their order; actions all the same, by a key too. */
  items: readonly ItemAction[]
  /** What the Banda menu looks into of one of its Items as it stands (ADR
   * 0233, decision 4): in place of opening it, as the Question a Task asks,
   * or beside that; none where it leads nowhere. */
  leads?: (item: Listed, project: ProjectId) => Led | undefined
  /** What it draws in the Window's Top layer, over any Pane, when one
   * of its actions asks (`WindowApi.top`): a dialog, as moving a Thread
   * (ADR 0116, decision 7). */
  top: readonly TopPart[]
  /** Its section of Settings (ADR 0016, decision 8; the window's rule 4):
   * its settings files' rows, and what of them it draws itself. Settings
   * shows the Apps' sections in the modules' order. */
  settings?: Section
  /** What of its own goes with `project` as the Project is removed, in
   * words, as "3 Tasks", or "Tasks" where it cannot count them: asked of
   * its own engine part, so the Window's question names no App (the
   * window's rule 4; ADR 0157, decision 7). */
  goesWith?: (engine: Engine, project: ProjectId) => Promise<string>
  /**
   * Runs once the window is up, with what a module may ask of it; what
   * it returns runs when the window goes. How a module that hears the
   * desktop acts on the window, as the browser opens a Pane for a tab an
   * Agent asked for when none shows one.
   */
  start?: (window: WindowApi) => () => void
}

/** Declares a module's window part; each Pane keeps its args' type. */
export function defineModule<
  const P extends readonly Args[],
  View = never,
>(module: {
  id: string
  engine: boolean
  device?: true
  panes?: { readonly [K in keyof P]: PaneKind<P[K]> }
  watches?: readonly Watch[]
  inbox?: Inboxed<View>
  actions?: readonly Action[]
  scopes?: readonly Scope[]
  sources?: readonly Source[]
  bar?: readonly Widget[]
  slots?: readonly Filler[]
  previewers?: readonly Previewer[]
  links?: readonly LinkClaim[]
  items?: readonly ItemAction[]
  leads?: Module["leads"]
  top?: readonly TopPart[]
  settings?: Section
  goesWith?: Module["goesWith"]
  start?: (window: WindowApi) => () => void
}): Module {
  return {
    id: module.id,
    engine: module.engine,
    ...(module.device && { device: module.device }),
    // Each kind checks its own args; the window hands it only the args it
    // kept for it.
    panes: (module.panes ?? []) as unknown as readonly AnyPaneKind[],
    watches: module.watches ?? [],
    ...(module.inbox && { inbox: module.inbox as unknown as Inboxed }),
    actions: module.actions ?? [],
    scopes: module.scopes ?? [],
    sources: module.sources ?? [],
    bar: module.bar ?? [],
    slots: module.slots ?? [],
    previewers: module.previewers ?? [],
    links: module.links ?? [],
    items: module.items ?? [],
    ...(module.leads && { leads: module.leads }),
    top: module.top ?? [],
    ...(module.settings && { settings: module.settings }),
    ...(module.goesWith && { goesWith: module.goesWith }),
    start: module.start,
  }
}
