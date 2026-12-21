/**
 * The settings Pane's sections (ADR 0016, decision 8): the Window's own,
 * which are here, and each App's, which the App declares
 * (`Module.settings`; the window's rule 4), in the modules' order. What a
 * section is, `@banda/ui/settings` says.
 */
import type { Section, SectionFile } from "@banda/ui/settings"
import { aboutOf, type Row, rowsOf, titleOf } from "@banda/contract/settings"
import {
  BellIcon,
  BugIcon,
  Columns3Icon,
  FileCogIcon,
  FoldersIcon,
  KeyboardIcon,
  MonitorSmartphoneIcon,
  PaletteIcon,
  PanelLeftIcon,
  SettingsIcon,
  Share2Icon,
  ShieldIcon,
  TabletSmartphoneIcon,
} from "lucide-react"
import { DevicesSettings } from "../devices/Settings"
import { modules } from "../modules"
import { device } from "../boot"
import { Appearance, ShownLook } from "./Appearance"
import { DRAWN, FOUND, LOOK } from "./appearance-keys"
import { General } from "./General"
import { Keys } from "./Keys"
import { MachinesSettings } from "./MachinesSettings"
import { ProblemsSettings } from "./ProblemsSettings"
import { hasMachinePart } from "./machine-settings"
import { showRows } from "./machines"
import { LinesPerCard, PlaySound } from "./rows"
import { SharingSettings } from "./SharingSettings"
import { SettingsFiles } from "./SettingsFiles"
import { ProjectsSettings } from "./ProjectsSettings"
import { RULES_ROW, Shares, TilingRules, Width } from "./Tiling"

/**
 * Appearance, by whether this device is its machine's `own` window (ADR
 * 0146, decision 4; #2111). The desktop is: the theme's cards and this
 * device's four rows are the Body's (ADR 0100, decision 6), the rest of
 * the file the schema's rows. A browser tab or the phone has no pick: it
 * shows its machine's look, so its section names no file, and with it no
 * row, no search result and no file to open, only whose look it is.
 */
export function appearanceFor(own: boolean): Section {
  const section = {
    id: "appearance",
    title: "Appearance",
    icon: PaletteIcon,
    about: "How Banda looks on this device.",
  }
  if (!own) return { ...section, Body: ShownLook }
  return {
    ...section,
    files: [{ name: LOOK, drawn: DRAWN, found: FOUND }],
    Body: Appearance,
  }
}

export const SECTIONS: Section[] = [
  {
    id: "general",
    title: "General",
    icon: SettingsIcon,
    about: "Banda's engine, its fence, and where its settings files are.",
    machine: true,
    Body: General,
  },
  {
    id: "projects",
    title: "Projects",
    icon: FoldersIcon,
    about:
      "The folders you and your Agents work in. Banda's engine keeps them, not a file.",
    machine: true,
    Body: ProjectsSettings,
  },
  {
    // ADR 0095, decision 9: this machine's machine.toml, which its engine
    // writes, and the other machines of hosts.toml, which main does.
    id: "machines",
    title: "Machines",
    icon: MonitorSmartphoneIcon,
    // sidebar.toml's [machines] shows here alone, in its Show card, and
    // with another machine in hosts.toml.
    files: [
      {
        name: "machine.toml",
        drawn: [
          "name",
          "icon",
          "awake-while-working",
          "awake-plugged-in",
          "awake-until",
          "serve-door",
          "updates",
        ],
      },
      {
        name: "sidebar.toml",
        tables: ["machines"],
        drawn: true,
        found: showRows(),
        others: true,
      },
    ],
    about:
      "Where your Projects and Agents run. Each machine names itself, and every window shows that name.",
    machine: false,
    Body: MachinesSettings,
  },
  {
    // ADR 0124, decision 3: each machine keeps its own devices.
    id: "devices",
    title: "Devices",
    icon: TabletSmartphoneIcon,
    about:
      "Where you sit: each device reaches a machine as you, by its own key.",
    machine: true,
    Body: DevicesSettings,
  },
  // Outside a window, as in tests, the section is the desktop's.
  appearanceFor(typeof window === "undefined" || device.settings.own()),
  {
    // How the Tiling behaves (ADR 0127, decision 4): the Person's, one
    // for every device. What of the columns is this screen's stays in
    // Appearance, in look.toml.
    id: "tiling",
    title: "Tiling",
    icon: Columns3Icon,
    files: [
      // The Flow, and any key the file gains; the rules are the Foot's.
      { name: "tiling.toml", drawn: ["rule"], found: [RULES_ROW] },
      { name: "tiling.toml", tables: ["columns"], title: "Widths" },
    ],
    about: aboutOf("tiling.toml"),
    // The rules' row opens the file, where a rule is written.
    openFile: false,
    custom: {
      "columns.default": Width,
      "columns.alone": Width,
      "columns.presets": Shares,
      "columns.heights": Shares,
    },
    Foot: TilingRules,
  },
  {
    id: "sidebar",
    title: "Sidebar",
    icon: PanelLeftIcon,
    // Five rows in one card, where a table of one row made a card each.
    files: [{ name: "sidebar.toml", title: "" }],
    about: aboutOf("sidebar.toml"),
  },
  {
    id: "sounds",
    title: "Notifications",
    icon: BellIcon,
    files: [{ name: "look.toml", tables: ["sound", "notify"] }],
    about: "Banda's sounds, and how it tells you a Task calls for you.",
    custom: {
      "sound.family": PlaySound,
      "sound.done": PlaySound,
      "sound.asking": PlaySound,
      "sound.failed": PlaySound,
    },
  },
  // Each App's own, as it declares it.
  ...modules.flatMap((module) => module.settings ?? []),
  {
    id: "keys",
    title: "Keys",
    icon: KeyboardIcon,
    files: [{ name: "keys.toml", drawn: true }],
    about:
      "Your keys over Banda's own, as Hyprland's binds: each line a key and the action it runs, or none, so the key goes to the Pane.",
    Body: Keys,
  },
  {
    id: "problems",
    title: "Problems",
    icon: BugIcon,
    about:
      "What broke in Banda itself, kept on the machine it broke on. Sharing sends a report only if you turn it on.",
    machine: true,
    Body: ProblemsSettings,
  },
  {
    id: "sharing",
    title: "Sharing",
    icon: Share2Icon,
    files: [{ name: "sharing.toml", title: "What Banda sends" }],
    about:
      "What Banda sends to its makers, and only what you turn on. It goes to PostHog (US) with a random ID that is not you: no IP, no location, no profile.",
    // The ID and what went, under the switches.
    Foot: SharingSettings,
  },
  {
    // Not `files`: that is the Files App's section above, and a link
    // opens the first section with its id.
    id: "settings-files",
    title: "Settings files",
    icon: FileCogIcon,
    about:
      "Every file Banda reads its settings from, and whether it reads. Edit one by hand and this window follows.",
    Body: SettingsFiles,
  },
]

/** One line of the list of sections (ADR 0149, decision 4): a section, or
 * the few that go together, each a part of its page. */
export type Entry = {
  title: string
  icon: Section["icon"]
  sections: Section[]
}

const sectionBy = (id: string) => SECTIONS.find((s) => s.id === id)!
const one = (id: string): Entry => {
  const section = sectionBy(id)
  return { title: section.title, icon: section.icon, sections: [section] }
}
const several = (
  title: string,
  icon: Section["icon"],
  ...ids: string[]
): Entry => ({ title, icon, sections: ids.map(sectionBy) })

/**
 * Tiling as the new window draws it (ADR 0188; #2742, walk 7): of its
 * file, what it reads: the Agent's set widths, which its Alt+R steps
 * through (`agentStep`), the set heights of the side panel split in two
 * tiles, which its line holds at (`tileStep`, #4201), and the rules, by
 * which the engine places what an Agent opens. The Flow, a new column's
 * width and Stack or Deck are the old window's, which the new one does
 * not draw. Its list has no
 * Tiling (`NAV_NEXT`): the steps and the heights are no rows for a Person
 * (ADR 0149, decision 1), so a search or a link lands here.
 */
const TILING_NEXT: Section = {
  ...sectionBy("tiling"),
  files: [
    {
      name: "tiling.toml",
      keys: ["columns.presets", "columns.heights", "rule"],
      drawn: ["rule"],
      found: [RULES_ROW],
    },
  ],
  about:
    "The Agent's set widths, the side panel's set heights, and the rules by kind of Pane.",
  custom: { "columns.presets": Shares, "columns.heights": Shares },
}

/** The rows the new window's view menu has, in its order (#4241). */
const SIDEBAR_MENU = ["inbox.order", "arcs.tasks", "card"]

/** What the new window's list reads not: Group by is the old window's,
 * and Sort by and Projects order no window reads (#4228). */
const SIDEBAR_UNREAD = ["group", "sort.by", "projects.order"]

/**
 * The Sidebar as the new window draws it (Roma, 2026-12-18; #4241): the
 * rows of its view menu, in their order, and the file's others but what
 * its list reads not, which the search still finds.
 */
const SIDEBAR_NEXT: Section = {
  ...sectionBy("sidebar"),
  files: [
    {
      name: "sidebar.toml",
      title: "",
      keys: [
        ...new Set([
          ...SIDEBAR_MENU,
          ...rowsFor({ name: "sidebar.toml" }).map((row) => row.key),
        ]),
      ].filter((key) => !SIDEBAR_UNREAD.includes(key)),
    },
  ],
  custom: { card: LinesPerCard },
}

/** The sections the new window draws less of, by id. */
const NEXT: ReadonlyMap<string, Section> = new Map(
  [TILING_NEXT, SIDEBAR_NEXT].map((section) => [section.id, section])
)

/** A section as the new window draws it, where it draws less: all of
 * it where a link names a `key` of it the less does not draw, so a link
 * from the old window still shows what it names. */
export function inNext(section: Section, key?: string): Section {
  const less = NEXT.get(section.id)
  if (!less) return section
  const reads = (less.files ?? []).flatMap((file) => file.keys ?? [])
  return key === undefined || reads.includes(key) ? less : section
}

/** The list of sections, in its groups (ADR 0149, decision 4): the
 * window's own; `Work`, who works and where; `Apps`, each App's own, as
 * it declares it; and at the foot, Banda itself. */
export const NAV: { label?: string; foot?: boolean; entries: Entry[] }[] = [
  {
    entries: [
      one("appearance"),
      several("Layout", Columns3Icon, "tiling", "sidebar"),
      one("sounds"),
      one("keys"),
    ],
  },
  {
    label: "Work",
    entries: [
      ...modules
        .flatMap((module) => module.settings ?? [])
        .filter((section) => section.work)
        .map((section) => one(section.id)),
      one("projects"),
      several("Machines", MonitorSmartphoneIcon, "machines", "devices"),
    ],
  },
  {
    label: "Apps",
    entries: modules
      .flatMap((module) => module.settings ?? [])
      .filter((section) => !section.work)
      .map((section) => one(section.id)),
  },
  {
    foot: true,
    entries: [
      several(
        "About & privacy",
        ShieldIcon,
        "general",
        "sharing",
        "problems",
        "settings-files"
      ),
    ],
  },
]

/** The list as the new window draws it: no section it draws only for a
 * search or a link (`TILING_NEXT`). */
export const NAV_NEXT = NAV.map((group) => ({
  ...group,
  entries: group.entries.map((entry) => ({
    ...entry,
    sections: entry.sections.filter((one) => one.id !== TILING_NEXT.id),
  })),
}))

/** The line of the list a section is under, as the window, the new one
 * where `next`, draws it: the two lists have their lines in one order. */
export function entryOf(section: Section, next = false): Entry {
  const lines = (list: typeof NAV) => list.flatMap((group) => group.entries)
  const at = lines(NAV).findIndex((entry) =>
    entry.sections.some((one) => one.id === section.id)
  )
  return lines(next ? NAV_NEXT : NAV)[at]!
}

/** Each section's rows, file by file (ADR 0149, decisions 1 and 2): those
 * it draws in their tables, the `rest`, which its files hold and it does
 * not draw, and the `body`, which its Body or Foot draws itself:
 * what a file says is `drawn`, marked or not. The schemas never
 * change, so once. */
const GROUPS = new Map(
  [...SECTIONS, ...NEXT.values()].map((section) => {
    const parts = (section.files ?? []).map((file) => {
      const own = (row: Row) =>
        file.drawn === true || !!file.drawn?.includes(row.key)
      const rows = rowsFor(file)
      const schema = rows.filter((row) => !own(row))
      return {
        file,
        drawn: schema.filter((row) => row.person),
        rest: schema.filter((row) => !row.person),
        body: rows.filter(own),
      }
    })
    return [
      section,
      {
        groups: parts.flatMap(({ file, drawn }) =>
          file.title === undefined
            ? grouped(drawn)
            : [{ title: file.title, rows: drawn }]
        ),
        body: parts.flatMap(({ file, body }) =>
          body.map((row) => ({ row, others: file.others }))
        ),
        rest: parts.flatMap(({ rest }) => rest),
      },
    ] as const
  })
)

function rowsFor(file: SectionFile): Row[] {
  const taken = SECTIONS.flatMap((s) => s.files ?? [])
    .filter((f) => f.name === file.name)
    .flatMap((f) => f.tables ?? [])
  const rows = rowsOf(file.name)
  if (file.keys)
    return file.keys.flatMap((key) => rows.filter((row) => row.key === key))
  return rows.filter((row) => {
    const table = row.key.split(".")[0]!
    return file.tables ? file.tables.includes(table) : !taken.includes(table)
  })
}

function grouped(rows: Row[]): { title: string; rows: Row[] }[] {
  const groups = new Map<string, Row[]>()
  for (const row of rows) {
    const group = groups.get(row.group)
    if (group) group.push(row)
    else groups.set(row.group, [row])
  }
  return [...groups].map(([group, rows]) => ({
    title: group.split(".").map(titleOf).join(" › "),
    rows,
  }))
}

/** Whether a section shows the part of the machine picked under "Settings
 * for" (ADR 0106, step 5b): as it says, else as one of its files has a
 * part of the machine's. */
export function switches(section: Section): boolean {
  return (
    section.machine ??
    (section.files ?? []).some((file) => hasMachinePart(file.name))
  )
}

/** The file a section opens: its first. */
export function ownFile(section: Section): string | undefined {
  return section.files?.[0]?.name
}

/** A section's rows in their tables. */
export function groupsOf(section: Section): { title: string; rows: Row[] }[] {
  return GROUPS.get(section)?.groups ?? []
}

/** The rows a section's files hold and it does not draw: the search
 * finds them, and its foot says how many (ADR 0149, decisions 2, 3). */
export function restOf(section: Section): Row[] {
  return GROUPS.get(section)?.rest ?? []
}

/** Every row of `sections`, with the words a search looks in. */
const indexOf = (sections: Section[]) =>
  sections.flatMap((section) => {
    const entry = (row: Row, others?: boolean) => ({
      section,
      row,
      others,
      words: `${row.title} ${row.key} ${row.about}`.toLowerCase(),
    })
    // The rows a Body draws in its own words.
    const found = (section.files ?? []).flatMap((file) =>
      (file.found ?? []).map((row) => ({ row, others: file.others }))
    )
    const words = new Set(found.map(({ row }) => row.key))
    return [
      ...groupsOf(section).flatMap((group) =>
        group.rows.map((row) => entry(row))
      ),
      ...restOf(section).map((row) => entry(row)),
      ...found.map(({ row, others }) => entry(row, others)),
      // What a Body draws and says in no words of its own: the schema's.
      ...(GROUPS.get(section)?.body ?? [])
        .filter(({ row }) => !words.has(row.key))
        .map(({ row, others }) => entry(row, others)),
    ]
  })
const INDEX = indexOf(SECTIONS)
const INDEX_NEXT = indexOf(SECTIONS.map((section) => inNext(section)))

/** The rows in any section that say `words`, or whose file that names, as
 * `tiling.toml`; as the window's machines stand: `others`, another machine in `hosts.toml`; `next`, of the
 * sections as the new window draws them. */
export function search(
  words: string,
  others = true,
  next = false
): { section: Section; row: Row }[] {
  const wanted = words.trim().toLowerCase()
  return (next ? INDEX_NEXT : INDEX).filter(
    (entry) =>
      (entry.words.includes(wanted) || entry.row.file === wanted) &&
      (others || !entry.others)
  )
}

/** A link's section and row: `appearance/tile.border`. */
export function parseLink(link: string): { section: Section; key?: string } {
  const [id, key] = link.split("/")
  const section = SECTIONS.find((s) => s.id === id) ?? SECTIONS[0]!
  return { section, key: key || undefined }
}
