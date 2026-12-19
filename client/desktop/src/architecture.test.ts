/**
 * The window's main process reads no Project's path (ADR 0089, decision
 * 9; ADR 0106, decision 6): a Project's files are its machine's engine's
 * to read and serve, and main only relays their bytes by a token
 * (`@banda/desktop-kit`'s `relay`). So no code of main, `client/desktop`,
 * the kit or an App's or a platform part's `desktop`, asks the engine
 * where a Project is: it names no `projects.*` method, whose answers say
 * a Project's folder, and asks no `Engine.folderOf`.
 *
 * The check is a lint: it reads names as written, so a method named by a
 * computed string, or a folder handed in from outside, it does not see.
 *
 * And main runs an effect only at its edge (ADR 0020): `main.ts`, on its
 * runtime, and the places listed below. A service's layer that registers
 * a handler runs it on a runner of its own scope
 * (`FiberSet.makeRuntimePromise`), which is no run of this kind.
 */
import { existsSync, readdirSync, readFileSync } from "node:fs"
import { dirname, join, relative, resolve } from "node:path"
import { mapTable } from "@banda/contract/bridge"
import { beyond, parts, sources } from "@banda/ui/testing/architecture"
import { againstCeiling, linesOf } from "@banda/ui/testing/ceilings"
import ts from "typescript"
import { expect, test } from "vitest"
import { BRIDGE } from "./bridge"

const root = resolve(import.meta.dirname, "../../..")

/** Main's code: the window's, the kit's, and each App's and platform
 * part's part in main, without tests, which fake the engine. */
const mains = [
  join(root, "client/desktop/src"),
  join(root, "client/desktop-kit/src"),
  ...[...parts(root).values()]
    .map((folder) => join(folder, "desktop/src"))
    .filter(existsSync),
].flatMap((folder) => sources(folder, { tests: false }))

/**
 * Where `source`, the code of `file`, asks where a Project is: each
 * string or template that names a `projects.*` method, and each
 * `folderOf` it takes of a value, as `Engine.folderOf`,
 * `Engine["folderOf"]` or `const { folderOf } = Engine`. Read as
 * TypeScript reads it, so comments and a function of its own by that
 * name, as the channel's `folderOf` of Banda's own folders, are not taken
 * for one.
 */
function projectReads(source: string, file: string): string[] {
  const found: string[] = []
  const visit = (node: ts.Node): void => {
    if (ts.isStringLiteralLike(node) && /^projects\./.test(node.text))
      found.push(node.text)
    else if (
      ts.isTemplateExpression(node) &&
      /^projects\./.test(node.head.text)
    )
      found.push(`${node.head.text}…`)
    else if (
      (ts.isPropertyAccessExpression(node) && node.name.text === "folderOf") ||
      (ts.isElementAccessExpression(node) &&
        ts.isStringLiteralLike(node.argumentExpression) &&
        node.argumentExpression.text === "folderOf")
    )
      found.push(`${node.expression.getText()}.folderOf`)
    else if (
      ts.isBindingElement(node) &&
      (node.propertyName ?? node.name).getText() === "folderOf"
    )
      found.push("{ folderOf }")
    ts.forEachChild(node, visit)
  }
  visit(ts.createSourceFile(file, source, ts.ScriptTarget.Latest, true))
  return found
}

/**
 * The ceiling on main's root, `main.ts`, in lines: Electron main becomes
 * the window's parts and the device's capabilities, each a file of its
 * own (`os-window/`, `device/`), and the root only builds the runtime
 * from them and hands Electron's events on (ADR 0089, decision 9; the
 * window's plan, WS10). What main gains goes into a part, not the root.
 * The ceiling is `longCeiling` of its lines, as the web's frames' are, so
 * PRs in flight that each add a few lines leave it alone, with no slack
 * above the rule's: it falls as soon as the rule's falls (Roma 2026-12-13,
 * #3168).
 */
// list: desktop-main-lines
const MAIN_LINES = 400

test("main's root keeps under its ceiling, and the ceiling follows it down", () => {
  const file = join(root, "client/desktop/src/main.ts")
  const road = "move a part out into a file of its own"
  const wrong = againstCeiling("main.ts", linesOf(file), MAIN_LINES, 0, road)
  expect(wrong).toEqual([])
})

/**
 * The parts of the bridge's table `main.ts` still answers itself, written
 * out in its `serve(…)`: a part answered beside its code, as `acts.ts`
 * answers `act` and `device/files.ts` `files`, is named there by its
 * table alone. The list only falls: a part that leaves the root leaves
 * it, and a new one is answered beside its code from the start (ADR 0089,
 * decision 9). None is left: the engines' and the machines' are
 * `machines.ts`'s, the last to go.
 */
// list: desktop-main-answers
const MAIN_ANSWERS: string[] = []

/** The parts `source` answers itself in its `serve(…)`: those written
 * there as a table or an answer, not named by one made elsewhere. */
function answeredInPlace(source: string): string[] {
  const found: string[] = []
  const visit = (node: ts.Node): void => {
    const answers = ts.isCallExpression(node) && node.arguments[3]
    if (
      answers &&
      node.expression.getText() === "serve" &&
      ts.isObjectLiteralExpression(answers)
    )
      for (const part of answers.properties)
        if (
          ts.isPropertyAssignment(part) &&
          (ts.isObjectLiteralExpression(part.initializer) ||
            ts.isArrayLiteralExpression(part.initializer))
        )
          found.push(part.name.getText())
    ts.forEachChild(node, visit)
  }
  visit(ts.createSourceFile("main.ts", source, ts.ScriptTarget.Latest, true))
  return found
}

test("main's root answers no more of the bridge itself than it did", () => {
  const text = readFileSync(join(root, "client/desktop/src/main.ts"), "utf8")
  expect(answeredInPlace(text)).toEqual(MAIN_ANSWERS)
})

test("the lint tells a part answered in place from one named by its table", () => {
  expect(
    answeredInPlace(
      `serve(runtime, fromPage, BRIDGE, {
        engine: [none, () => reached],
        popped: { current: [none, () => now] },
        act: actsAnswers,
        problems: problemsAnswers(state),
        ...modules.answers,
      })`
    )
  ).toEqual(["engine", "popped"])
})

test("main's code is found: the window's, the kit's and the Apps' parts in main", () => {
  const found = new Set(mains.map((file) => relative(root, file)))
  for (const file of [
    "client/desktop/src/main.ts",
    "client/desktop/src/machines.ts",
    "client/desktop/src/os-window/system.ts",
    "client/desktop/src/os-window/page.ts",
    "client/desktop/src/os-window/material.ts",
    "client/desktop/src/os-window/windows.ts",
    "client/desktop/src/os-window/popped.ts",
    "client/desktop/src/os-window/quitting.ts",
    "client/desktop/src/os-window/dock.ts",
    "client/desktop/src/os-window/asked.ts",
    "client/desktop/src/os-window/menus.ts",
    "client/desktop/src/device/files.ts",
    "client/desktop-kit/src/files.ts",
    "apps/browser/desktop/src/index.ts",
  ])
    expect(found, file).toContain(file)
})

test("client/desktop reads no Project path: no code of main asks where a Project is", () => {
  const reads = Object.fromEntries(
    mains.flatMap((file) => {
      const places = projectReads(readFileSync(file, "utf8"), file)
      return places.length > 0 ? [[relative(root, file), places]] : []
    })
  )
  expect(reads).toEqual({})
})

test("the lint finds a projects method and a folderOf asked of a value, and nothing in a comment or of a function of its own", () => {
  const read = (source: string) => projectReads(source, "x.ts")
  expect(read(`client.call("projects.list", {})`)).toEqual(["projects.list"])
  expect(read("const folder = yield* Engine.folderOf(project)")).toEqual([
    "Engine.folderOf",
  ])
  expect(read('Engine["folderOf"](project)')).toEqual(["Engine.folderOf"])
  expect(read("const { folderOf: where } = Engine")).toEqual(["{ folderOf }"])
  expect(read("client.call(`projects.${which}`, {})")).toEqual(["projects.…"])
  expect(
    read(
      `// Engine.folderOf("p") and "projects.list"\nfolderOf("state", system)`
    )
  ).toEqual([])
})

/** The ways code runs an effect from outside one. */
const RUNS = new Set([
  "runPromise",
  "runPromiseExit",
  "runSync",
  "runSyncExit",
  "runFork",
  "runCallback",
])

/** How many nodes of `source` are what `is` looks for, read as
 * TypeScript reads it, so none in a comment. */
function nodesOf(
  source: string,
  file: string,
  is: (node: ts.Node) => boolean
): number {
  let found = 0
  const visit = (node: ts.Node): void => {
    if (is(node)) found += 1
    ts.forEachChild(node, visit)
  }
  visit(ts.createSourceFile(file, source, ts.ScriptTarget.Latest, true))
  return found
}

/** How often `source` runs an effect: each `x.runPromise` and its like. */
const effectRuns = (source: string, file: string) =>
  nodesOf(
    source,
    file,
    (node) => ts.isPropertyAccessExpression(node) && RUNS.has(node.name.text)
  )

/** The edge itself, which registers Electron's callbacks on its runtime. */
const EDGE = "client/desktop/src/main.ts"

/** Where else main runs an effect, and how often. A list that only
 * falls: a place that runs one less lowers its count. */
// list: desktop-runs-beside-the-edge
const RUNS_BESIDE_THE_EDGE: Record<string, number> = {
  // The bridge's table: each of the page's calls runs on the runtime
  // main.ts hands it.
  "client/desktop-kit/src/ipc.ts": 2,
  // Main's one client asks where the engine is as it connects, outside
  // any effect.
  "client/desktop/src/engine.ts": 1,
}

test("main runs an effect only at its edge, and where the list holds", () => {
  const runs = Object.fromEntries(
    mains.flatMap((file) => {
      const name = relative(root, file)
      const count = effectRuns(readFileSync(file, "utf8"), file)
      return name !== EDGE && count > 0 ? [[name, count]] : []
    })
  )
  expect(runs).toEqual(RUNS_BESIDE_THE_EDGE)
})

test("the lint finds each way an effect is run, and none in a comment, nor a stream's run", () => {
  const count = (source: string) => effectRuns(source, "x.ts")
  expect(count("runtime.runPromise(a); Effect.runFork(b)")).toBe(2)
  expect(count("const run = Effect.runSync")).toBe(1)
  expect(count("// Effect.runPromise(a)\nStream.runHead(s)")).toBe(0)
  expect(count("const run = yield* FiberSet.makeRuntimePromise()")).toBe(0)
})

/** Each file of main's that starts `ssh`, or makes the arguments of one a
 * Terminal starts, and how often (#3380). The engine's program starts its
 * own in one place (platform/network/engine/src/ssh.rs). A list that only
 * falls: what is left is what a Terminal is given. */
// list: starts-ssh
const STARTS_SSH: Record<string, number> = {
  // "Sign in to Claude on <name>", in a Terminal.
  "client/desktop/src/machines.ts": 1,
}

/** How often `source` starts ssh: each call given "ssh" as it is, the
 * program, and each that makes a Terminal's arguments. */
const sshStarts = (source: string, file: string) =>
  nodesOf(
    source,
    file,
    (node) =>
      ts.isCallExpression(node) &&
      (node.expression.getText() === "terminalArgs" ||
        node.arguments.some(
          (one) => ts.isStringLiteralLike(one) && one.text === "ssh"
        ))
  )

test("the lint finds each start of ssh, and none in a comment or a list", () => {
  const count = (source: string) => sshStarts(source, "x.ts")
  expect(count('outputOf(run,\n  "ssh", ["-G"]); spawn("ssh", args)')).toBe(2)
  expect(count('terminalArgs(to, "claude")')).toBe(1)
  expect(count('// spawn("ssh")\nconst keys = ["ssh", "banda"]')).toBe(0)
})

test("main starts ssh only where the list holds", () => {
  const starts = Object.fromEntries(
    mains.flatMap((file) => {
      const count = sshStarts(readFileSync(file, "utf8"), file)
      return count > 0 ? [[relative(root, file), count]] : []
    })
  )
  expect(starts).toEqual(STARTS_SSH)
})

/** Each leaf of the bridge (ADR 0028) by its dotted path, the tables the
 * window's takes in with them: read from the table itself, as the preload
 * and main read it. */
const leaves: string[] = []
mapTable(BRIDGE, (_, path) => leaves.push(path))

/**
 * How many leaves the bridge has (the deep refactor plan's §7, check 7):
 * it does not grow. What the page needs of the desktop is the engine's
 * to answer, by a method any client calls, and only what is a window's
 * or a device's by nature crosses here. A PR that removes a leaf lowers
 * the count to it.
 */
// list: desktop-bridge-leaves
const BRIDGE_LEAVES = 76

test("the bridge does not grow, and its count follows it down", () => {
  expect(
    leaves.length,
    `the bridge has ${leaves.length} leaves: a new one is a method of the engine's, and one gone lowers BRIDGE_LEAVES to it`
  ).toBe(BRIDGE_LEAVES)
})

/**
 * The leaves that are a function with knowledge, not a window's or a
 * device's nature (§7, check 7): main writes Banda's files, or runs
 * Banda's programs on a machine, where the engine should, so a browser
 * tab at a door cannot do it. The list only falls, to none: a leaf goes
 * when its work becomes the engine's (P1-4, P1-5). A window's nature
 * stays: its frame, its windows, the clipboard, the system's pickers,
 * dialogs and notices, the device's key and loopback, and the road to
 * its engines.
 */
// list: desktop-bridge-knowing
const KNOWING = [
  "hostStart", // starts a machine's engine over ssh: an engine's method (P1-5)
  "hostAdd", // writes a host into hosts.toml
  "hostSet", // edits a host in hosts.toml
  "hostRemove", // takes a host out of hosts.toml
  "hostTest", // asks the engine's `network.try_ssh`, which the page may (P1-5)
  "hostInstall", // asks the engine's `network.install` (P1-5)
  "hostInstallCancel", // asks the engine's `network.cancel_install` (P1-5)
  "hostInstalling.listen", // hears `network.installing` (P1-5)
  "hostTerminal", // builds ssh's arguments to run a program there
  "hostStop", // asks the engine's `network.stop_there` (P1-5)
  "sshSuggestions", // reads ~/.ssh/config against hosts.toml
  "hostDoor", // reads a door's line and checks it against hosts.toml
  "hostJoin", // writes a joined machine into hosts.toml
  "sidebar.edit", // writes sidebar.toml from its template
  "browser.tabs", // writes browser.toml outside the settings' road
  "browser.pin", // writes browser.toml outside the settings' road
  "browser.allowed", // writes a site's Always or Deny into browser.toml
  "files.exists", // reads the disk for a path: a read the engine answers
]

test("what in the bridge is a function with knowledge only falls", () => {
  expect(beyond(KNOWING, leaves), "listed but no leaf: take it out").toEqual([])
  expect(new Set(KNOWING).size, "listed twice").toBe(KNOWING.length)
})

/**
 * What the window judges of reaching another machine (#3045, slice 1c of
 * #3038): which road, whether it is live, how it is named, and what this
 * device keeps of it. The engine is to own all of it, one record and one
 * state with its reason (`docs/window.md`: the engine decides), and the
 * window only to call and show. Each name below is such a judgement, by
 * the module that makes it; a file judges where it makes one or imports
 * one from there, or names a file or a call only a judge needs.
 */
const JUDGES: Record<string, readonly string[]> = {
  "client/desktop/src/routes.ts": ["doorKept", "doorsKept"],
  "client/desktop/src/joined.ts": [
    "addedAs",
    "handedFrom",
    "joinedOf",
    "nameFrom",
  ],
  "client/core/src/hosts.ts": ["#judgeHere", "#shownNow", "notAnswered"],
  "client/web/src/settings/machines.ts": ["numbered"],
}

/** The files and calls only a judge of reach names. */
const JUDGED_BY = ["host-doors.json", "host-keys.json", "network.dial"]

/** Each file of the window, `client/desktop`, `client/core` and the
 * page, that judges reach, with what it judges by. A list that only
 * falls, to none (#3045): a file that
 * judges by one less loses it here, and a new one is the engine's. */
// list: reach-judged-in-window
const REACH_JUDGED_IN_WINDOW: Record<string, readonly string[]> = {
  "client/core/src/hosts.ts": ["#judgeHere", "#shownNow", "notAnswered"],
  "client/desktop/src/engine.ts": ["network.dial"],
  "client/desktop/src/forward.ts": ["host-keys.json"],
  "client/desktop/src/hosts.ts": [
    "addedAs",
    "doorsKept",
    "handedFrom",
    "joinedOf",
    "nameFrom",
  ],
  "client/desktop/src/joined.ts": [
    "addedAs",
    "doorKept",
    "doorsKept",
    "handedFrom",
    "joinedOf",
    "nameFrom",
  ],
  "client/desktop/src/routes.ts": ["doorKept", "doorsKept", "host-doors.json"],
  "client/web/src/settings/machines.ts": ["numbered"],
  "client/web/src/sidebar/list/MachinesPopover.tsx": ["notAnswered"],
}

/** The module `specifier`, imported by `file`, as a path from the root:
 * `@banda/core` and `@banda/core/react` are core's, whose indexes say
 * what `hosts.ts` makes. */
function moduleOf(specifier: string, file: string): string | undefined {
  if (specifier === "@banda/core" || specifier === "@banda/core/react")
    return "client/core/src/hosts.ts"
  if (!specifier.startsWith(".")) return undefined
  const path = relative(root, resolve(dirname(file), specifier))
  return [".ts", ".tsx", "/index.ts"]
    .map((end) => path + end)
    .find((one) => one in JUDGES)
}

/** What `source`, the code of `file`, judges reach by: the judges it
 * makes, where it is their module; those it imports from it; and the
 * files and calls it names. Read as TypeScript reads it, so a comment or
 * a name of its own elsewhere is none. */
function judgedBy(source: string, file: string): string[] {
  const own = JUDGES[relative(root, file)] ?? []
  const found = new Set<string>()
  const visit = (node: ts.Node): void => {
    if (ts.isStringLiteralLike(node) && JUDGED_BY.includes(node.text))
      found.add(node.text)
    else if (
      (ts.isFunctionDeclaration(node) ||
        ts.isVariableDeclaration(node) ||
        ts.isMethodDeclaration(node)) &&
      node.name !== undefined &&
      own.includes(node.name.getText())
    )
      found.add(node.name.getText())
    else if (
      ts.isImportDeclaration(node) &&
      ts.isStringLiteral(node.moduleSpecifier)
    ) {
      const from = moduleOf(node.moduleSpecifier.text, file)
      const named = node.importClause?.namedBindings
      if (from && named && ts.isNamedImports(named))
        for (const one of named.elements) {
          const name = (one.propertyName ?? one.name).text
          if (JUDGES[from]?.includes(name)) found.add(name)
        }
    }
    ts.forEachChild(node, visit)
  }
  visit(ts.createSourceFile(file, source, ts.ScriptTarget.Latest, true))
  return [...found].sort()
}

/** The window's code where reach is judged: main's, core's and the
 * page's, without tests. */
const windowCode = [
  "client/desktop/src",
  "client/core/src",
  "client/web/src",
].flatMap((folder) => sources(join(root, folder), { tests: false }))

test("the window judges reach only where the list holds, and the list only falls (#3045)", () => {
  const judged = Object.fromEntries(
    windowCode.flatMap((file) => {
      const by = judgedBy(readFileSync(file, "utf8"), file)
      return by.length > 0 ? [[relative(root, file), by]] : []
    })
  )
  expect(judged).toEqual(REACH_JUDGED_IN_WINDOW)
})

test("the lint finds a judge made, imported or named, and none in a comment or of another module", () => {
  const at = (path: string) => join(root, path)
  const page = at("client/web/src/x.tsx")
  expect(
    judgedBy(
      'import { notAnswered, Engine } from "@banda/core"\nconst f = "host-doors.json"',
      page
    )
  ).toEqual(["host-doors.json", "notAnswered"])
  // A name of its own, a comment, and a judge's name from another module.
  expect(
    judgedBy(
      'function joinedOf() {}\n// doorKept\nimport { doorsKept } from "effect"',
      page
    )
  ).toEqual([])
  expect(
    judgedBy(
      "export const doorsKept = 1\nconst x = 2",
      at("client/desktop/src/routes.ts")
    )
  ).toEqual(["doorsKept"])
  expect(
    judgedBy(
      'import { doorsKept } from "./routes"',
      at("client/desktop/src/hosts.ts")
    )
  ).toEqual(["doorsKept"])
})

/**
 * The window's end-to-end specs that still start the old window, each
 * with how often it names it (`old: true`, `old: !…`, `OLD_WINDOW`): the
 * new window is their default, as it is the Person's (#4082), and a spec
 * names the old one only where it is about it (#4373). Most set up in the
 * old window and switch, or test what only it has; each track takes its
 * own off, and the list follows them down. A new spec starts the new
 * window, and never comes in here.
 */
// list: e2e-old-window
const OLD_WINDOW_SPECS: [string, number][] = [
  ["act.spec.ts", 3],
  ["app-site.spec.ts", 3],
  ["app-view.spec.ts", 2],
  ["browser-watch.spec.ts", 4],
  ["browser.spec.ts", 29],
  ["crew-pane.spec.ts", 3],
  ["door-origin.spec.ts", 2],
  ["door.spec.ts", 10],
  ["effort.spec.ts", 2],
  ["files-agent.spec.ts", 1],
  ["files-edit.spec.ts", 2],
  ["files-ops.spec.ts", 5],
  ["files-preview.spec.ts", 12],
  ["files-tree.spec.ts", 4],
  ["files-views.spec.ts", 2],
  ["files.spec.ts", 2],
  ["git.spec.ts", 18],
  ["hosts.spec.ts", 4],
  ["keys.spec.ts", 7],
  ["limits.spec.ts", 1],
  ["links.spec.ts", 3],
  ["marks.spec.ts", 7],
  ["motion.spec.ts", 1],
  ["next-arc-away.spec.ts", 1],
  ["next-arc-new.spec.ts", 3],
  ["next-arc-orb.spec.ts", 1],
  ["next-arc-tasks.spec.ts", 2],
  ["next-arc.spec.ts", 3],
  ["next-bar.spec.ts", 7],
  ["next-composer.spec.ts", 2],
  ["next-details.spec.ts", 3],
  ["next-machines.spec.ts", 1],
  ["next-mark.spec.ts", 1],
  ["next-modes.spec.ts", 1],
  ["next-questions.spec.ts", 1],
  ["next-sidebar.spec.ts", 10],
  ["next-task-window.spec.ts", 3],
  ["next-tiles.spec.ts", 9],
  ["next-trust.spec.ts", 1],
  ["next-waits-words.spec.ts", 1],
  ["next-widths.spec.ts", 3],
  ["overview.spec.ts", 5],
  ["phone.spec.ts", 4],
  ["placing.spec.ts", 6],
  ["problems.spec.ts", 3],
  ["projects.spec.ts", 2],
  ["remote-bytes.spec.ts", 1],
  ["remote-files.spec.ts", 1],
  ["remote-git.spec.ts", 1],
  ["remote-move.spec.ts", 1],
  ["remote-panes.spec.ts", 2],
  ["remote-run.spec.ts", 1],
  ["remote-settings.spec.ts", 1],
  ["remote-terminal.spec.ts", 2],
  ["roma-day.spec.ts", 12],
  ["safe.spec.ts", 1],
  ["same-path.spec.ts", 1],
  ["service.spec.ts", 3],
  ["settings.spec.ts", 18],
  ["sidebar-card.spec.ts", 8],
  ["sidebar-foot.spec.ts", 2],
  ["sidebar-group.spec.ts", 5],
  ["sidebar-hidden.spec.ts", 4],
  ["sidebar-inbox.spec.ts", 9],
  ["sidebar-keys.spec.ts", 6],
  ["sidebar-later.spec.ts", 2],
  ["sidebar-machines.spec.ts", 3],
  ["sidebar-panes.spec.ts", 4],
  ["speed.spec.ts", 1],
  ["terminal-pixels.spec.ts", 1],
  ["terminal.spec.ts", 3],
  ["themes.spec.ts", 1],
  ["thread-card.spec.ts", 5],
  ["thread-code.spec.ts", 1],
  ["thread-copy.spec.ts", 2],
  ["thread-crew.spec.ts", 5],
  ["thread-diagram.spec.ts", 1],
  ["thread-look.spec.ts", 2],
  ["thread-menu.spec.ts", 3],
  ["thread-navigation.spec.ts", 1],
  ["thread-open.spec.ts", 1],
  ["thread-paths.spec.ts", 2],
  ["thread-save.spec.ts", 1],
  ["thread-size.spec.ts", 1],
  ["thread-subagents.spec.ts", 21],
  ["tiles.spec.ts", 2],
  ["top-layer.spec.ts", 3],
  ["tray.spec.ts", 3],
  ["update.spec.ts", 4],
  ["updates-widget.spec.ts", 2],
  ["view.spec.ts", 6],
  ["window.spec.ts", 170],
]

test("the specs that start the old window are these, as often as this", () => {
  const e2e = join(root, "client/desktop/e2e")
  const names = /\bold: (?:true|!)|OLD_WINDOW/g
  const found = readdirSync(e2e)
    .filter((name) => name.endsWith(".spec.ts"))
    .sort()
    .map((name): [string, number] => [
      name,
      (readFileSync(join(e2e, name), "utf8").match(names) ?? []).length,
    ])
    .filter(([, count]) => count > 0)
  expect(found).toEqual(OLD_WINDOW_SPECS)
})
