import { existsSync, readFileSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import type { LucideIcon } from "lucide-react"
import type { Engine, ProjectId, ProjectSummary } from "@banda/contract"
import type { Look } from "@banda/contract/look"
import { rowsOf } from "@banda/contract/settings"
import {
  DEFAULT_TILING,
  type Tiling,
  TILING_FILE,
} from "@banda/contract/workspaces"
import { takeLook } from "@banda/ui/lib/look"
import type { Action, Module, WindowApi } from "@banda/ui/module"
import { INTENTS } from "@banda/ui/intents"
import { parts } from "@banda/ui/testing/architecture"
import { expect, test } from "vitest"
import { modules } from "./modules"
import { WINDOW_ACTIONS } from "./window/actions"
import { widgets, windowModule } from "./registry"
import { questionOf, removingOf } from "./settings/RemoveProject"
import { TILING_ACTIONS } from "./tiling/actions"
import { widthIn } from "./tiling/engine"
import { samePane } from "./tiling/model"
import { factsOf } from "./tiling/useTiling"
import {
  identityOf,
  kindRuns,
  kinds,
  NARROW_KINDS,
  hearLabels,
  labelOf,
  nameOf,
  saidNow,
  sayLabel,
  showsOf,
  startable,
  tileable,
  watches,
} from "./registry"

test("each module has its own id, and its Panes' kinds start with it (ADR 0022, decision 5)", () => {
  const ids = modules.map((m) => m.id)
  expect(new Set(ids).size).toBe(ids.length)
  for (const m of modules)
    for (const pane of m.panes)
      expect(pane.kind.startsWith(`${m.id}.`)).toBe(true)
  const named = kinds.map((kind) => kind.kind)
  expect(new Set(named).size).toBe(named.length)
})

test("the window foresees a new column as wide as the engine gives it: its kind's rule in tiling.toml, else a list at the narrowest preset, and the rest as the look has it (ADR 0127, decision 4)", () => {
  const widthOf = (kind: string) => widthIn(factsOf("row"), kind)
  expect(NARROW_KINDS).toEqual(["files.tree"])
  expect(widthOf("files.tree")).toBe("1/3")
  expect(widthOf("terminal.terminal")).toBeUndefined()
  const tiling = (said: Partial<Tiling>) =>
    takeLook({
      files: { [TILING_FILE.name]: { ...DEFAULT_TILING, ...said } },
    } as unknown as Look)
  const columns = { ...DEFAULT_TILING.columns, presets: ["1/4", "1/2"] }
  tiling({ columns })
  expect(widthOf("files.tree")).toBe("1/4")
  const rules = {
    "terminal.terminal": { width: "2/5" },
    "files.tree": { width: "1/2" },
    "git.diff": { opens: "below" as const },
  }
  tiling({ columns, rules })
  expect(widthOf("terminal.terminal")).toBe("2/5")
  expect(widthOf("files.tree")).toBe("1/2")
  expect(widthOf("git.diff")).toBeUndefined()
  takeLook({ files: {} } as unknown as Look)
})

test("each of a widget's own settings is a key of its file that its card can draw (#3926)", () => {
  const owned = [...widgets.values()].flatMap(({ widget }) =>
    widget.settings ? [{ id: widget.id, ...widget.settings }] : []
  )
  expect(owned.map((one) => one.id).sort()).toEqual([
    "harnesses.limits",
    "sidebar.counts",
  ])
  for (const { file, keys } of owned) {
    const drawn = rowsOf(file)
      .filter((row) => row.control.kind !== "file")
      .map((row) => row.key)
    expect(drawn).toEqual(expect.arrayContaining([...keys]))
  }
})

test("a Pane shows while the engine runs its module, or always for a module with no engine part", () => {
  expect(kindRuns("agents.task", [])).toBe(false)
  expect(kindRuns("agents.task", ["agents"])).toBe(true)
  expect(kindRuns("terminal.terminal", ["agents"])).toBe(false)
  expect(kindRuns("browser.browser", [])).toBe(true)
  expect(kindRuns("nobody.knows", ["nobody"])).toBe(false)
  expect(watches.map(({ module }) => module.id)).toEqual([
    "agents",
    "terminal",
    "browser",
    "pulls",
  ])
})

test("a new tile and an empty workspace offer every Pane a Person can start but Usage, which comes as the Sheet (ADR 0102, decision 5)", () => {
  const running = ["agents", "terminal", "harnesses"]
  const kinds = (panes: { kind: string }[]) => panes.map((pane) => pane.kind)
  expect(kinds(startable(running))).toContain("harnesses.usage")
  expect(kinds(tileable(running))).toEqual(
    kinds(startable(running)).filter((kind) => kind !== "harnesses.usage")
  )
})

/** Ids an action kept as it moved to its module, so `keys.toml` stays
 * right (ADR 0022, decision 3): Threads' item actions among them (ADR
 * 0087, decision 12). */
const KEPT = [
  "task.new",
  "task.rename",
  "task.suggest-title",
  "task.unread",
  "task.later",
  "task.wake",
]

/** A module's actions, its item actions with them. */
const allOf = (m: Module) => [...m.actions, ...m.items]

test("a module's new action's id starts with its module's id", () => {
  for (const m of modules)
    for (const action of allOf(m))
      if (!KEPT.includes(action.id))
        expect(action.id.startsWith(`${m.id}.`)).toBe(true)
  expect(modules.flatMap((m) => allOf(m).map((a) => a.id))).toEqual(
    expect.arrayContaining(KEPT)
  )
})

/** What the Tiling's actions act on, by the word their ids start with:
 * a Pane's place and size, a column, a Group, the workspaces, the Flow
 * and the overview. */
const TILINGS = /^(?:pane|column|group|workspace|workspaces|flow|overview)\./

/**
 * The Window's own action that still acts on a Pane (ADR 0087, decision
 * 13): a Pane in a window of its own is kept by the device, in the
 * Window's root, and goes with it (WS7, part e). None joins the list, and
 * one that goes leaves it.
 */
const WINDOW_PANES = ["pane.pop-out"]

test("the Window declares no action of the Tiling's but the listed, and the Tiling none of another's (ADR 0087, decision 13)", () => {
  const ids = (actions: readonly { id: string }[]) => actions.map((a) => a.id)
  expect(ids(WINDOW_ACTIONS).filter((id) => TILINGS.test(id))).toEqual(
    WINDOW_PANES
  )
  expect(ids(TILING_ACTIONS).filter((id) => !TILINGS.test(id))).toEqual([])
  const all = [...modules.flatMap(allOf), ...TILING_ACTIONS, ...WINDOW_ACTIONS]
  expect(new Set(ids(all)).size).toBe(all.length)
})

/** An action as the engine reads it (ADR 0071, decision 2): its keys by
 * level, as its code writes them, for the engine to make real with the
 * mod; where they work, and what it takes. */
function actionOf(action: Action<never>) {
  // JSON leaves out what is not there.
  const {
    id,
    title,
    section,
    keys = [],
    formerKeys,
    keysTo,
    family,
    unlisted,
    scope,
    args,
    runsAsPerson,
    answers,
  } = action
  return {
    id,
    title,
    section,
    keys,
    formerKeys,
    keysTo,
    family,
    unlisted,
    scope,
    args,
    runsAsPerson,
    answers,
  }
}

/** What a module's window part offers, as `banda modules` prints it: its
 * code says it; this is a copy for the engine, which has no window. The
 * engine reads from it which kinds of Pane open as a Group of their own
 * (ADR 0065, decision 7), which stand on their Project's workspace and
 * which are lists, whose new column is the narrowest, for the workspaces
 * (ADR 0110; ADR 0127, decision 4), which do not come back once closed
 * (`workspaces.reopen`), which args make one the Pane it is
 * (`workspaces.take`), and which this build shows for a
 * Project of another machine (ADR 0120, decision 6). A kind's icon is
 * its lucide icon's name, for a client that is not the page (ADR 0143,
 * decision 5). */
function windowOf(module: Module) {
  return {
    panes: module.panes.map(
      ({ kind, icon, grouped, home, narrow, gone, own, elsewhere }) => ({
        kind,
        icon: iconName(kind, icon),
        grouped,
        // Said, whatever its Flow: the engine asks it only in the row.
        ...(home && { home: true }),
        ...(narrow && { narrow: true }),
        ...(gone && { gone: true }),
        ...(own && { own }),
        // Whatever its args: a kind that opens there with some only, as a
        // browser of that machine's tabs, is not asked for from there.
        ...(elsewhere === true && { elsewhere: true }),
      })
    ),
    actions: allOf(module).map(actionOf),
    ...(module.scopes.length > 0 && { scopes: module.scopes }),
    sources: module.sources.map(({ id, label }) => ({ id, label })),
    watches: module.watches.length,
    bar: module.bar.map(({ id, about }) => ({ id, about })),
  }
}

/** The name lucide gives `icon`, as `FileDiff`: a kind's icon is
 * one of lucide's, so every client draws the same. */
function iconName(kind: string, icon: LucideIcon): string {
  const name = icon.displayName
  if (!name) throw new Error(`${kind}'s icon is none of lucide's`)
  return name
}

/** Writes `value` to `file` as JSON when it differs; whether it did. */
function written(file: string, value: unknown): boolean {
  const text = `${JSON.stringify(value, null, 2)}\n`
  if (existsSync(file) && readFileSync(file, "utf8") === text) return false
  writeFileSync(file, text)
  return true
}

test("the Window's own actions are written for the engine as a module's are, and the Tiling's beside the workspaces' manifest (ADR 0071, decision 2; ADR 0087, decision 13)", () => {
  const own = join(import.meta.dirname, "../window.json")
  const tiling = join(
    import.meta.dirname,
    "../../../platform/workspaces/window.json"
  )
  // Written now: review it and run again, as cargo test does the types.
  expect([
    written(own, {
      actions: WINDOW_ACTIONS.map(actionOf),
      scopes: windowModule.scopes,
    }),
    written(tiling, { actions: TILING_ACTIONS.map(actionOf) }),
  ]).toEqual([false, false])
})

test("one action answers each of Banda's verbs, with the verb's args or none (ADR 0157, decisions 1 and 3)", () => {
  const answering = [windowModule, ...modules]
    .flatMap((module) => module.actions)
    .filter((action) => action.answers)
  // A verb with no answer is no promise yet, and two answers are refused.
  expect(answering.map((action) => action.answers).sort()).toEqual(
    Object.keys(INTENTS).sort()
  )
  for (const { id, answers, args } of answering)
    if (args) expect(args, id).toEqual(INTENTS[answers!].args)
})

test("each module's window part is written beside its manifest, for banda modules (ADR 0022, decision 1)", () => {
  const folders = parts(join(import.meta.dirname, "../../.."))
  const stale: string[] = []
  for (const module of modules) {
    const folder = folders.get(module.id)
    expect(folder, module.id).toBeDefined()
    if (folder && written(join(folder, "window.json"), windowOf(module)))
      stale.push(module.id)
  }
  // Written now: review it and run again, as cargo test does the types.
  expect(stale).toEqual([])
})

test("a Pane whose args its kind cannot read is named plainly, and the window goes on", () => {
  const broken = { kind: "browser.browser", args: null as never }
  expect(labelOf(broken)).toMatchObject({ title: "Pane", detail: null })
  expect(showsOf(broken)).toBeNull()
  expect(labelOf({ kind: "nobody.knows", args: {} }).title).toBe("Unknown Pane")
})

test("New has a plus for its sign till its Task starts (ADR 0231)", () => {
  const sign = (thread: string | null) =>
    labelOf({ kind: "agents.task", args: { thread } }).Icon
  const kind = modules
    .flatMap((m) => m.panes)
    .find((p) => p.kind === "agents.task")
  expect(sign("t1")).toBe(kind!.icon)
  expect(sign(null)).not.toBe(kind!.icon)
})

test("what a Pane says it shows now names it over its kind and over what the engine keeps, which names it where it says nothing (ADR 0143, decision 5)", () => {
  const pane = {
    kind: "terminal.terminal",
    args: { terminal: "t1", title: "Terminal", shell: true, done: null },
  }
  const named = { title: "vim", detail: "~" }
  // A Pane not drawn here says nothing: the engine's name stands.
  sayLabel("e1", { title: "pnpm dev", detail: "~/code/banda" })
  expect(saidNow().has("e1")).toBe(false)
  expect(nameOf(pane, saidNow().get("e1"), named).title).toBe("vim")
  expect(nameOf(pane, saidNow().get("e1"), undefined).title).toBe("Terminal")

  // Drawn, what it says names it at once.
  const gone = hearLabels("e1")
  sayLabel("e1", { title: "pnpm dev", detail: "~/code/banda" })
  expect(nameOf(pane, saidNow().get("e1"), named)).toMatchObject({
    title: "pnpm dev",
    detail: "~/code/banda",
  })
  // It says it shows none: its kind names it, not what the engine has
  // yet to forget.
  sayLabel("e1", null)
  expect(saidNow().get("e1")).toBeNull()
  expect(nameOf(pane, saidNow().get("e1"), named).title).toBe("Terminal")

  // Drawn no more, what it said is forgotten, and what it says as it
  // goes is not kept: the engine's name stands again.
  sayLabel("e1", { title: "zsh", detail: "~" })
  gone()
  sayLabel("e1", null)
  expect(saidNow().has("e1")).toBe(false)
  expect(nameOf(pane, saidNow().get("e1"), named).title).toBe("vim")
})

test("a terminal that typed its line is the same Pane, so its shell goes on (ADR 0063, decision 6)", () => {
  const terminal = (args: { terminal: string; typed: string | null }) => ({
    project: "s1" as ProjectId,
    pane: {
      kind: "terminal.terminal",
      args: { title: "Terminal", shell: true, done: null, ...args },
    },
  })
  const typing = terminal({ terminal: "t1", typed: "ls" })
  const typed = terminal({ terminal: "t1", typed: null })
  expect(samePane(typing, typed, identityOf)).toBe(true)
  expect(
    samePane(typed, terminal({ terminal: "t2", typed: null }), identityOf)
  ).toBe(false)
})

test("a New Thread with no Project asked starts where Here says (ADR 0102)", () => {
  const action = modules
    .flatMap((m) => m.actions)
    .find((one) => one.id === "task.new")!
  const opened: (ProjectId | undefined)[] = []
  const window = {
    here: { get: () => ({ project: "focused", starts: "front" }) },
    open: (_: unknown, project?: ProjectId) => void opened.push(project),
  } as unknown as WindowApi
  action.run(window)
  action.run(window, { project: "asked" })
  expect(opened).toEqual(["front", "asked"])
})

test("a Project's removal asks what the Apps say goes with it, and names none (ADR 0157, decision 7)", async () => {
  const project = { id: "p1", name: "lab" } as ProjectSummary
  const answering = (tasks: unknown[] | Error) =>
    ({
      call: (method: string) =>
        method === "agents.tasks" && !(tasks instanceof Error)
          ? Promise.resolve({ tasks })
          : Promise.reject(new Error("away")),
    }) as unknown as Engine
  const asked = async (tasks: unknown[] | Error) =>
    questionOf(await removingOf(answering(tasks), project))
  expect(await asked([{}])).toBe('Remove Project "lab" and delete its 1 Task?')
  expect(await asked([])).toBe('Remove Project "lab" and delete its 0 Tasks?')
  // An App that cannot count says what goes all the same.
  expect(await asked(new Error("away"))).toBe(
    'Remove Project "lab" and delete its Tasks?'
  )
  expect(questionOf({ project, goes: [] })).toBe('Remove Project "lab"?')
})
