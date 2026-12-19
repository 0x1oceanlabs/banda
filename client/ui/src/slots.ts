/**
 * Slots (ADR 0082, decision 8; ADR 0087, decision 5): places in one App's
 * thing that other Apps fill, as a file manager asks a provider for a
 * column. A module says in its `slots` what it puts in each, and draws it
 * there with the props the Slot gives; the Slot's owner reads who fills
 * it in one place (`useSlot`) and draws them in the modules' order. Four
 * in v1: a Thread's details card, Threads', which Git and Pulls fill; a Pane's
 * header, the Tiling's, which Threads fills with a Thread's Mark and the
 * Window with another machine's name and icon; a spent account in the
 * limits widget, Harnesses', which Threads fills with the Threads that
 * wait on it; what docks on a Thread's composer, Threads', which the
 * browser fills with a card for each machine's tab of the Task; and a
 * Project's rows in Settings, the Window's, which Threads fills with what
 * the Project does with other Projects' Agents' messages; and the bell's
 * card on the Bar, the Window's, under Quiet, which Notifications fills
 * with the last notices (#4436). Code, until an App's view answers a
 * Tree (V2).
 */
import type { Engine, ProjectId } from "@banda/contract"
import type { Limits } from "@banda/contract/harnesses"
import { type ComponentType, createContext, useContext } from "react"
import type { DetailsProps } from "./components/thread-details"
import type { PaneState } from "./pane"

/**
 * What a Pane's header gives what fills it (ADR 0062, decision 17): the
 * Pane alone, its Project and its args, and where in the header it is
 * drawn. Each draws what it shows of the Pane there, or nothing. An App
 * that shows the Item the Pane shows finds it itself (`useItem`): the
 * header hands no App another's Item (#943).
 */
export type HeaderProps = {
  project: ProjectId
  pane: PaneState
} & (
  | {
      /** At the header's start, in the icon's place of a Pane that shows
       * an Item; or after the Project's name, where the header says where
       * the Pane is, at its end when it names no Project; or in the pill,
       * which is drawn over the Pane's body, not in its header, while the
       * Pane cannot reach the machine it is on: away, stopped or still
       * connecting (ADR 0095, decision 7), or where the Window has
       * something to say of a machine the Pane does reach; or under the
       * words of a Pane whose App its machine's build lacks, "Not on arc
       * yet" (ADR 0120, decision 7). A filler draws nothing at a place
       * it does not know. */
      at: "start" | "project" | "pill" | "absent"
    }
  | {
      /** At the end of the head of a Group's Thread in the card, before
       * its buttons (#2742, row 36): how it stands, in quiet words. The
       * frame draws this place only there. */
      at: "end"
    }
  | {
      /** On the Pane's tile in the Overview, at a size to read. */
      at: "overview"
      /** The Item calls the Person now, as the tile's ring says. */
      calling: boolean
    }
)

/**
 * What a spent account in the limits widget's popover gives what fills it
 * (ADR 0078, decision 7): the account, and the limits read with the clock
 * they were read by, so a filler offers a way on that has room.
 */
export type SpentProps = {
  engine: Engine
  /** The account, by its entry's id. */
  account: string
  limits: readonly Limits[]
  now: number
}

/**
 * What a Thread gives what docks on its composer (ADR 0132, #2030): the
 * Thread, and a way to say which of its Questions the filler draws
 * itself. An App draws there what of its own the Task has that the
 * Person should always see, as the browser a card for each machine's
 * tab; every other draws nothing.
 */
export type DockedProps = {
  /** The session of the Thread's machine. */
  engine: Engine
  project: ProjectId
  /** The Thread, by its id. */
  thread: string
  /** Says the filler draws the Question `ask`, one its own App asked,
   * by its item's id, until the function this returns is called: the
   * Thread draws no drawer for it meanwhile. Said in a layout effect, so
   * the Question is never drawn twice. */
  claim: (ask: string) => () => void
}

/** What a Project's page in Settings gives what fills it: the engine of
 * the machine whose Project it is, and the Project, by its id. A filler
 * draws its rows there, each a `RowFrame`, after the Project's trust and
 * isolation and before the words for its Agents. */
export type ProjectRowsProps = {
  engine: Engine
  project: ProjectId
}

/** What the bell's card on the Bar gives what fills it, under Quiet
 * (#4436): a way to close the card, once what was picked there ran. */
export type BellProps = { close: () => void }

/** Each Slot by its name, with the props it gives what fills it. */
export type SlotProps = {
  /** A Thread's details card (ADR 0034, decision 4): Threads'. */
  "thread.details": DetailsProps
  /** A Pane's header, the pill over its body, and its tile's label in
   * the Overview: the Tiling's. */
  "pane.header": HeaderProps
  /** A spent account in the limits widget: Harnesses'. */
  "limits.account": SpentProps
  /** What docks on a Thread's composer, above its Question: Threads'. */
  "thread.docked": DockedProps
  /** A Project's rows in Settings, after its trust: the Window's. */
  "project.settings": ProjectRowsProps
  /** The bell's card on the Bar, under Quiet: the Window's. */
  "bar.bell": BellProps
}

export type Slot = keyof SlotProps

/** What a module puts in a Slot: drawn there with the Slot's props, after
 * what the modules before it put there. */
export type Filler<S extends Slot = Slot> = {
  [K in S]: {
    /** Dotted, its module's id first: `git.branch`. */
    id: string
    slot: K
    Fill: ComponentType<SlotProps[K]>
    /** It draws nothing for many a thing it is asked about, as a Task
     * that links no pull request: alone, it makes its owner show no
     * place for it. */
    maybe?: true
  }
}[S]

/** What fills each Slot: the modules that run, in their order. A Slot
 * no module fills has none. */
export type Fillers = { readonly [S in Slot]?: readonly Filler<S>[] }

/** What fills each Slot, as the Window gives it to what it draws; none
 * where no Window gives it, as in a test. */
export const Slots = createContext<Fillers>({})

const NONE: readonly never[] = []

/** What fills `slot`, in order: what its owner draws there. */
export function useSlot<S extends Slot>(slot: S): readonly Filler<S>[] {
  return useContext(Slots)[slot] ?? NONE
}
