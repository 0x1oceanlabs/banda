import { readFileSync } from "node:fs"
import { join } from "node:path"
import { describe, expect, test, vi } from "vitest"
import type { ProjectId, ProjectSummary } from "@banda/contract"
import type { Listed } from "@banda/ui/pane"
import type { Action, MenuAct, MenuRow, Source } from "@banda/ui/module"
import { viewsSource } from "../sidebar"
import {
  actionRows,
  actionsSource,
  keySheet,
  sheetRows,
} from "../actions/source"
import { onThisDevice } from "../settings/write"
import { schemesIn, themeRow, themesIn } from "../theme/source"
import type { Shell } from "../window/actions"
import {
  nowRows,
  projectRows,
  projectsSource,
  tasksSource,
  taskRows,
} from "../window/sources"
import {
  actsOf,
  back,
  branchName,
  chipsOf,
  type Branch,
  type Choice,
  type Found,
  isBranch,
  isOwn,
  menuOf,
  openingOf,
  settingsLinkOf,
  type Sources,
} from "./menu"
import { chosenAt, FIRST, ranked } from "./rank"
import {
  addRows,
  endingIn,
  isPathField,
  lookedAt,
  machinesOn,
  onIn,
  restarted,
  SOURCE_ORDER,
  trustBranch,
  wordsIn,
} from "./add"

const thread = (id: string, title: string, more: Partial<Listed> = {}) =>
  ({
    id,
    title,
    mark: "idle",
    changed: 0,
    pane: { kind: "agents.task", args: { thread: id } },
    ...more,
  }) as Listed

const lists = {
  s1: [
    thread("t1", "Fix the login form", { changed: 1, said: "the button" }),
    thread("t2", "hello from claude", { changed: 3 }),
    thread("t3", "slow hello", { changed: 2, mark: "done" }),
  ],
}
const projects = [
  { id: "s1", name: "banda", folder: "/home/r/banda" },
] as unknown as ProjectSummary[]
const action = (
  id: string,
  title: string,
  section = "Banda"
): Action<Shell> => ({ id, title, section, run: () => {} })
// The two an App says are usual, as the agents' and the browser's do.
const actions = [
  { ...action("task.new", "New Task", "Tasks"), usual: true as const },
  { ...action("browser.new", "New browser", "Panes"), usual: true as const },
  action("sidebar.toggle", "Show or hide the sidebar", "Tasks"),
]

const sources = {
  found: [],
  weight: () => 0,
} satisfies Sources

const row = (id: string, title: string, acts?: MenuAct[]): MenuRow => ({
  id,
  title,
  run: () => {},
  acts,
})

const themeNow = {
  theme: "platform",
  label: "Banda",
  mode: "system" as const,
  both: true,
}

/** The branch a source is, shown alone, and what it found there. */
const alone = (id: string, rows: readonly MenuRow[]) => {
  const source: Source = { id, label: id, sift: Infinity, Find: () => null }
  const inside: Branch = { kind: "inside", id, source }
  return [inside, { found: [{ ...source, rows }] }] as const
}

/** What the sources find, as they would: the Tasks and the Projects,
 * files under their heading, then New Thread and the web with none. */
const foundFor = (words: string, entered?: ProjectId): Found[] => [
  {
    ...tasksSource,
    rows:
      words || entered
        ? taskRows(lists, { entered, projects, now: 10 })
        : nowRows(
            {
              turn: [
                { project: projects[0], listed: lists.s1[2], stand: "turn" },
              ],
              projects: [],
              working: [],
              rest: [],
            },
            { projects, now: 10 }
          ),
  },
  { ...projectsSource, rows: entered ? [] : projectRows(projects) },
  { id: "files.find", label: "Files", rows: [] },
  {
    id: "agents.ask",
    label: "",
    rows:
      words || entered
        ? [
            row(
              entered ? `agents.ask.${entered}` : "agents.ask",
              words ? `ask: ${words}` : "ask here",
              [
                { title: "Start on Claude Code", run: () => {} },
                { title: "Start on Codex", run: () => {} },
              ]
            ),
          ]
        : [],
  },
  {
    id: "browser.web",
    label: "",
    rows: words && !entered ? [row("browser.web", `web: ${words}`)] : [],
  },
]

function nameOf(row: Choice): string {
  switch (row.kind) {
    case "ask":
      return ["ask:", row.words, row.project && `in ${row.project}`]
        .filter(Boolean)
        .join(" ")
    case "found":
      return row.row.chosen ? `${row.row.title} ✓` : row.row.title
    case "add":
    case "source":
    case "locate":
    case "inside":
    case "trust":
      return branchName(row)
    case "adding":
      return "name" in row.how
        ? `create ${row.how.name}`
        : "locate" in row.how
          ? `locate ${row.how.folder}`
          : `${row.how.create ? "create & add" : "add"} ${row.how.folder}`
    case "answer":
      return `${row.answer.title.toLowerCase()} ${row.how.folder}`
    case "folder":
      return row.up ? `.. ${row.path}` : row.path
    case "phrase":
    case "here":
    case "landing":
    case "vouch":
      return `${row.kind} ${branchName(row)}`
    case "backup":
      return `file ${row.path}`
    case "restore":
      return row.how ? `restore ${row.id}` : "cancel"
  }
}

type More = Partial<Sources> & {
  /** The Window's actions, in place of the few above. */
  actions?: readonly Action<Shell>[]
  /** A device with no pick of a theme has no row of it. */
  themed?: false
}

/** The menu for `words` at its root, at the key sheet, or `inside` a
 * branch, with what its sources find: the actions' last under a heading. */
const menuFor = (
  words: string,
  at: "root" | "actions" = "root",
  inside?: Branch,
  { actions: all = actions, themed, found, ...more }: More = {}
) => {
  const into = inside?.kind === "inside" ? inside.source.project : undefined
  const listed = [
    { actions: all, binds: [] },
    themed === false ? [] : [themeRow(themeNow)],
    words !== "",
  ] as const
  return menuOf({
    words,
    inside:
      inside ??
      (at === "actions"
        ? { kind: "inside", id: keySheet.id, source: keySheet }
        : undefined),
    sources: {
      ...sources,
      found: [
        ...(found ?? foundFor(words, into)),
        { ...actionsSource, rows: into ? [] : actionRows(...listed) },
        { ...keySheet, rows: sheetRows(...listed) },
      ].filter((one) => one.id !== keySheet.id || at === "actions"),
      ...more,
    },
  })
}

// ADR 0120, decision 1: the one door asks where first.
const machines = machinesOn([
  {
    named: { name: "This machine", icon: "desktop" },
    projects: 2,
    away: false,
  },
  {
    host: "arc",
    named: { name: "arc", icon: "server" },
    projects: 1,
    away: false,
  },
  {
    host: "devbox",
    named: { name: "devbox", icon: "server" },
    projects: 0,
    away: false,
  },
  {
    host: "mini",
    named: { name: "mini", icon: "desktop" },
    projects: 3,
    away: true,
  },
])

const labels = (...args: Parameters<typeof menuFor>) =>
  menuFor(...args).map((group) => [group.label, group.rows.map(nameOf)])

test("a row chosen by hand alone is chosen only as the very row picked, wherever it stands", () => {
  const found = (row: MenuRow): Choice => ({ kind: "found", id: row.id, row })
  const plain = found(row("action:a", "A"))
  const byHand = found({ ...row("action:b", "B"), byHand: true })
  expect(chosenAt([], FIRST)).toBe(-1)
  expect(chosenAt([plain, byHand], FIRST)).toBe(0)
  expect(chosenAt([byHand, plain], FIRST)).toBe(-1)
  expect(chosenAt([byHand, plain], { index: 0, id: byHand.id })).toBe(0)
  // The sources found less, and it came where another row was picked.
  expect(chosenAt([plain, byHand], { index: 1, id: "action:c" })).toBe(-1)
  expect(chosenAt([plain, byHand], { index: 5, id: "action:c" })).toBe(-1)
  expect(chosenAt([byHand, plain], { index: 1, id: "action:c" })).toBe(1)
  // They found more, and the row picked went down: it stays the one.
  expect(chosenAt([byHand, plain], { index: 0, id: plain.id })).toBe(1)
})

test("while the home folder is read, no folder of the path before stands under it", () => {
  const inside = { kind: "source", id: "s", source: "folder" } as const
  const before = {
    partial: "~/code/",
    parent: "/home/ann/code",
    exists: true,
    entries: [{ name: "app", path: "/home/ann/code/app" }],
  }
  expect(addRows(inside, "~/", before).map(({ id }) => id)).toEqual(["adding"])
  const read = { ...before, partial: "~/", parent: "/home/ann" }
  expect(addRows(inside, "~/", read).map(({ id }) => id)).toEqual([
    "adding",
    "folder:..",
    "folder:app",
  ])
})

test("the home folder is added only by choosing it: the first folder in it is picked, and none while they are read", () => {
  const rowsAt = (folder: string, names: string[]): Choice[] => [
    { kind: "adding", id: "adding", how: { folder, create: false } },
    { kind: "folder", id: "folder:..", name: "..", path: "/home/", up: true },
    ...names.map((name): Choice => ({
      kind: "folder",
      id: `folder:${name}`,
      name,
      path: `${folder}${name}/`,
    })),
  ]
  for (const home of ["~", "~/"]) {
    expect(chosenAt(rowsAt(home, ["code", "docs"]), FIRST)).toBe(2)
    expect(chosenAt(rowsAt(home, []), FIRST)).toBe(-1)
    const chosen = { index: 0, id: "adding" }
    expect(chosenAt(rowsAt(home, ["code"]), chosen)).toBe(0)
  }
  for (const typed of [
    "~/code/",
    "/home/ann/",
    "/home/shared",
    "/Users/Shared",
  ])
    expect(chosenAt(rowsAt(typed, ["app"]), FIRST)).toBe(0)
  const locate: Choice = {
    kind: "adding",
    id: "adding",
    how: { locate: "p" as ProjectId, folder: "~/" },
  }
  expect(chosenAt([locate], FIRST)).toBe(0)
})

describe("the Banda menu", () => {
  test("empty, it shows what calls the Person, then what is used most", () => {
    expect(labels("")).toEqual([
      ["Needs you", ["slow hello"]],
      [
        "Suggested",
        ["New Task", "New browser", "Show or hide the sidebar", "Theme"],
      ],
    ])
  })

  test("empty, it offers the Actions the Apps say are usual, in their order, before the window's own, and names none itself", () => {
    const more = {
      actions: [
        action("pane.new", "New Pane", "Panes"),
        action("notes.find", "Find a note", "Panes"),
        { ...action("notes.new", "New note", "Panes"), usual: true as const },
        ...actions,
      ],
    }
    expect(labels("", "root", undefined, more).at(-1)).toEqual([
      "Suggested",
      [
        "New note",
        "New Task",
        "New browser",
        "New Pane",
        "Show or hide the sidebar",
        "Theme",
      ],
    ])
    // With its App off, an action is not there to offer.
    const off = { actions: actions.filter((one) => one.id !== "browser.new") }
    expect(labels("", "root", undefined, off).at(-1)).toEqual([
      "Suggested",
      ["New Task", "Show or hide the sidebar", "Theme"],
    ])
  })

  test("empty, it offers what the bar's logo and the sidebar's foot did: the sidebar shown or hidden, the key sheet and the theme (ADR 0098, decision 21)", () => {
    const keys = action("menu.keys", "Every action and its key")
    const more = { actions: [...actions, keys] }
    expect(labels("", "root", undefined, more).at(-1)).toEqual([
      "Suggested",
      [
        "New Task",
        "New browser",
        "Show or hide the sidebar",
        "Every action and its key",
        "Theme",
      ],
    ])
    expect(labels("theme")).toEqual([
      ["Results", ["Theme"]],
      ["Use these words", ["ask: theme", "web: theme"]],
    ])
  })

  test("typed into, it finds Threads, Projects and Actions, then what the sources find with no heading", () => {
    expect(labels("hello")).toEqual([
      ["Results", ["hello from claude", "slow hello"]],
      ["Use these words", ["ask: hello", "web: hello"]],
    ])
    expect(labels("ban")).toEqual([
      ["Results", ["banda"]],
      ["Use these words", ["ask: ban", "web: ban"]],
    ])
    expect(labels("new")).toEqual([
      ["Results", ["New Task", "New browser"]],
      ["Use these words", ["ask: new", "web: new"]],
    ])
  })

  test("what a source looks up elsewhere stands after what the menu found, and moves none of it; Tab lists its acts", () => {
    const open = { title: "Open", key: { code: "Enter" }, run: () => {} }
    const copy = { title: "Copy path", run: () => {} }
    const found: Found[] = [
      {
        id: "agents.file",
        label: "Files",
        rows: [row("agents.file.s1.src/new.ts", "new.ts", [open, copy])],
      },
      { id: "other.file", label: "Files", rows: [row("other.file.a", "a")] },
      { id: "agents.ask", label: "", rows: [row("agents.ask", "ask: new")] },
    ]
    expect(labels("new", "root", undefined, { found })).toEqual([
      ["Results", ["New Task", "New browser", "new.ts", "a"]],
      ["Use these words", ["ask: new"]],
    ])
    const file = menuFor("new", "root", undefined, { found })[0].rows[2]
    expect(actsOf(file).map((act) => act.title)).toEqual(["Open", "Copy path"])
    expect(actsOf(file)[0].key).toEqual({ code: "Enter" })
  })

  test("an action run by its id alone is not listed", () => {
    const opens = {
      ...action("browser.open", "Open in a browser"),
      unlisted: true as const,
    }
    const more = { actions: [...actions, opens] }
    expect(labels("open", "root", undefined, more)).toEqual([
      ["Use these words", ["ask: open", "web: open"]],
    ])
    expect(
      labels("", "actions", undefined, more).flatMap(([, rows]) => rows)
    ).not.toContain("Open in a browser")
  })

  test("what is chosen often and lately ranks first among equals, and leads the empty Actions", () => {
    const weight = (id: string) =>
      ({ "action:browser.new": 4, "action:sidebar.toggle": 1 })[id] ?? 0
    expect(labels("new", "root", undefined, { weight })[0]).toEqual([
      "Results",
      ["New browser", "New Task"],
    ])
    expect(labels("", "root", undefined, { weight }).at(-1)).toEqual([
      "Suggested",
      ["New browser", "Show or hide the sidebar", "New Task", "Theme"],
    ])
  })

  test("what is chosen often pushes out T3 Code's rows, never the toggle, the key sheet or the theme", () => {
    const all = [
      ...actions,
      action("pane.new", "New Pane", "Panes"),
      action("calls.answer", "Answer the call", "Tasks"),
      action("overview.toggle", "Overview", "Workspaces"),
      action("menu.keys", "Every action and its key"),
      action("settings.open", "Settings"),
    ]
    const weight = (id: string) =>
      ({
        "action:overview.toggle": 3,
        "project.add": 2,
        "action:settings.open": 1,
      })[id] ?? 0
    expect(
      labels("", "root", undefined, { actions: all, weight }).at(-1)
    ).toEqual([
      "Suggested",
      [
        "Overview",
        "Add Project",
        "Settings",
        "New Task",
        "New browser",
        "Show or hide the sidebar",
        "Every action and its key",
        "Theme",
      ],
    ])
  })

  test("a Thread is found by what it was asked too", () => {
    expect(labels("button")[0]).toEqual(["Results", ["Fix the login form"]])
  })

  test("opened at its Actions, it is the key sheet: every action by section, and no more", () => {
    expect(labels("", "actions")).toEqual([
      ["Tasks", ["New Task", "Show or hide the sidebar"]],
      ["Panes", ["New browser"]],
      ["Banda", ["Add Project", "Theme"]],
    ])
    expect(labels("side", "actions")).toEqual([
      ["Actions", ["Show or hide the sidebar"]],
    ])
  })

  test("the key sheet folds a family into one row, which it goes into; a search finds each", () => {
    const go = (n: number): Action<Shell> => ({
      ...action(`workspace.go-${n}`, `Go to workspace ${n}`, "Workspaces"),
      family: "Go to a workspace",
    })
    const more = { actions: [...actions, go(1), go(2), go(3)] }
    expect(labels("", "actions", undefined, more).at(-2)).toEqual([
      "Workspaces",
      ["Go to a workspace"],
    ])
    const family = menuFor("", "actions", undefined, more)
      .flatMap((group) => group.rows)
      .find((row) => row.id === "family:Go to a workspace")
    expect(family).toMatchObject({
      row: { inside: { label: "Go to a workspace" } },
    })
    expect(labels("workspace 2", "actions", undefined, more)).toEqual([
      ["Actions", ["Go to workspace 2"]],
    ])
  })

  test("its rows run in the order the list shows", () => {
    const groups = menuFor("hello")
    expect(groups.flatMap((g) => g.rows).map((row) => row.id)).toEqual([
      "thread:s1:t2",
      "thread:s1:t3",
      "agents.ask",
      "browser.web",
    ])
  })
})

describe("its branches and acts", () => {
  const [project] = openingOf("project.s1", projects, [projectsSource]).path
  test("a Project holds a new Thread there, then its Threads", () => {
    expect(labels("", "root", project)).toEqual([
      ["", ["ask here"]],
      ["Tasks", ["slow hello", "hello from claude", "Fix the login form"]],
    ])
    expect(labels("form", "root", project)).toEqual([
      ["", ["ask: form"]],
      ["Results", ["Fix the login form"]],
    ])
  })

  test("a Project's rows are not cut as a search's are", () => {
    const many = Array.from({ length: 12 }, (_, n) =>
      row(`thread:s1:n${n}`, `Task ${n}`)
    )
    const found = [{ ...tasksSource, rows: many }]
    const shown = (inside?: Branch) =>
      menuFor("task", "root", inside, { found, actions: [] })[0].rows.length
    expect(shown()).toBe(8)
    expect(shown(project)).toBe(12)
  })

  test("the menu and key sheet leave layout to the sidebar's View control (#3957)", () => {
    for (const rows of [labels("view"), labels("", "actions")])
      expect(rows.flat(2)).not.toContain("Sidebar view")
  })

  test("the theme holds its schemes, the one in force ticked, then Themes…", () => {
    const theme = alone("theme", schemesIn(themeNow))
    expect(labels("", "root", ...theme)).toEqual([
      ["", ["Light", "Dark", "As the system ✓", "Themes…"]],
    ])
    expect(labels("dar", "root", ...theme)).toEqual([["", ["Dark"]]])
    // A theme with one scheme has nothing to switch to.
    const night = { theme: "night", mode: "dark" as const, both: false }
    expect(labels("", "root", ...alone("theme", schemesIn(night)))).toEqual([
      ["", ["Themes…"]],
    ])
  })

  test("a device with no pick of a theme is offered none: not at the root, not on the key sheet, not by its words (ADR 0146, decision 4)", () => {
    const none = { themed: false as const }
    expect(labels("", "root", undefined, none)[1]).toEqual([
      "Suggested",
      ["New Task", "New browser", "Show or hide the sidebar"],
    ])
    expect(
      labels("theme", "root", undefined, none).flatMap(([, rows]) => rows)
    ).not.toContain("Theme")
    expect(labels("theme").flatMap(([, rows]) => rows)).toContain("Theme")
    const sheet = labels("", "actions", undefined, none)
    expect(sheet.find(([label]) => label === "Banda")).toEqual([
      "Banda",
      ["Add Project"],
    ])
  })

  test("Themes… holds this device's, Banda's pairs, Omarchy's with a current one, then each listed, the one look.toml names ticked, each name once", async () => {
    const themes = alone("theme.themes", themesIn(themeNow, []))
    expect(labels("", "root", ...themes)).toEqual([
      ["", ["This device's ✓", "Banda", "Banda macOS"]],
    ])
    // As `banda look themes` lists them: a theme of both by its schemes.
    const banda = (name: string, mode: "light" | "dark") => ({
      name,
      mode,
      origin: "banda" as const,
    })
    const listed = alone(
      "theme.themes",
      themesIn(themeNow, [
        banda("banda-light", "light"),
        banda("banda-dark", "dark"),
        banda("macos-light", "light"),
        banda("macos-dark", "dark"),
        {
          name: "omarchy",
          mode: "dark" as const,
          origin: "current" as const,
        },
        { name: "banda", mode: "light" as const, origin: "yours" as const },
        { name: "nord", mode: "dark" as const, origin: "yours" as const },
      ])
    )
    expect(labels("", "root", ...listed)).toEqual([
      [
        "",
        ["This device's ✓", "Banda", "Banda macOS", "Banda Omarchy", "nord"],
      ],
    ])
    const nord = menuFor("nord", "root", ...listed)[0].rows[0]
    if (nord.kind !== "found") throw new Error("not a source's row")
    expect(nord).toMatchObject({
      id: "look.theme.nord",
      row: { aside: "dark" },
    })
    // The menu stays, and says which is in force now.
    const set = vi.spyOn(onThisDevice, "set").mockResolvedValue([])
    expect(await nord.row.here?.()).toBe("nord now")
    expect(set).toHaveBeenCalledWith("look.toml", "theme", '"nord"')
    set.mockRestore()
    // What it has finds it too, as before.
    expect(labels("mac's", "root", ...listed)).toEqual([["", ["Banda macOS"]]])
  })

  test("an act with a key counts as its row, chosen; another as itself", () => {
    const task = menuFor("").at(0)!.rows[0]
    const ids = actsOf(task).map((act) => [act.title, act.row.id])
    expect(ids.slice(0, 4)).toEqual([
      ["Open", "thread:s1:t3"],
      ["Open beside", "thread:s1:t3"],
      ["Look inside", "thread:s1:t3:Look inside"],
      ["Later…", "thread:s1:t3:Later…"],
    ])
  })

  test("Tab on New Thread lists what its source says: each Harness", () => {
    const ask = menuFor("x").at(-1)!.rows[0]
    expect(actsOf(ask).map((act) => act.title)).toEqual([
      "Start on Claude Code",
      "Start on Codex",
    ])
  })
})

describe("Add Project (ADR 0026)", () => {
  test("a path typed again over the field's start takes its place", () => {
    expect(restarted("~/~/code/app")).toBe("~/code/app")
    expect(restarted("~//home/roma/x")).toBe("/home/roma/x")
    expect(restarted("~/code/app")).toBe("~/code/app")
    expect(restarted("~/")).toBe("~/")
  })

  const add: Branch = { kind: "add", id: "project.add" }
  const way = (source: "new" | "folder"): Branch => ({
    kind: "source",
    id: `project.add.${source}`,
    source,
  })
  const browsed = (
    partial: string,
    parent: string,
    exists: boolean,
    ...names: string[]
  ) => ({
    partial,
    parent,
    exists,
    entries: names.map((name) => ({ name, path: `${parent}/${name}` })),
  })

  test("it is an Action, and lists its ways", () => {
    expect(labels("add pr")).toContainEqual(["Results", ["Add Project"]])
    expect(labels("", "root", add)).toEqual([
      ["", ["New Project", "Local folder", "From a backup file"]],
    ])
    expect(labels("local", "root", add)).toEqual([["", ["Local folder"]]])
  })

  const onDevbox: Branch = {
    kind: "add",
    id: "project.add@devbox",
    on: machines[2],
  }

  test("with other machines it asks where first, then lists its ways there", () => {
    expect(machines.map((one) => [one.name, one.about])).toEqual([
      ["This machine", "this machine · 2 Projects"],
      ["arc", "1 Project"],
      ["devbox", "no Projects yet"],
      ["mini", "away"],
    ])
    expect(labels("", "root", add, { machines })).toEqual([
      ["", ["on This machine", "on arc", "on devbox", "on mini"]],
    ])
    expect(labels("dev", "root", add, { machines })).toEqual([
      ["", ["on devbox"]],
    ])
    expect(labels("", "root", onDevbox, { machines })).toEqual([
      [
        "",
        ["New Project on devbox", "Folder on devbox", "Backup file on devbox"],
      ],
    ])
    // This machine's ways are as they were.
    const here: Branch = { kind: "add", id: "project.add@", on: machines[0] }
    expect(labels("", "root", here, { machines })).toEqual([
      ["", ["New Project", "Local folder", "From a backup file"]],
    ])
    expect(onIn([add, onDevbox, way("folder")])?.host).toBe("devbox")
    expect(onIn([add, way("folder")])).toBeUndefined()
  })

  test("a window that reaches no other machine asks nothing", () => {
    expect(
      machinesOn([
        {
          named: { name: "This machine", icon: "desktop" },
          projects: 2,
          away: false,
        },
      ])
    ).toEqual([])
  })

  test("a new Project is made from the name typed", () => {
    expect(labels("", "root", way("new"))).toEqual([])
    expect(labels(" Work ", "root", way("new"))).toEqual([
      ["", ["create Work"]],
    ])
  })

  test("a folder is added, or made and added, then the folders that fit, as typed", () => {
    const home = browsed("~/co", "/home/r", false, "code", "colors")
    expect(labels("~/co", "root", way("folder"), { browsed: home })).toEqual([
      ["", ["create & add ~/co", ".. /home/", "~/code/", "~/colors/"]],
    ])
    const deeper = browsed("~/code/a", "/home/r/code", false, "app")
    expect(
      labels("~/code/a", "root", way("folder"), { browsed: deeper })
    ).toEqual([["", ["create & add ~/code/a", ".. ~/", "~/code/app/"]]])
    const there = browsed("/srv/www/", "/srv/www", true)
    expect(
      labels("/srv/www/", "root", way("folder"), { browsed: there })
    ).toEqual([["", ["add /srv/www/", ".. /srv/"]]])
    const root = browsed("/", "/", true)
    expect(labels("/", "root", way("folder"), { browsed: root })).toEqual([
      ["", ["add /"]],
    ])
  })

  test("a missing Project's folder is located from where it was, once the path is a folder", () => {
    const gone = {
      ...projects[0],
      id: "s2",
      name: "old",
      folder: "/home/r/old",
      missing: true,
    }
    const { path, words } = openingOf(
      "project.locate.s2",
      [gone],
      [projectsSource]
    )
    expect(path).toEqual([
      { kind: "locate", id: "project.locate.s2", project: gone },
    ])
    expect(words).toBe("/home/r/")
    const locate: Branch = {
      kind: "locate",
      id: "project.locate.s2",
      project: gone,
    }
    const moved = browsed("/home/r/new", "/home/r", true, "new")
    expect(labels("/home/r/new", "root", locate, { browsed: moved })).toEqual([
      ["", ["locate /home/r/new", ".. /home/", "/home/r/new/"]],
    ])
    const nowhere = browsed("/home/r/nope", "/home/r", false)
    expect(
      labels("/home/r/nope", "root", locate, { browsed: nowhere })
    ).toEqual([["", [".. /home/"]]])
  })

  test("a path not yet read is added, not made", () => {
    const before = browsed("~/c", "/home/r", false, "code")
    expect(
      labels("~/co", "root", way("folder"), { browsed: before })[0][1][0]
    ).toBe("add ~/co")
  })

  test("a folder on disk, there or to be made, is looked at before it is added; a name or a locate is not", () => {
    const there = { folder: "~/code/widget", create: false }
    expect(lookedAt(there)).toBe(there)
    const made = { folder: "~/code/widget/packages/new", create: true }
    expect(lookedAt(made)).toBe(made)
    expect(lookedAt({ ...there, trusted: false })).toBe(undefined)
    expect(lookedAt({ name: "Work" })).toBe(undefined)
    expect(lookedAt({ locate: "s1" as never, folder: "/x" })).toBe(undefined)
  })

  test("a folder that looks foreign asks in the menu: Not yet first, as Enter takes it, then Trust", () => {
    const foreign = {
      foreign: true,
      why: [{ kind: "holds" as const, name: ".claude" }],
    }
    const ask = trustBranch(
      { folder: "~/code/widget/", create: false },
      foreign
    )
    expect(isBranch(ask)).toBe(true)
    expect(branchName(ask)).toBe("widget")
    expect(labels("", "root", ask)).toEqual([
      ["", ["not yet ~/code/widget/", "trust ~/code/widget/"]],
    ])
    const [notYet, trust] = menuFor("", "root", ask)[0].rows
    expect(isOwn(notYet) && isOwn(trust)).toBe(true)
    expect(notYet).toMatchObject({
      kind: "answer",
      answer: { title: "Not yet" },
      how: { folder: "~/code/widget/", create: false, trusted: false },
    })
    expect(trust).toMatchObject({
      kind: "answer",
      answer: { title: "Trust" },
      how: { trusted: true },
    })
    // Typing finds one answer by its words.
    expect(labels("tru", "root", ask)).toEqual([["", ["trust ~/code/widget/"]]])
  })

  test("a folder to be made answers as it is made", () => {
    const ask = trustBranch(
      { folder: "~/code/widget/new", create: true },
      { foreign: true, why: [{ kind: "holds", name: ".claude" }] }
    )
    expect(menuFor("", "root", ask)[0].rows).toMatchObject([
      { how: { folder: "~/code/widget/new", create: true, trusted: false } },
      { how: { folder: "~/code/widget/new", create: true, trusted: true } },
    ])
  })

  const restoring = {
    from: "/home/r/Downloads/atlas.banda",
    opening: { key: "k" },
    peeked: {
      name: "atlas",
      made_at: Date.UTC(2026, 11, 12),
      folder: "/home/r/Banda/atlas",
      here: false,
    },
  }

  test("a Project's file is found by its path, beside the folders, and chosen opens", () => {
    const file: Branch = {
      kind: "source",
      id: "project.add.file",
      source: "file",
    }
    expect(isPathField(file) && endingIn(file)).toBe("banda")
    expect(endingIn(way("folder"))).toBeUndefined()
    const downloads = {
      partial: "~/Downloads/",
      parent: "/home/r/Downloads",
      exists: true,
      entries: [
        {
          name: "atlas.banda",
          path: "/home/r/Downloads/atlas.banda",
          size: 184e6,
          modified: 1,
        },
        { name: "invoices", path: "/home/r/Downloads/invoices" },
      ],
    }
    expect(
      labels("~/Downloads/", "root", file, { browsed: downloads })
    ).toEqual([
      [
        "",
        [
          ".. ~/",
          "file /home/r/Downloads/atlas.banda",
          "~/Downloads/invoices/",
        ],
      ],
    ])
    // A file's name typed: Enter opens it, not the folder above.
    const typed = { ...downloads, partial: "~/Downloads/atl" }
    typed.entries = typed.entries.slice(0, 1)
    expect(labels("~/Downloads/atl", "root", file, { browsed: typed })).toEqual(
      [["", ["file /home/r/Downloads/atlas.banda", ".. ~/"]]]
    )
  })

  test("a file's steps: the phrase, a copy where its Project is here, its folder, then its trust", () => {
    const here: Branch = {
      kind: "here",
      id: "project.add.here",
      how: { ...restoring, peeked: { ...restoring.peeked, here: true } },
    }
    expect(labels("", "root", here)).toEqual([
      ["", ["restore restore.copy", "cancel"]],
    ])
    const [copy] = menuFor("", "root", here)[0].rows
    expect(copy).toMatchObject({ how: here.how })
    const landing: Branch = {
      kind: "landing",
      id: "project.add.landing",
      how: restoring,
    }
    expect(wordsIn([add, landing])).toBe("~/Banda/atlas")
    const atlas = {
      partial: "/home/r/Banda/atlas",
      parent: "/home/r/Banda",
      exists: false,
      entries: [],
    }
    expect(
      menuFor("/home/r/Banda/atlas", "root", landing, { browsed: atlas })[0]
        .rows[0]
    ).toMatchObject({
      kind: "restore",
      id: "restore.here",
      how: { folder: "/home/r/Banda/atlas" },
      create: true,
    })
    const vouch: Branch = {
      kind: "vouch",
      id: "project.add.vouch",
      how: { ...restoring, folder: "/home/r/Banda/atlas" },
    }
    expect(menuFor("", "root", vouch)[0].rows).toMatchObject([
      { id: "restore.not-yet", how: { trusted: false } },
      { id: "restore.trust", how: { trusted: true } },
    ])
    // What is typed finds its answer, as the folder's question does.
    expect(menuFor("trust", "root", vouch)[0].rows).toMatchObject([
      { id: "restore.trust" },
    ])
    expect(menuFor("cancel", "root", here)[0].rows).toMatchObject([
      { id: "restore.cancel" },
    ])
  })

  test("no row of a file's steps is named by the phrase, and ⌫ takes the phrase with its step", () => {
    const file: Branch = {
      kind: "source",
      id: "project.add.file",
      source: "file",
    }
    const phrase: Branch = {
      kind: "phrase",
      id: "project.add.phrase",
      from: restoring.from,
    }
    const how = { ...restoring, opening: { phrase: "orbit canal velvet" } }
    const landing: Branch = { kind: "landing", id: "project.add.landing", how }
    const vouch: Branch = {
      kind: "vouch",
      id: "project.add.vouch",
      how: { ...how, folder: "/home/r/Banda/atlas" },
    }
    const ids = [landing, vouch].flatMap(
      (inside) =>
        menuFor("", "root", inside)[0]?.rows.map((row) => row.id) ?? []
    )
    expect(ids.join(" ")).not.toContain("orbit")
    // The phrase's words find nothing, as a search would.
    expect(menuFor("orbit canal", "root", phrase)).toEqual([])
    expect(
      [phrase, landing, vouch].map((one) => one.id).join(" ")
    ).not.toContain("orbit")
    expect([phrase, landing, vouch].map(branchName)).toEqual([
      "atlas.banda",
      "atlas.banda",
      "atlas",
    ])
    // The way goes once a file is chosen, and the file is named once.
    expect(chipsOf([add, file])).toEqual(["Add Project", "From a backup file"])
    expect(chipsOf([add, file, phrase, landing, vouch])).toEqual([
      "Add Project",
      "atlas.banda",
      "atlas",
    ])
    const copied = { ...how, peeked: { ...how.peeked, here: true } }
    expect(branchName({ ...landing, how: copied })).toBe("As a copy")
    expect(back([add, file, phrase])).toEqual({
      path: [add, file],
      words: "/home/r/Downloads/",
    })
    expect(back([add, file, phrase, landing])).toEqual({
      path: [add, file, phrase],
      words: "",
    })
    expect(back([add, file, phrase, landing, vouch]).words).toBe(
      "/home/r/Banda/atlas"
    )
  })

  test("⌫ from the question goes back to the path as it was typed", () => {
    const ask = trustBranch(
      { folder: "~/code/widget", create: false },
      { foreign: true, why: [] }
    )
    const went = back([add, way("folder"), ask])
    expect(went.path).toEqual([add, way("folder")])
    expect(went.words).toBe("~/code/widget")
    expect(back([add, way("folder")])).toEqual({ path: [add], words: "" })
  })
})

describe("ranking", () => {
  const titles = ["a slow hello", "hello world", "hello", "say hellos", "help"]
  test("the text itself, then its start, then a word's start, then every word in it", () => {
    expect(ranked(titles, "hello", (t) => [t])).toEqual([
      "hello",
      "hello world",
      "a slow hello",
      "say hellos",
    ])
    expect(ranked(titles, "slow hel", (t) => [t])).toEqual(["a slow hello"])
  })
  test("among equal matches the one that weighs more comes first", () => {
    expect(
      ranked(
        ["hello a", "hello b"],
        "hello",
        (t) => [t],
        (t) => (t === "hello b" ? 1 : 0)
      )
    ).toEqual(["hello b", "hello a"])
  })
  test("a match in the first text beats one in the second", () => {
    const things = [
      ["other", "login"],
      ["login", ""],
    ]
    expect(ranked(things, "login", (t) => t)).toEqual([
      ["login", ""],
      ["other", "login"],
    ])
  })
})

describe("banda menu ROUTE", () => {
  const where = (route: string) => {
    const { start, path, words } = openingOf(route, projects, [
      viewsSource,
      projectsSource,
    ])
    expect(start).toBeUndefined()
    return [path.map((branch) => branch.id), words]
  }
  test("find.<source> shows that source alone, as quick open shows the files", () => {
    const files: Source = {
      id: "files.find",
      label: "Files",
      Find: () => null,
    }
    const { path } = openingOf("find.files.find", projects, [files])
    expect(path).toEqual([
      { kind: "inside", id: "find.files.find", source: files },
    ])
    expect(branchName(path[0])).toBe("Files")
    const found: Found[] = [
      { id: "files.find", label: "Files", rows: [row("files.file.a", "a.ts")] },
      { id: "agents.ask", label: "", rows: [row("agents.ask", "ask: a")] },
    ]
    expect(labels("a", "root", path[0], { found })).toEqual([["", ["a.ts"]]])
    // No source by that id: the words are typed.
    expect(where("find.other")).toEqual([[], "find.other"])
  })
  test("opens at the root, the sidebar's view or a Project", () => {
    expect(where("")).toEqual([[], ""])
    expect(where("views")).toEqual([["views"], ""])
    expect(where("project.Banda")).toEqual([["project:s1"], ""])
    expect(where("project.s1")).toEqual([["project:s1"], ""])
  })
  test("project.add opens Add Project, or one of its ways", () => {
    expect(where("project.add")).toEqual([["project.add"], ""])
    expect(where("project.add.folder")).toEqual([
      ["project.add", "project.add.folder"],
      "~/",
    ])
    expect(where("project.add.new")).toEqual([
      ["project.add", "project.add.new"],
      "",
    ])
    expect(where("project.add.file")).toEqual([
      ["project.add", "project.add.file"],
      "~/",
    ])
  })
  test("each way of Add Project has its door in the Banda skill (#4271)", () => {
    // An Agent opens the way its Person asks for by its route, so the
    // skill's topic `projects` names every route the menu opens.
    const topic = readFileSync(
      join(import.meta.dirname, "../../../../kernel/skill/projects.md"),
      "utf8"
    )
    for (const way of SOURCE_ORDER) {
      expect(topic).toContain(`\`project.add.${way}\``)
    }
  })
  test("project.add@arc opens it on that machine, as a door that knows its own", () => {
    const on = (route: string) => {
      const { path, words } = openingOf(route, projects, [], machines)
      return [path.map((branch) => branch.id), words]
    }
    expect(on("project.add")).toEqual([["project.add"], ""])
    expect(on("project.add@arc")).toEqual([
      ["project.add", "project.add@arc"],
      "",
    ])
    expect(on("project.add@")).toEqual([["project.add", "project.add@"], ""])
    expect(on("project.add.folder@arc")).toEqual([
      ["project.add", "project.add@arc", "project.add.folder"],
      "~/",
    ])
    // An away machine, and one the Window does not list, ask where.
    expect(on("project.add@mini")).toEqual([["project.add"], ""])
    expect(on("project.add@nope")).toEqual([["project.add"], ""])
    // A window that reaches no other machine has nothing to name.
    expect(where("project.add@")).toEqual([["project.add"], ""])
  })
  test("other words, and a Project there is not, are typed in", () => {
    expect(where(" fix the login ")).toEqual([[], "fix the login"])
    expect(where("project.nope")).toEqual([[], "project.nope"])
  })
  test("a settings route is the settings Pane's link, not the menu's", () => {
    expect(settingsLinkOf("settings")).toBe("")
    expect(settingsLinkOf(" settings.agents.codex ")).toBe("agents/codex")
    expect(settingsLinkOf("project.settings")).toBeUndefined()
    expect(settingsLinkOf("fix the settings")).toBeUndefined()
  })
})
