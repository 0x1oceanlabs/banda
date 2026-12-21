/**
 * The Tiling as what the Window draws reads it (ADR 0087, decision 11):
 * its workspaces as it draws them, by selector, its port of what the Apps
 * list of its Panes, the workspaces set aside, and the Flow this device
 * shows. The Window's `Kept`
 * gives them, beside the items, the calls and Here, so the Tiling's
 * widgets on the Bar are given the engine and the Projects alone, as
 * every widget is, and act by an action's id (`useRun`). A part that
 * reads the workspaces so is drawn again only as what it selects changes,
 * not on each key that moves the focus.
 */
import type { Aside, Flow, Named as Kept } from "@banda/contract/workspaces"
import { type Readable, useStore } from "@banda/core/react"
import type { LucideIcon } from "lucide-react"
import { createContext, type ReactNode, useCallback, useContext } from "react"
import type { Draft, Label, PaneState } from "@banda/ui/pane"
import { sameNamed } from "./arrange"
import type { Column, Entry, Workspaces } from "./model"
import type { KeptNames } from "./naming"
import { WAITING } from "./unheard"

/** What the Window gives of its Tiling to what it draws. */
export type Tiled = {
  /** The workspaces as the Tiling draws them (`useTiling`), solo and
   * all, which only the Tiling changes. */
  store: Readable<Workspaces>
  /** The workspaces set aside, while they are (ADR 0039, decision 2). */
  aside: Aside | null
  /** The Flow as this device shows it (`flow.ts`): tiling.toml's, and
   * the device's own Solo. */
  flow: Flow
  /** The Pane menu of a Pane by its id, where a list shows the Pane. */
  menus: PaneMenus
  /** What each Pane said it shows, as the engine keeps it (ADR 0143,
   * decision 5). */
  names: Readable<KeptNames>
}

/** The names the engine keeps: none where no Window gives them. */
export const KeptNamesContext = createContext<Readable<KeptNames>>({
  get: () => NO_NAMES,
  subscribe: () => () => {},
})
const NO_NAMES: KeptNames = new Map()

/** The Pane menu of a Pane by its id, where a list shows the Pane, as
 * the sidebar's row (ADR 0143, decision 3): its header's own rows,
 * worked out as it opens. */
export type PaneMenus = (entry: string) => ReactNode

/** The Pane menu where a list shows a Pane: none where no Window gives
 * it. */
export const PaneMenusContext = createContext<PaneMenus>(() => null)

/** The workspaces as the Tiling draws them. Where no Window gives them,
 * as in a test, those it draws while it reads the arrangement. */
export const TilingContext = createContext<Readable<Workspaces>>({
  get: () => WAITING,
  subscribe: () => () => {},
})

/** The workspaces set aside, while they are: none where no Window says
 * so. */
export const AsideContext = createContext<Aside | null>(null)

/** The Flow as this device shows it: the row where no Window says. */
export const FlowContext = createContext<Flow>("row")

/** What a Pane is called and drawn by where it is listed, as the sidebar
 * lists it: its title and quieter detail, as it says them now, else its
 * kind's; its kind's icon; and its Mark and time, while it says them. */
export type Named = Pick<
  Label,
  "title" | "detail" | "mark" | "since" | "progress" | "says"
> & { Icon?: LucideIcon }

/**
 * How the Window names its Panes where they are listed: by what a Pane
 * says it shows, which is its own beside its kind and args for every
 * client to read (ADR 0143, decision 5), else by its kind.
 */
export type Naming = {
  /** The one thing a Pane shows, if it shows one, as an Item's id. */
  shows: (pane: PaneState) => string | null
  /** What a Pane is a draft of, where a list has a line for it. */
  draft: (pane: PaneState) => Draft | null
  /** What each Group of a workspace's `columns` stands with where they
   * are listed, by the Group's id: its owner's row, by its key, as the
   * Window has it now. */
  tasks: (columns: readonly Column[]) => ReadonlyMap<string, string>
  /** What the Pane of `entry` is called now, drawn again only as it says
   * another name: a hook. */
  useNamed: (entry: Pick<Entry, "id" | "pane">) => Named
}

/** The Window's `Naming`: a Pane's kind where no Window says. */
export const NamingContext = createContext<Naming>({
  shows: () => null,
  draft: () => null,
  tasks: () => new Map(),
  useNamed: ({ pane }) => ({ title: pane.kind, detail: null }),
})

/** The Flow as this device shows it (`flow.ts`). */
export function useFlow(): Flow {
  return useContext(FlowContext)
}

/**
 * `select` of the workspaces as the Tiling drew them last, drawn again
 * only as what it selects changes, as `equal` tells, by default when it
 * is another value: a selection made afresh each time, as `pagerStateOf`'s, is
 * told by `sameData`. A `select` made once, not at each drawing, spares
 * React a read.
 */
export function useTiled<S>(
  select: (workspaces: Workspaces) => S,
  equal?: (a: S, b: S) => boolean
): S {
  return useStore(useContext(TilingContext), select, equal)
}

/** What reads the workspaces as the Tiling drew them last, as it is
 * asked: for an act that reads them once, which draws nothing again as
 * they change. */
export function useTiledNow(): () => Workspaces {
  return useContext(TilingContext).get
}

/** What the Pane `id` said it shows, as the engine keeps it for every
 * client (ADR 0143, decision 5), drawn again only as it keeps another:
 * what names a Pane that says nothing here, as one not drawn yet. None,
 * and nothing drawn again, while it is not `wanted`, as while the Pane
 * says its own name here. */
export function useKeptName(id: string, wanted = true): Kept | undefined {
  const select = useCallback(
    (names: KeptNames) => (wanted ? names.get(id) : undefined),
    [id, wanted]
  )
  return useStore(useContext(KeptNamesContext), select, sameKept)
}

const sameKept = (a: Kept | undefined, b: Kept | undefined) => sameNamed(a, b)

/** Every name the engine keeps, by Pane, for a list of them. */
export function useKeptNames(): KeptNames {
  return useStore(useContext(KeptNamesContext), same)
}

const same = <T>(value: T) => value

/** Whether a part over the Panes keeps the keys from the Pane `entry`
 * (#4563): the Window's Top layer says it (`top.held`); with none,
 * nothing is held. */
export type KeysHeld = {
  held: (entry: string) => boolean
  subscribe: (listener: () => void) => () => void
}
export const KeysHeldContext = createContext<KeysHeld>({
  held: () => false,
  subscribe: () => () => {},
})
