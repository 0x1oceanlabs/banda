/**
 * A section of Settings (ADR 0016, decision 8), as the Window declares its
 * own and an App its one (`Module.settings`; the window's rule 4). Sections
 * follow what a Person looks for, not the files: a section names its files
 * and the tables of each that it shows, and its rows come from the file's
 * schema: the keys marked a Person's (`x-person`, ADR 0149) are rows, the
 * rest are found by the search and counted in the foot. A row the schema
 * cannot draw well, the section draws itself (decision 4).
 */
import type { ComponentType, ReactNode } from "react"
import type { Engine, ProjectId } from "@banda/contract"
import type { Row, Setting } from "@banda/contract/settings"
import type { LucideIcon } from "lucide-react"
import type { Args, WindowApi } from "./module"
import type { PaneProps, PaneState } from "./pane"

/** A row a section draws itself: the value now, how to set it, and the
 * control the schema would draw, to wrap. What the file's check said as
 * it refused the last `set` shows under the row, and is `refused` here
 * too, for a control that keeps what was typed until `forget`. */
export type CustomRow = ComponentType<{
  row: Row
  setting?: Setting
  set: (value: string) => void
  /** Takes the Person's line out, so the key is Banda's or the theme's. */
  reset: () => void
  control: ReactNode
  refused: readonly string[]
  forget: () => void
}>

/** A file a section shows. */
export type SectionFile = {
  name: string
  /** Its tables the section shows, or its top-level keys, each named by
   * its key's first part; none, the ones no other section takes. */
  tables?: string[]
  /** Its keys the section shows, whole, such as `columns.presets`:
   * those alone of their tables, in this order. */
  keys?: string[]
  /** One heading over all its rows, instead of one for each table. */
  title?: string
  /** What of it the section's Body or Foot draws, not rows: `true`, all
   * it shows (`agents.toml`'s `start`, on each Harness's card, or a whole
   * file, as `keys.toml`); or the keys it draws, and the rest are rows
   * from the schema. */
  drawn?: true | readonly string[]
  /** The rows of a `drawn` file a search finds in the words its Body
   * draws them with, and lands on there. A key the Body draws and no
   * row here names, the search finds in its schema's words. */
  found?: Row[]
  /** They matter only with another machine in `hosts.toml`: with none,
   * the section draws them nowhere, so a search finds none of them. */
  others?: boolean
}

export type Section = {
  /** Its part of a link: `appearance` in `appearance/tile.border`. An App's
   * is the App's id. */
  id: string
  title: string
  icon: LucideIcon
  /** An App's section of who works for the Person: the list has it under
   * Work, with the Projects and the machines, not among the Apps' (ADR
   * 0149, decision 4). */
  work?: boolean
  /** The files its rows are in, its own first: the one it opens, and
   * the one its Body draws. None for Settings files, which lists them. */
  files?: SectionFile[]
  /** What it holds, under its title. */
  about: string
  /** False where one of its rows opens its file, so its heading does
   * not: a function has one door (the window's rule 1). */
  openFile?: false
  /** Whether it shows one machine's part, the one picked under "Settings
   * for": said where its files do not say it. General, Projects and
   * Problems show what a machine's engine keeps, in no file (ADR 0124,
   * principle 9); Machines shows every machine itself. */
  machine?: boolean
  /** Its Body compares the machines side by side (ADR 0203). */
  across?: boolean
  /** What is true of a key on this device's system alone, by key: said
   * after its schema's words, which are every system's. */
  onSystem?: { [key: string]: string }
  /** Its own rows, by key. */
  custom?: { [key: string]: CustomRow }
  /** What it shows instead of its first file's rows; `lit` is the part a
   * link names. */
  Body?: ComponentType<SectionProps>
  /** What it shows under its rows. */
  Foot?: ComponentType<SectionProps>
}

/** How a row writes a settings file: the words of what was wrong, none
 * when it was written. */
export type SettingsWriter = {
  set: (file: string, key: string, value: string) => Promise<string[]>
  reset: (file: string, key: string) => Promise<string[]>
}

/** What a section's own Body and Foot are drawn with. */
export type SectionProps = {
  /** The engine of the machine it shows: this one's, or the machine
   * picked under "Settings for" (ADR 0106, step 5b). */
  engine: Engine
  /** That other machine, by its key in `hosts.toml`; none for this one. */
  on?: string
  /** That other machine's name, as the Window shows it, for the words
   * that say whose a thing is; none for this one. */
  there?: string
  /** Other targets supplied by Settings. Opening an entry selects its
   * machine for the details page and for any Pane opened over it. */
  others?: readonly {
    key: string
    name: string
    remote: boolean
    engine: Engine
    away: boolean
    writer: SettingsWriter
    show: (entry: string) => void
  }[]
  /** The part of it a link names. */
  lit?: string
  /** Runs a window's action for the machine it shows, through the router
   * (ADR 0106, law 3); none in a dialog of the settings. */
  run?: WindowApi["run"]
  /** Whether an action runs for that machine, and why not. */
  runs?: PaneProps<Args>["runs"]
  /** Writes as the section's rows do: a key of the machine's through the
   * engine of the machine it shows, as the Person (ADR 0108, decision 1),
   * where a machine away refuses at once, in its words; the rest to this
   * device's files, which a browser does not write. */
  writer: SettingsWriter
  /** Shows a file of this computer's in its folder, for the Person to
   * open; none for another machine's, which this computer cannot open
   * (ADR 0106, decision 7). */
  reveal?: (file: string) => void
  /** Shows a Pane of `project` over the settings, in a dialog, as the
   * terminal a sign-in runs in: of the window's actions it runs only a
   * link's, which opens in this device's browser. */
  open: (pane: PaneState, project: ProjectId) => void
}
