/**
 * The window's shape, as its tests hold it.
 *
 * - The window knows no module (ADR 0022, decision 2): only `modules.ts`
 *   names one, in the page and in the desktop's main process, and every
 *   registry is built from it; the bridge's table takes in each module's
 *   part of it (ADR 0028). The files listed here still reach a module's
 *   package, each by an unstable mark its module's manifest names
 *   (decision 6); one that no longer does leaves the list.
 * - The Window holds the areas and the Tiling the Panes (ADR 0087,
 *   decisions 1 and 5): the Tiling imports no more of the Window than it
 *   does today, no code of the page's own names an App more than
 *   it does today, and the Window's root keeps under a line ceiling, 400
 *   at last. Each count only falls. The sidebar list does what the Person
 *   asks by the actions' ids: what it still takes as code is listed, no
 *   Project's or Thread's verb, and it pins no Project and writes no
 *   `agents.toml` itself.
 * - Nothing more animates a size or a place (ADR 0088, decision 2): the
 *   cases of today are listed, and the list only falls.
 * - The window ticks on one clock, which stops while nothing moves (ADR
 *   0088, decision 3): what still asks the browser for a frame of its own
 *   is listed, and the list only falls.
 * - A Pane reads its Tile's state, never as a prop, and only the Tiling
 *   gives it (ADR 0088, decision 4): the files that do are listed, and
 *   the list only falls.
 * - A Pane's content takes its size from its Tile, through the resize
 *   gate's one observer (ADR 0088, decision 5): what else observes a size
 *   is listed with what it measures, and what still sizes a Pane's
 *   content by itself only falls.
 * - What calls has one order, the sidebar's (ADR 0087, decision 8): the
 *   sidebar list, the counts and Alt+U take it from one `sidebarOf`, a
 *   mark's rank is read only to pick the loudest, on the lines listed,
 *   and no list sorts by it.
 * - The calls part reads no page, and of the Tiling only its model (ADR
 *   0087, decision 9).
 * - The Window and the Tiling reach the desktop only through the device's
 *   adapter, `boot/desktop.ts` (ADR 0089, decision 2): what else in the
 *   page reads the desktop's bridge is listed, and the list only falls.
 *   Only `boot/index.ts` takes the adapter in, for its callers.
 * - The client's core has no device, names no App and keeps no state of
 *   its own (ADR 0089, decisions 1 and 11): it imports only itself, the
 *   contract and, in its bindings, React; it reads no global of the
 *   device; only the Window makes the stores that keep Here and the
 *   hosts, and gives them and the machines to what it draws; and an App
 *   or a platform part takes the core only from `@banda/core/react`, and
 *   of the hosts only the names listed, a list that grows by review.
 * - The bridge's table is the desktop's (ADR 0089, decision 4): the
 *   desktop imports nothing of the page, and the page takes only the
 *   table's type, in the files listed, a list that only falls. No path
 *   the core or the bridge left stands, re-exporting it, and what the kit
 *   names of the core again until L3 is listed.
 * - Only the Window keeps Here (ADR 0087, decision 4): one place gives it
 *   to what the Window draws, and only the Window gives the `run` its parts
 *   run an action by. Where the Person looks is the calls part's to work
 *   out: only the files listed ask the Window, and the list only falls.
 * - One action goes to an Agent, `pane.pick` (ADR 0087, decision 7): the
 *   Window answers it in one place, and gives no App another way.
 * - What the Window draws on every move it makes is drawn again only as
 *   its own props change (ADR 0088, decision 7): the parts listed stay
 *   memoized, and the list only grows.
 * - What a change makes takes IDs derived from its command's ID (ADR
 *   0088, decision 11): the places in the Tiling that make an ID of their
 *   own are counted, and the counts only fall.
 * - What the Person does to an Item is its App's item actions (ADR 0087,
 *   decision 12): no page code but Threads' names a Thread's verb, no
 *   module global asks a Thread's card to show, the Window asks an App's
 *   engine part by name only where listed, and an App runs another App's
 *   action by its id only where listed, each list only falling. So do the
 *   lists of what stands in for intents and Window stores meanwhile: an
 *   App writing the title field's store, the Window finding an item
 *   action by what it does, and the stores the page keeps in a module.
 * - Apps meet in Slots (ADR 0082, decision 8; ADR 0087, decision 5): each
 *   Slot's owner reads who fills it in one place, the Window alone gives
 *   them, and a Pane's header and its tile in the Overview draw no
 *   Thread's Mark of the Tiling's own: Threads fills the Slot with it, and
 *   what the Tiling still takes of Banda's mark or reads of an Item's Mark
 *   is listed, only falling. A Pane's header gives what fills it the Pane
 *   alone; what the Apps list reaches them only from the Window's `Kept`,
 *   which only its root draws, and only the files listed read an Item by
 *   it, a list that only falls.
 * - The Person's marks are the Thread's host's (ADR 0096): only the move
 *   names the keys the window kept them under, which stay to be read for
 *   one stable release.
 * - A Group is its owner's (ADR 0082, decision 9; ADR 0087): the Tiling
 *   reads who owns it, and that owner's Mark, through its port alone,
 *   which the Window fills from the items; it takes only the mark's types
 *   but for a Deck's segment. The Tiling names nothing an App lists, and
 *   takes none of the Window's stores but the calls its numbers read;
 *   what in the page still reads an Item's Agent is listed, only falling.
 * - Where a Thread stands is said once, in `@banda/ui/status` (ADR 0098,
 *   decision 26): what still reads a Later against the clock by itself
 *   is listed, and the list only falls.
 * - A kind of Pane that opens on another machine reaches nothing past its
 *   three handles (ADR 0106, law 1): over all the code it takes, through
 *   every import, `@banda/ui`'s helpers too, what it still reaches of the
 *   desktop's bridge, the clipboard, the browser's windows or an engine
 *   of its own, but through the device's own helpers, is listed by kind,
 *   each with the step that takes it, and the list only falls.
 * - No App code asks where its Pane is (ADR 0106, law 6): what reads a
 *   Pane's host, and each check of what it read, is counted by file, and
 *   the counts only fall.
 * - A Harness is named only in its registry, `platform/harnesses` (the
 *   deep refactor plan's §7, row 5): what else in TypeScript names one by
 *   its ID is counted by file, and the counts only fall.
 */
import { existsSync, readdirSync, readFileSync } from "node:fs"
import { dirname, join, relative, sep } from "node:path"
import {
  appStrings,
  appWords,
  beyond,
  code,
  componentProps,
  desktopReads,
  drawingFiles,
  hostReads,
  imports,
  kindReaches,
  kindsIn,
  layoutMotion,
  literals,
  manifestIn,
  parts,
  type PastHandle,
  pastHandles,
  programOver,
  sources,
  valuesTaken,
  workspaceResolver,
} from "@banda/ui/testing/architecture"
import { againstCeiling, linesOf } from "@banda/ui/testing/ceilings"
import { INTENTS, VERB } from "@banda/ui/intents"
import ts from "typescript"
import { expect, test, vi } from "vitest"
import { modules } from "./modules"
import { widgets, windowModule } from "./registry"

// These tests read the page's code, and some parse it: a few seconds
// each on CI while the other packages' tests run beside them, more than
// vitest's 5 s.
vi.setConfig({ testTimeout: 60_000 })

const app = join(import.meta.dirname, "../..")
const root = join(app, "..")

/** Each module's folder, by its id: an App's in apps/, the platform's in
 * platform/ (ADR 0062, decision 11), with its manifest. */
const folders = parts(root)

/** The modules' window parts, the page's and main's, by their packages'
 * names. */
const packages = [...folders.values()].flatMap((folder) =>
  ["pane", "desktop"].flatMap((part) => {
    const file = join(folder, part, "package.json")
    if (!existsSync(file)) return []
    return [(JSON.parse(readFileSync(file, "utf8")) as { name: string }).name]
  })
)
const reachesModule = (name: string) =>
  packages.some((pkg) => name === pkg || name.startsWith(`${pkg}/`))

/** Each file that still reaches a module, and the mark that says why:
 * `<module>.<mark>`, from `[unstable]` in its module's manifest. */
const STILL: Record<string, string> = {
  "desktop/src/preload.ts": "browser.desktop-preload",
}

/** The files that name modules by design. */
const NAMING = [
  "web/src/modules.ts",
  "desktop/src/modules.ts",
  "desktop/src/bridge.ts",
]

const reaching = ["web/src", "desktop/src", "core/src"]
  .flatMap((folder) => sources(join(app, folder)))
  .filter((file) => file !== import.meta.filename)
  .filter((file) => imports(readFileSync(file, "utf8")).some(reachesModule))
  .map((file) => relative(app, file))

test("only modules.ts, and the bridge's table, name a module's package", () => {
  expect(packages).toContain("@banda/agents-pane")
  expect(packages).toContain("@banda/browser-desktop")
  const known = new Set([...NAMING, ...Object.keys(STILL)])
  expect(reaching.filter((file) => !known.has(file))).toEqual([])
})

test("a file that no longer reaches a module leaves the list", () => {
  expect(Object.keys(STILL).filter((file) => !reaching.includes(file))).toEqual(
    []
  )
})

/**
 * What the Tiling still imports of the Window, its Bar, the sidebar list,
 * a Thread's titles, the menu, the device's adapter, the keys of the
 * actions, what the window says when it broke, Project trust, the question
 * of sharing, Settings and the calls part, by file: the Window may import
 * the Tiling, never the other way (ADR 0087, decision 5). The calls part
 * holds the Window's stores, so a Tiling file that took them could read
 * an Item by selector and name no `Listed`: none takes them, since the
 * workspace numbers lost their call dot. None joins the list, and an
 * import that goes leaves it.
 */
// list: web-tiling-still
const TILING_STILL: Record<string, string[]> = {
  "web/src/tiling/PaneFrame.tsx": ["../window/attach", "../titles/Title"],
  "web/src/tiling/store.ts": ["../sidebar"],
}

test("the Tiling imports no more of the Window than the list holds", () => {
  const outside =
    /^\.\.\/(window|bar|sidebar|titles|menu|boot|actions|safe|trust|sharing|settings|calls)(\/|$)/
  const imported = Object.fromEntries(
    sources(join(app, "web/src/tiling")).flatMap((file) => {
      const names = imports(readFileSync(file, "utf8")).filter((name) =>
        outside.test(name)
      )
      return names.length > 0 ? [[relative(app, file), names]] : []
    })
  )
  expect(imported).toEqual(TILING_STILL)
})

/**
 * The new window is built beside the one the Person knows (ADR 0188,
 * decision 1): its layout is `next/`, taken only by the Window's root,
 * through its door, and it takes none of the old layout: the root, the
 * workspaces and the overview. The sidebar past its door is refused
 * below. What both need is the page's shared part.
 */
test("only the Window's root takes the new window, and the new window none of the old layout", () => {
  const root = join(app, "web/src")
  const next = /["'](?:\.\.?\/)+next(?:\/[^"']*)?["']/
  const taking = sources(root)
    .filter((file) => !relative(root, file).startsWith("next/"))
    .filter((file) => file !== join(root, "architecture.test.ts"))
    .filter((file) => next.test(readFileSync(file, "utf8")))
    .map((file) => relative(app, file))
  expect(taking).toEqual(["web/src/window/Shell.tsx"])
  expect(
    imports(readFileSync(join(root, "window/Shell.tsx"), "utf8")).filter(
      (name) => /(^|\/)next(\/|$)/.test(name)
    )
  ).toEqual(["../next"])
  // By the file each import names, whatever folder of `next/` it is in.
  // Of the Tiling it takes the tile and what reads the arrangement, by
  // name: whatever else is there draws the old layout, or changes it.
  const old =
    /^(window\/(Shell|DockedList|docked)|tiling\/(?!(PaneFrame|card|model|kept|shows|tiles)$).+|sidebar\/.+)$/
  const taken = sources(join(root, "next")).flatMap((file) =>
    imports(readFileSync(file, "utf8"))
      .filter((name) => name.startsWith("."))
      .map((name) => relative(root, join(dirname(file), name)))
      .filter((path) => old.test(path))
      .map((path) => `${relative(app, file)}: ${path}`)
  )
  expect(taken).toEqual([])
})

/**
 * The card's parts both windows draw, its tabs and what carries them
 * (`card/`, #4263): the new window's card and a Task's own window take
 * them, and they take neither window, so neither reaches the other by
 * them.
 */
test("only the new window and a Task's own window take the card's parts, which take neither window (#4263)", () => {
  const root = join(app, "web/src")
  const of = (file: string) =>
    imports(readFileSync(file, "utf8"))
      .filter((name) => name.startsWith("."))
      .map((name) => relative(root, join(dirname(file), name)))
  const taking = sources(root)
    .map((file) => relative(root, file))
    .filter((file) => !file.startsWith("card/"))
    .filter((file) =>
      of(join(root, file)).some((path) => path.startsWith("card/"))
    )
    .filter((file) => !file.startsWith("next/"))
  expect(taking).toEqual(["window/PoppedTask.tsx"])
  const taken = sources(join(root, "card")).flatMap((file) =>
    of(file)
      .filter((path) => /^(next|window)(\/|$)/.test(path))
      .map((path) => `${relative(root, file)}: ${path}`)
  )
  expect(taken).toEqual([])
})

/**
 * One Pane with no window (ADR 0202, decision 2): the entry the phone's
 * frame shows leaves the shell out by what it takes, never hides it by
 * styles. Of the window's parts it takes only what mounts a Pane.
 */
test("the one-Pane entry takes nothing of the window's shell but what mounts a Pane (#4283)", () => {
  const root = join(app, "web/src")
  const shell = /^(window|next|sidebar|card|tiling)(\/|$)/
  const taken = sources(join(root, "one")).flatMap((file) =>
    imports(readFileSync(file, "utf8"))
      .filter((name) => name.startsWith("."))
      .map((name) => relative(root, join(dirname(file), name)))
      .filter((path) => shell.test(path) && path !== "tiling/mount")
      .map((path) => `${relative(root, file)}: ${path}`)
  )
  expect(taken).toEqual([])
})

/**
 * A Thread's Mark on its Pane's header and on its tile in the Overview is
 * Threads' part of the Slot `pane.header` (ADR 0062, decision 17): nothing
 * in the Tiling draws one itself.
 */
test("nothing in the Tiling draws a Thread's Mark", () => {
  const drawingMarks = sources(join(app, "web/src/tiling"))
    .filter((file) => /\bThreadMark\b/.test(readFileSync(file, "utf8")))
    .map((file) => relative(app, file))
  expect(drawingMarks).toEqual([])
})

/**
 * What the Tiling still takes of Banda's mark, by file and name: a Deck's
 * segment draws the mark of a Thread that calls (`Tabs.tsx`, #942), and
 * the Group's state its port says, which a Group's plate and its bar in
 * the Group map take, is the mark's type (T-a: the Window's adapter turns
 * the owner's Mark into it). Of the mark, the Tiling takes only types but
 * for the Deck's two. None joins the list, and one that goes leaves it.
 */
// list: web-tiling-banda-mark
const TILING_BANDA_MARK = [
  "web/src/tiling/Tabs.tsx: BandaMark",
  "web/src/tiling/Tabs.tsx: MARK_WORDS",
  "web/src/tiling/plates.ts: GroupState",
  "web/src/tiling/shows.ts: GroupState",
  "web/src/tiling/usePlates.ts: GroupState",
]

test("the Tiling takes no more of Banda's mark than the list holds", () => {
  const files = sources(join(app, "web/src/tiling"))
  const taking = files.flatMap((file) =>
    [
      ...readFileSync(file, "utf8").matchAll(
        /\bimport\s+(?:type\s+)?\{([^}]*)\}\s*from\s*"@banda\/ui\/components\/banda-mark"/g
      ),
    ].flatMap(([, names]) =>
      names
        .split(",")
        .map((name) => name.replace(/^\s*type\s+/, "").trim())
        .filter(Boolean)
        .map((name) => `${relative(app, file)}: ${name}`)
    )
  )
  expect(taking.sort()).toEqual(TILING_BANDA_MARK)
  // Its values as TypeScript takes them, so a whole-module import or a
  // re-export counts too.
  const values = files.flatMap((file) =>
    (
      valuesTaken(readFileSync(file, "utf8"), file)[
        "@banda/ui/components/banda-mark"
      ] ?? []
    ).map((name) => `${relative(app, file)}: ${name}`)
  )
  expect(values.sort()).toEqual([
    "web/src/tiling/Tabs.tsx: BandaMark",
    "web/src/tiling/Tabs.tsx: MARK_WORDS",
  ])
})

/**
 * What the Tiling still reads of an Item's Mark or what it calls, by file,
 * once for each place: none since the bar's workspaces lost their call
 * dot (2026-11-09). A Group's plate takes its owner's state through the
 * Tiling's port, which asks
 * for it in one file, `shows.ts` (`shows.mark(owner)`, T-a). A Pane's
 * header and its tile in the Overview read none: what an App shows there
 * is its part of the Slot. None joins the list, and one that goes leaves
 * it.
 */
// list: web-tiling-marks
const TILING_MARKS: string[] = []

test("the Tiling reads an Item's Mark no more than the list holds", () => {
  const files = sources(join(app, "web/src/tiling"), { tests: false })
  const reading = files.flatMap((file) =>
    [
      ...readFileSync(file, "utf8").matchAll(
        /\.(mark|calls)\b(?!\s*\()|\b(useCalling)\(/g
      ),
    ].map(([, what, hook]) => `${relative(app, file)}: ${what ?? hook}`)
  )
  expect(reading).toEqual(TILING_MARKS)
  // The owner's Mark, through the port, in one place.
  const asking = files
    .filter((file) => /\.mark\s*\(/.test(readFileSync(file, "utf8")))
    .map((file) => relative(app, file))
  expect(asking).toEqual(["web/src/tiling/shows.ts"])
})

/** Whether `file`'s code has a node `is` holds for, as TypeScript reads
 * it: a comment or a string that names one is not code. */
function hasNode(file: string, is: (node: ts.Node) => boolean): boolean {
  const visit = (node: ts.Node): boolean =>
    is(node) || (ts.forEachChild(node, visit) ?? false)
  return visit(
    ts.createSourceFile(
      file,
      readFileSync(file, "utf8"),
      ts.ScriptTarget.Latest
    )
  )
}

/**
 * No file of the Tiling, its tests neither, names what an App lists
 * (`Listed`, `Lists`) or a way to find it (`listedIn`, `listedOf`,
 * `useItems`, `useLists`), as TypeScript reads it: a Pane's header knows
 * only that its Pane shows an Item, and its title finds the Item itself
 * (`titles/Title.tsx`); a Group's owner and its Mark come through the
 * port alone (ADR 0087, T-a).
 */
test("the Tiling names nothing the Apps list", () => {
  const names = [
    "Listed",
    "Lists",
    "listedIn",
    "listedOf",
    "useItems",
    "useLists",
  ]
  const naming = sources(join(app, "web/src/tiling"))
    .filter((file) =>
      hasNode(
        file,
        (node) => ts.isIdentifier(node) && names.includes(node.text)
      )
    )
    .map((file) => relative(app, file))
  expect(naming).toEqual([])
})

/**
 * The page's files that read the Agent an Item names (`.agent`, `{ agent
 * }`) or find an Item by it (`listedOf`), but for tests: the fold that
 * puts what a module says of an Agent's Thread on that Thread's row
 * (`fold.ts`); `besideOf`, which opens an Agent's Pane beside its
 * Thread; the counts, which name the Thread the Pane in focus shows when
 * it is an Agent's; and the Window's adapter to the Tiling, where a
 * Thread's Agent is its Group's owner. No Tiling file, and not the
 * Window's root: a Group's owner comes through the port. B7a empties the
 * list, as `item@1` names its owner. None joins it, and one that goes
 * leaves it.
 */
// list: web-agent-readers
const AGENT_READERS = [
  "web/src/calls/fold.ts",
  "web/src/calls/sight.ts",
  "web/src/sidebar/bar/Counts.tsx",
  "web/src/window/shows.ts",
]

test("the page reads an Item's Agent no more than the list holds", () => {
  const isAgent = (name: ts.Node | undefined) =>
    name !== undefined && ts.isIdentifier(name) && name.text === "agent"
  const reading = sources(join(app, "web/src"), { tests: false })
    .filter((file) =>
      hasNode(
        file,
        (node) =>
          (ts.isPropertyAccessExpression(node) && isAgent(node.name)) ||
          (ts.isObjectBindingPattern(node) &&
            node.elements.some((one) =>
              isAgent(one.propertyName ?? one.name)
            )) ||
          (ts.isCallExpression(node) &&
            ts.isIdentifier(node.expression) &&
            node.expression.text === "listedOf")
      )
    )
    .map((file) => relative(app, file))
  expect(reading).toEqual(AGENT_READERS)
})

/**
 * The calls part reads no page: where the Person looks comes from the
 * model and from what the Tiling measures, handed in (ADR 0087, decision
 * 9), so plain tests cover it. Of the Tiling it imports the model alone.
 */
test("the calls part reads no layout, and of the Tiling only its model", () => {
  const files = sources(join(app, "web/src/calls"), { tests: false })
  expect(files).toContain(join(app, "web/src/calls/sight.ts"))
  // As code reads the page, not as prose says "a document".
  const page =
    /\bdocument\.|\bgetComputedStyle\s*\(|\.(?:getBoundingClientRect|getClientRects)\s*\(|\.(?:offset|client|scroll)(?:Left|Top|Width|Height)\b/
  const reading = files.filter((file) => page.test(readFileSync(file, "utf8")))
  expect(reading.map((file) => relative(app, file))).toEqual([])
  const tiling = files.flatMap((file) =>
    imports(readFileSync(file, "utf8"))
      .filter((name) => /^\.\.\/tiling\//.test(name))
      .filter((name) => name !== "../tiling/model")
      .map((name) => `${relative(app, file)}: ${name}`)
  )
  expect(tiling).toEqual([])
})

/**
 * Where the page reads the desktop's bridge, `window.banda`, by file from
 * the repository's root, with how many places (`desktopReads`): this
 * page's code, the core's, `@banda/ui`'s and each module's Pane part. Two
 * doors read it, and nothing else in the page does (ADR 0089, decisions
 * 2 and 11): the Window's, the device's desktop adapter `boot/desktop.ts`
 * (B4b, W0a1; WS10 part 12 took `main.tsx` in), and a module's, `hostOf`
 * in `@banda/ui/desktop`, the one place a Pane part reaches its part of
 * the bridge through. None joins the list.
 */
const DEVICE = "client/web/src/boot/desktop.ts"
// list: web-bridge-readers
const DESKTOP_READS: Record<string, number> = {
  "client/ui/src/desktop.ts": 1,
}

const pageCode = [
  join(app, "web/src"),
  join(app, "core/src"),
  join(app, "ui/src"),
  ...[...folders.values()]
    .map((folder) => join(folder, "pane/src"))
    .filter((folder) => existsSync(folder)),
]

const { [DEVICE]: device, ...reading } = Object.fromEntries(
  pageCode
    .flatMap((folder) => sources(folder, { tests: false }))
    .flatMap((file) => {
      const count = desktopReads(readFileSync(file, "utf8"), file)
      return count > 0 ? [[relative(root, file), count]] : []
    })
)

test("the Window and the Tiling read the desktop's bridge only in their device part", () => {
  expect(device).toBeGreaterThan(0)
  const ours = /^client\/web\/src\/(window|tiling|boot)\//
  expect(Object.keys(reading).filter((file) => ours.test(file))).toEqual([])
})

test("the page reads the desktop's bridge no more than the list holds", () => {
  for (const [file, count] of Object.entries(reading))
    expect(count, `${file} reads window.banda`).toBeLessThanOrEqual(
      DESKTOP_READS[file] ?? 0
    )
})

test("only the device's adapter and hostOf read the desktop's bridge", () => {
  expect(reading).toEqual(DESKTOP_READS)
})

/**
 * The phone's app puts its bridge in the main document, `bandaPhone`
 * (ADR 0202, decision 6; #4354): only the device's phone adapter names
 * it, and what crosses is `@banda/contract/phone`'s. None joins it.
 */
test("only the device's phone adapter names the phone's bridge", () => {
  const naming = pageCode
    .flatMap((folder) => sources(folder, { tests: false }))
    .filter((file) => code(file).includes("bandaPhone"))
    .map((file) => relative(root, file))
  expect(naming).toEqual(["client/web/src/boot/phone.ts"])
})

/**
 * In a browser the system notice of a call is the push, which the page's
 * worker shows (`client/web/public/sw.js`) when the machine pushes, only
 * while the Person looks at no device: the teller toasts, and takes the
 * desktop's notices through its bridge. A page notice beside the push
 * would tell twice of one call, from two places that decide (#4596).
 */
test("no page code shows a browser notice of its own: a call's system notice in a tab is the push", () => {
  const showing = pageCode
    .flatMap((folder) => sources(folder, { tests: false }))
    .filter((file) => /\bnew\s+Notification\s*\(/.test(code(file)))
    .map((file) => relative(root, file))
  expect(showing).toEqual([])
})

/**
 * A file's URL is the device's (P1-3, #2855): only its desktop adapter
 * names the desktop's own hosts, `app://files` and `app://preview`; a
 * browser reads the same bytes at a door. None joins the list.
 */
test("only the device's desktop adapter names the desktop's hosts in the page", () => {
  const naming = pageCode
    .flatMap((folder) => sources(folder, { tests: false }))
    .filter((file) => code(file).includes("app://"))
    .map((file) => relative(root, file))
  expect(naming).toEqual([DEVICE])
})

/**
 * Only the Window writes Here (ADR 0087, decision 4): one file gives it to
 * what the Window draws, and nothing else gives one, so a widget or a part
 * reads where the Person is only from the Window's.
 */
test("only the Window gives Here to what it draws", () => {
  const giving = drawing
    .filter((file) =>
      /<HereContext\b|HereContext\.Provider/.test(readFileSync(file, "utf8"))
    )
    .map((file) => relative(root, file))
  expect(giving).toEqual(["client/web/src/window/here.tsx"])
})

/**
 * What the Window draws runs an action by its id with the Window's own
 * `run` (`useRun`, ADR 0087, decision 11): only the Window gives it, as it
 * gives Here, so a part that runs one acts with the Window's Here as it
 * runs and borrows no other part's hook. A popped-out Pane's window may
 * give its own: it is the Window's too.
 */
test("only the Window gives run to what it draws", () => {
  const giving = drawing
    .filter((file) =>
      /<RunContext\b|RunContext\.Provider/.test(readFileSync(file, "utf8"))
    )
    .map((file) => relative(root, file))
  expect(giving).toContain("client/web/src/window/here.tsx")
  expect(
    giving.filter((file) => !file.startsWith("client/web/src/window/"))
  ).toEqual([])
})

/**
 * The sidebar is one module with one door (the window's rule 1): outside
 * `sidebar/`, its code is taken only from `sidebar/index.ts`, as
 * `../sidebar`, by every form of import, a mock's among them. The list
 * holds who still reaches past the door; it is empty, and stays so.
 */
// list: web-past-the-door
const PAST_THE_DOOR: string[] = []

test("outside the sidebar, its code is taken only through its door", () => {
  const inside = /["'](?:\.\.?\/)+sidebar\/[^"']+["']/
  const root = join(app, "web/src")
  const past = sources(root)
    .filter((file) => !relative(root, file).startsWith("sidebar/"))
    .filter((file) => file !== join(root, "architecture.test.ts"))
    .filter((file) => inside.test(readFileSync(file, "utf8")))
    .map((file) => relative(app, file))
  expect(past).toEqual(PAST_THE_DOOR)
  // And the door only hands on: it holds no code of its own.
  const door = readFileSync(join(root, "sidebar/index.ts"), "utf8")
  expect(
    door
      .replace(/\/\*[\s\S]*?\*\//g, "")
      .trim()
      .split("\n")
  ).toSatisfy((lines: string[]) =>
    lines.every((line) =>
      /^export \{.*\} from "\.\/(?:[\w-]+\/)*[\w-]+"$/.test(line)
    )
  )
})

/**
 * What the sidebar list's components take as code, not data, by file and
 * component (`componentProps`, ADR 0087, B4e): each `.tsx` under
 * `sidebar/` is read, its counts on the Bar's too (B4f), which go to a
 * Thread as a row does, and a file whose components take no code is left
 * out. Props are read as TypeScript types them, wherever their type is
 * declared, so a `Dispatch<…>` is code and a row's props brought from
 * Row's are read. The rest it does by the actions' ids, as their keys would
 * (`useRun`): opening a Pane, a New Thread, the menu, the settings and a
 * Project's verbs, its trust among them (`projects.trust`, #947). What
 * stays is the Window's area (`onDismiss`, and the sidebar's width and
 * hiding by its `Edge`), which Pane has the focus (`isCurrent`, #827), the
 * list's own folding, and what is picked in the Later's picker, which the
 * picker runs as its App's action by its id. Each list only falls, and no prop, whatever its type, is a
 * Project's or a Thread's verb.
 */
// list: web-sidebar-code
const SIDEBAR_CODE: Record<string, Record<string, string[]>> = {
  "web/src/sidebar/list/Edge.tsx": {
    Edge: ["onWidth", "onHide", "onHiding"],
  },
  "web/src/sidebar/list/Sidebar.tsx": {
    Sidebar: ["onDismiss", "isCurrent"],
  },
  "web/src/sidebar/list/SectionView.tsx": {
    SectionView: ["isCurrent"],
  },
  "web/src/sidebar/list/GroupHeader.tsx": {
    GroupHeader: ["onFold"],
  },
  "web/src/sidebar/list/HostPart.tsx": {
    HostPart: ["onFold"],
  },
  "web/src/sidebar/list/LaterPicker.tsx": {
    Picking: ["onPick"],
  },
  // The small inbox's list is the sidebar's own, and tells the counts'
  // popover of Esc and of "7 at work ›" (ADR 0098, decision 22).
  "web/src/sidebar/bar/SmallList.tsx": {
    SmallList: ["onEsc", "onWorking"],
  },
}

/** The verbs the sidebar list ran by props until B4e, and a Thread's. */
const VERBS =
  /^on(?:Open|NewThread|NoProject|AddProject|Pin|Locate|ProjectSettings|Menu|Settings|Keys|Start|Later|Wake|Archive|Rename)$/

test("the sidebar list takes no more code than the list holds, and no Project's or Thread's verb", () => {
  const files = sources(join(app, "web/src/sidebar"), { tests: false }).filter(
    (file) => file.endsWith(".tsx")
  )
  expect(files).toContain(join(app, "web/src/sidebar/cards/Card.tsx"))
  const program = programOver(files, join(app, "web/tsconfig.json"))
  const read = files.map(
    (file) => [relative(app, file), componentProps(program, file)] as const
  )
  // A component that takes no code is left out, and so is a file of none.
  const taken = Object.fromEntries(
    read.flatMap(([file, components]) => {
      const some = Object.entries(components)
        .map(([component, { code }]) => [component, code] as const)
        .filter(([, code]) => code.length > 0)
      return some.length > 0 ? [[file, Object.fromEntries(some)]] : []
    })
  )
  const verbs = read.flatMap(([file, components]) =>
    Object.entries(components).flatMap(([component, { props }]) =>
      props
        .filter((name) => VERBS.test(name))
        .map((name) => `${file}: ${component} ${name}`)
    )
  )
  expect(verbs).toEqual([])
  // componentProps sorts the names, so the list is compared sorted.
  expect(taken).toEqual(
    Object.fromEntries(
      Object.entries(SIDEBAR_CODE).map(([file, components]) => [
        file,
        Object.fromEntries(
          Object.entries(components).map(([component, code]) => [
            component,
            code.toSorted(),
          ])
        ),
      ])
    )
  )
})

/**
 * A Project's pin is the Window's `projects.pin`, and the Flow the Person
 * picks is `flow.pick`, beside `flow.solo` (ADR 0087, B4e): the sidebar
 * list pins no Project itself, by `updateProject` or by the engine's
 * `projects.update`, and writes neither `agents.toml` nor the Flow's
 * file, `tiling.toml` (ADR 0127, decision 4).
 */
test("the sidebar list pins no Project and writes no agents.toml or tiling.toml", () => {
  const writing =
    /\bupdateProject\b|\bprojects\.update\b|(?:writeSetting|settings\.set)\(\s*(?:AGENTS_FILE|TILING_FILE|["'`](?:agents|tiling)\.toml)/
  const files = sources(join(app, "web/src/sidebar"), { tests: false })
  expect(files).toContain(join(app, "web/src/sidebar/list/ProjectMenu.tsx"))
  expect(
    files
      .filter((file) => writing.test(readFileSync(file, "utf8")))
      .map((file) => relative(app, file))
  ).toEqual([])
})

/**
 * Where the Person looks for a thing is the calls part's to work out
 * (`sightOf`, ADR 0087, decision 9), and the rest of where they are Here
 * says (decision 4). Only the notifications part still asks the Window
 * (`WindowApi.sight`), as it needs the Tiles measured to tell the Person,
 * until who is told moves to the host (E9). A file that asks is listed
 * here; one that stops leaves the list, and none joins it.
 */
// list: web-asking-sight
const ASKING_SIGHT = ["platform/notifications/pane/src/teller.ts"]

test("only the files listed ask the Window where the Person looks", () => {
  const asking = drawing
    .filter((file) => /\.sight\(/.test(readFileSync(file, "utf8")))
    .map((file) => relative(root, file))
  expect(asking).toEqual(ASKING_SIGHT)
})

/**
 * Whether a call is news, and whether the Person is told of it on another
 * device, each machine says of its Tasks (ADR 0196, decision 3). One file
 * of the notifications part still works them out, for what no machine
 * says: a terminal's call, a browser's tab that waits, a machine of an
 * older build, and what a module tells. Who asks either is listed here; one
 * that stops leaves the list, and none joins it.
 */
// list: web-telling-itself
const TELLING_ITSELF = ["platform/notifications/pane/src/itself.ts"]

test("only the files listed work out by themselves whether to tell the Person", () => {
  const asking = drawing
    .filter((file) =>
      /\bimport \{[^}]*\bnewsOf\b|\bwindow\.elsewhere\(/.test(
        readFileSync(file, "utf8")
      )
    )
    .map((file) => relative(root, file))
  expect(asking).toEqual(TELLING_ITSELF)
})

/**
 * One action goes to an Agent, `pane.pick` (ADR 0087, decision 7): a
 * sidebar row, a card of the small inbox, a toast's button and Alt+U run
 * it. It is the Tiling's, and the Window answers its change in one place
 * (`Tiling.reach`), which alone brings a Pane to the left once drawn, and
 * only the action reaches that answer. No App is given another way to go
 * to a Pane: the Window's API has no `goTo`.
 */
test("one place answers a pick, and only the action reaches it", () => {
  // The core too, where the hosts store places a pick on its host.
  const places = (pattern: RegExp) =>
    ["web/src", "core/src"]
      .flatMap((folder) => sources(join(app, folder), { tests: false }))
      .flatMap((file) =>
        (readFileSync(file, "utf8").match(pattern) ?? []).map(() =>
          relative(app, file)
        )
      )
  expect(places(/\bhow: "left"/g)).toEqual(["web/src/window/parts.ts"])
  // The Window answers it as `parts` too: none is called but by the action.
  expect(places(/\b(?:tiling|shell|parts)\.reach\(/g)).toEqual([
    "web/src/tiling/actions.ts",
  ])
  const api = readFileSync(join(app, "ui/src/module.ts"), "utf8").match(
    /export type WindowApi = \{\n([\s\S]*?)\n\}/
  )
  expect(api).not.toBeNull()
  expect(api![1]).toMatch(/^ {2}run\b/m)
  // Not as a field, a method or a word in its comments.
  expect(api![1]).not.toMatch(/\bgoTo\b/)
})

/**
 * What the page's own code still says of an App, once for each place it
 * does, by file (`appStrings`): a string that starts with a word an App
 * declares, its id or the first word of its actions and kinds
 * (`appWords`), as an action of a Thread's (`thread.…`), a method of the
 * agents App's engine part (`agents.…`) or an App's settings file
 * (`browser.toml`). Every folder of the page is read, the menu and the
 * settings too (the window's rule 4; ADR 0127, decision 1), with every
 * App's words: till WS8 only the Window, its Bar, the Tiling, the sidebar
 * list and the boot were, for the agents App's alone. None of them names
 * an App (ADR 0087, decision 1). What is left, and what takes it:
 *
 * - `files.stat` in the Window's actions: the check that a file to add to
 *   a Task's message, or to save a copy of, is there still, on its
 *   Project's machine, listed with `APP_METHODS` too. It moves into Files
 *   (#1441). A file to show went there already, as Files' answer to
 *   `show.file@1`; a new Task and a line in a shell went to `new.task@1`
 *   and `run.command@1` (ADR 0157).
 *
 * The menu's usual Actions left it with WS8: an App says its own
 * (`Action.usual`), and the keys Settings shows with the mod are those
 * too; and so did the sections of the Apps' settings files,
 * which each App declares (`Module.settings`), and what goes with a
 * Project as it is removed (`Module.goesWith`). None joins the list, and
 * one that goes leaves it. Not what only tests use.
 */
// list: web-app-strings
const APP_STRINGS = ["web/src/window/actions.ts: files.stat"]

/** The words the Apps declare: `agents`, `thread`, `browser`, `files`… */
const words = appWords(root)

const saying = sources(join(app, "web/src"), { tests: false }).flatMap((file) =>
  appStrings(readFileSync(file, "utf8"), file, words).map(
    (what) => `${relative(app, file)}: ${what}`
  )
)

test("the page's own code names an App no more than the list holds", () => {
  expect(words).toContain("task")
  expect(words).toContain("browser")
  expect(beyond(saying, APP_STRINGS)).toEqual([])
})

test("a string that no longer names an App leaves the list", () => {
  expect(beyond(APP_STRINGS, saying)).toEqual([])
})

test("a verb the page asks for is one of Banda's, which no App's word starts (ADR 0157, decision 6)", () => {
  const asked = sources(join(app, "web/src"), { tests: false }).flatMap(
    (file) =>
      literals(readFileSync(file, "utf8"), file)
        .filter((text) => VERB.test(text) && !(text in INTENTS))
        .map((text) => `${relative(app, file)}: ${text}`)
  )
  expect(asked).toEqual([])
  const firsts = Object.keys(INTENTS).map((verb) => verb.split(".", 1)[0])
  expect(firsts.filter((first) => words.includes(first!))).toEqual([])
})

/**
 * The ceiling on the Window's root component, in lines: 400 or fewer once
 * the Window holds only its areas (ADR 0087, decision 1).
 */
// list: web-window-lines
const WINDOW_LINES = 400

/**
 * The ceiling on the sidebar's frame, in lines (ADR 0098, plan step 4):
 * its header, foot, sections, rows, Project cards, Project menu and
 * hosts' labels are parts of their own, and what the sidebar gains goes
 * into a part, not the frame.
 */
// list: sidebar-lines
const SIDEBAR_LINES = 200

/**
 * Each frame's ceiling is `longCeiling` of its lines, so PRs in flight that
 * each add a few lines leave it alone (Roma 2026-12-13, #3168). Unlike a
 * long file's, it has no slack above the rule's: it falls as soon as the
 * rule's falls, and the frame cannot grow back.
 */
test("the Window's root and the sidebar's frame keep under their ceilings, which follow them down", () => {
  const frames: [string, number, string][] = [
    ["web/src/window/Shell.tsx", WINDOW_LINES, "an area"],
    ["web/src/sidebar/list/Sidebar.tsx", SIDEBAR_LINES, "a part"],
  ]
  const wrong = frames.flatMap(([file, ceiling, part]) =>
    againstCeiling(
      file,
      linesOf(join(app, file)),
      ceiling,
      0,
      `move a part out into ${part} of its own`
    )
  )
  expect(wrong).toEqual([])
})

/**
 * No file grows past its size (the deep refactor plan's §7, check 9):
 * each source file over `LONG` lines, but tests and what is generated,
 * has a ceiling, `longCeiling` of its lines. A file over its ceiling
 * fails, and so does one whose ceiling is more than `LONG_SLACK` above
 * that rule's, which then falls to it: a file has 50 lines or more to lose
 * before then, so two PRs that each cut a few do not meet there. A file
 * not listed fails once it passes `LONG`. What a long file gains goes into
 * a module of its own.
 */
const LONG = 1000
const LONG_SLACK = 50
// list: ts-long-files
const LONG_FILES: [string, number][] = [
  ["apps/agents/pane/src/thread/CrewPane.tsx", 1450],
  ["apps/browser/pane/src/BrowserPane.tsx", 1300],
  ["apps/files/pane/src/TreePane.tsx", 1700],
  ["apps/terminal/pane/src/TerminalPane.tsx", 1250],
  ["client/core/src/hosts.ts", 1400],
  ["client/desktop/src/hosts.ts", 1150],
  ["client/desktop/src/routes.ts", 500],
  ["client/ghostty/src/t3/core.ts", 1600],
  ["client/ghostty/src/t3/surface.ts", 2550],
  ["client/ui/src/components/banda-mark.tsx", 2150],
  ["client/ui/src/testing/architecture.ts", 1500],
  ["client/web/src/menu/BandaMenu.tsx", 1100],
  ["client/web/src/settings/MachinesSettings.tsx", 1200],
  ["client/web/src/tiling/model.ts", 1300],
  ["client/web/src/tiling/Overview.tsx", 1050],
  ["sdk/contract/src/engine.ts", 1550],
]

/** The step of the deep refactor plan that cuts a listed file, where it
 * names one: a failure says it. */
const LONG_CUT_BY: Record<string, string> = {
  "apps/browser/pane/src/BrowserPane.tsx": "P5-10",
  "client/desktop/src/hosts.ts": "P1-5",
  "client/web/src/settings/MachinesSettings.tsx": "P1-5",
  "client/web/src/tiling/model.ts": "P5-9",
}

test("no file grows past its size, and a ceiling follows its file down", () => {
  const skipped = /[/\\](generated|e2e|trials|tests)[/\\]/
  const files = [
    ...["client", "sdk"].flatMap((top) =>
      readdirSync(join(root, top)).map((one) => join(root, top, one, "src"))
    ),
    ...[...folders.values()].map((folder) => join(folder, "pane/src")),
  ]
    .filter((folder) => existsSync(folder))
    .flatMap((folder) => sources(folder, { tests: false }))
    .filter((file) => !skipped.test(relative(root, file)))
  const ceilings = new Map(LONG_FILES)
  const wrong = files.flatMap((file) => {
    const name = relative(root, file).split(sep).join("/")
    const lines = linesOf(file)
    const ceiling = ceilings.get(name)
    ceilings.delete(name)
    const step = LONG_CUT_BY[name]
    const road = `move a part out into a module of its own${step ? ` (${step} of the deep refactor plan)` : ""}`
    if (ceiling === undefined)
      return lines > LONG
        ? [`${name} has ${lines} lines, over ${LONG}: ${road}`]
        : []
    return againstCeiling(name, lines, ceiling, LONG_SLACK, road)
  })
  expect(wrong).toEqual([])
  expect([...ceilings.keys()], "listed but not found: take it out").toEqual([])
})

/**
 * The parts the Window draws on every move, which a move leaves alone (ADR
 * 0088, decision 7): each Tile and the Pane in it, each Strip, the
 * Watches, the Banda menu, the drawer and the bar's widgets, the
 * window's own and each module's, stay memoized, each by what its file
 * says. Their props stay steady too, which the motion numbers hold: the
 * Tiles React draws again for a key (motion.spec.ts). The list only
 * grows, but where a part comes to be memoized by a line already on it:
 * the window's own widgets, the counts, the Flow and the Tiling's, stand
 * in the registry's, as the modules' do (ADR 0087, B4f).
 */
const MEMOIZED = [
  "web/src/tiling/PaneFrame.tsx: export const PaneFrame = memo(",
  "web/src/tiling/Strip.tsx: export const Strip = memo(",
  "web/src/calls/Watches.tsx: export const Watches = memo(",
  "web/src/menu/BandaMenu.tsx: export const BandaMenu = memo(",
  "web/src/window/Drawer.tsx: export const Drawer = memo(",
  "web/src/registry.tsx: { widget: { ...widget, Widget: memo(widget.Widget) }, module }",
  "web/src/registry.tsx: { kind: { ...kind, Pane: memo(kind.Pane) }, module }",
]

test("the parts the Window draws on every move stay memoized", () => {
  const lost = MEMOIZED.filter((each) => {
    const at = each.indexOf(": ")
    const text = readFileSync(join(app, each.slice(0, at)), "utf8")
    return !text.includes(each.slice(at + 2))
  })
  expect(lost).toEqual([])
  // The window's own widgets the registry memoizes as a module's, by its
  // line above.
  for (const id of [
    "sidebar.counts",
    "window.flow",
    "workspaces.list",
    "workspaces.aside",
  ])
    expect(widgets.get(id)?.module, id).toBe(windowModule)
})

/**
 * The Tiling's widgets read it as every part the Window draws does (ADR
 * 0087, decision 11): by selector, from the workspaces the Window's
 * `Kept` gives (`tiling/kept.ts`), and they act by an action's id, a
 * number by `workspace.go` (#1023). No context of their own hands them
 * the Tiling's state, and they name no `change` of it, as TypeScript
 * reads them.
 */
test("the Tiling's widgets make no context of their own and name no change of the Tiling", () => {
  const widgets = join(app, "web/src/tiling/widgets.tsx")
  const names = ["createContext", "change", "Change"]
  for (const file of [widgets, join(app, "web/src/tiling/pager/Pager.tsx")])
    expect(
      hasNode(
        file,
        (node) => ts.isIdentifier(node) && names.includes(node.text)
      )
    ).toBe(false)
  // By context they read only the aside: the workspaces come
  // by selector (`useTiled`).
  const read: string[] = []
  hasNode(widgets, (node) => {
    if (
      ts.isCallExpression(node) &&
      ts.isIdentifier(node.expression) &&
      node.expression.text === "useContext"
    ) {
      const [context] = node.arguments
      read.push(context && ts.isIdentifier(context) ? context.text : "?")
    }
    return false
  })
  expect(read.sort()).toEqual(["AsideContext"])
})

/**
 * Every widget on the Bar is given the same, the window's own as a
 * module's (ADR 0087, B4f): the engine and the Projects, and the other
 * machines with their sessions, as a Pane has its machine's (ADR 0120,
 * decision 5). Where the Person
 * is it reads from Here, and it acts by an action's id (`useRun`), so no
 * widget is handed the Window's run or its state as props, and none takes
 * a type of props of the window's own beside them.
 */
test("every widget on the Bar is given the engine, the Projects and the other machines, and no more", () => {
  const props = readFileSync(join(app, "ui/src/module.ts"), "utf8").match(
    /export type WidgetProps = \{\n([\s\S]*?)\n\}/
  )
  expect(props).not.toBeNull()
  const fields = [...props![1].matchAll(/^ {2}(\w+)\??:/gm)].map(
    (found) => found[1]
  )
  expect(fields).toEqual(["engine", "projects", "machines"])
  const naming = pageCode
    .flatMap((folder) => sources(folder, { tests: false }))
    .filter((file) => /\bOwnProps\b/.test(readFileSync(file, "utf8")))
    .map((file) => relative(root, file))
  expect(naming).toEqual([])
})

/**
 * The widgets that stay in a narrow Bar (`compact`, ADR 0087, decision
 * 11): the counts, the switcher while the Sidebar is hidden, the
 * workspaces and the pill that brings them back, which no action reaches.
 * Nothing reads the mark until the phone's form (W4); a widget joins the
 * list as it gets a compact form.
 */
test("compact marks the counts, the workspaces and the set-aside pill", () => {
  const compact = [...widgets.values()]
    .filter(({ widget }) => widget.compact)
    .map(({ widget }) => widget.id)
  expect(compact.sort()).toEqual([
    "sidebar.counts",
    "workspaces.aside",
    "workspaces.list",
  ])
})

/** The `[unstable]` marks a module's manifest names. */
function marksOf(module: string): string[] {
  const folder = folders.get(module)
  const manifest = folder && manifestIn(folder)
  if (!manifest) return []
  const text = readFileSync(manifest, "utf8")
  const table = text.split(/^\[unstable\]$/m)[1] ?? ""
  return [...table.matchAll(/^([a-z-]+) = /gm)].map((found) => found[1])
}

test("each file on the list names an unstable mark its module holds, and each mark a file", () => {
  for (const [file, mark] of Object.entries(STILL)) {
    const [module, name] = mark.split(".")
    expect(marksOf(module), `${file}: ${mark}`).toContain(name)
  }
  // A mark whose last file left the list goes too, and the ceiling falls.
  const named = new Set(Object.values(STILL))
  const held = [...folders.keys()].flatMap((module) =>
    marksOf(module).map((mark) => `${module}.${mark}`)
  )
  expect(held.filter((mark) => !named.has(mark))).toEqual([])
})

/**
 * Only compositor properties animate (ADR 0088, decision 2): a transition
 * or keyframes of a size, a place, a margin or a padding lays the page out
 * again on every tick, on the main thread. Today's cases are listed here,
 * each by its file and what it animates, once for each place it does, and
 * the list only falls.
 */
// list: web-layout-motion
const LAYOUT_MOTION = [
  "apps/agents/pane/src/thread/Minimap.tsx: transition-all",
  "apps/files/pane/src/acts.tsx: transition-[width]",
  "client/ui/src/components/button.tsx: transition-all",
  "client/ui/src/components/trace.tsx: transition-[height]",
  "client/ui/src/styles/globals.css: @keyframes update-in",
  "client/ui/src/styles/globals.css: @keyframes update-out",
  "client/web/src/bar/update/Update.tsx: transition-[width]",
  "client/web/src/tiling/PaneMenu.tsx: transition-[width]",
  "client/web/src/window/Peek.tsx: transition-[width,height]",
]

/** The window's own code and the Panes', with their stylesheets; not
 * what only tests use. The look check reads the same (look.test.ts). */
const drawing = drawingFiles(root)

/** What animates layout in each file that draws, by its path. */
const moving = drawing.flatMap((file) =>
  layoutMotion(readFileSync(file, "utf8")).map(
    (what) => `${relative(root, file)}: ${what}`
  )
)

test("nothing more animates a size or a place: only what does today", () => {
  expect(beyond(moving, LAYOUT_MOTION)).toEqual([])
})

test("a case that no longer animates one leaves the list", () => {
  expect(beyond(LAYOUT_MOTION, moving)).toEqual([])
})

/** The window's clock (`frames.ts`): it alone asks the browser for the
 * ticks that what moves runs in. */
const CLOCK = "client/ui/src/lib/frames.ts"

/**
 * What asks the browser for an animation frame of its own instead of a
 * tick of the clock (ADR 0088, decision 3), by its file, with the places
 * it does: a step taken once, as a focus put after a frame, or a loop that
 * runs only while a hand drags. A loop that runs while nothing moves
 * keeps the clock from stopping, so none is added; a place that joins the
 * clock comes off, and the list only falls.
 */
// list: web-own-frames
const OWN_FRAMES: Record<string, number> = {
  "apps/agents/pane/src/thread/Find.tsx": 1,
  "apps/agents/pane/src/thread/Quote.tsx": 1,
  "apps/browser/pane/src/Lend.tsx": 1,
  "apps/files/pane/src/FilePane.tsx": 2,
  "apps/files/pane/src/TreePane.tsx": 8,
  "apps/files/pane/src/ViewParts.tsx": 1,
  "apps/files/pane/src/thumbs.ts": 1,
  "apps/files/pane/src/views/edit.tsx": 1,
  "apps/files/pane/src/views/hex.tsx": 1,
  "apps/files/pane/src/views/pdf.tsx": 1,
  "apps/git/pane/src/DiffPane.tsx": 1,
  "apps/git/pane/src/folds.ts": 1,
  // The browser's own frames, for a host that hands it no clock.
  "client/ghostty/src/t3/surface.ts": 1,
  "client/ui/src/components/code-file.tsx": 4,
  "client/ui/src/components/file-tree.tsx": 3,
  "client/ui/src/components/line-comment.tsx": 1,
  "client/web/src/sidebar/list/Edge.tsx": 1,
  "client/web/src/tiling/reorder.ts": 1,
  "client/web/src/tiling/useMoving.ts": 2,
  "client/web/src/titles/Title.tsx": 2,
}

const asking = Object.fromEntries(
  drawing.flatMap((file) => {
    const found = readFileSync(file, "utf8").match(
      /\brequestAnimationFrame\s*\(/g
    )
    return found ? [[relative(root, file), found.length]] : []
  })
)
const { [CLOCK]: clock, ...own } = asking

test("nothing more asks for a frame of its own than the list holds, but the clock", () => {
  expect(clock).toBe(1)
  for (const [file, count] of Object.entries(own))
    expect(count, `${file} asks for a frame itself`).toBeLessThanOrEqual(
      OWN_FRAMES[file] ?? 0
    )
})

test("a place that joins the clock comes off the list", () => {
  expect(own).toEqual(OWN_FRAMES)
})

/** What a Tile is in the page and how the Tiling configures it
 * (`@banda/ui/lib/tile`), past what a Pane reads (`tileOf`, `useTile`). */
const TILE_LIB = "client/ui/src/lib/tile.ts"

/**
 * The files that configure a Tile (ADR 0088, decision 4): the Tiling, as
 * it draws its Tiles and works out which show, and the Drawer, whose Tile
 * hides once it slid away. A Pane only reads its Tile; one that gave its
 * own a state would draw over what the Tiling worked out. A file that no
 * longer configures one leaves the list.
 */
const CONFIGURING = [
  "client/web/src/tiling/PaneFrame.tsx",
  "client/web/src/tiling/tiles.ts",
  "client/web/src/window/Drawer.tsx",
]

test("only the Tiling configures a Tile, as the list holds", () => {
  const configuring = drawing
    .filter((file) => relative(root, file) !== TILE_LIB)
    .filter((file) =>
      /\b(?:TileBox|holdTile|boxOf)\b/.test(readFileSync(file, "utf8"))
    )
    .map((file) => relative(root, file))
    .sort()
  expect(configuring).toEqual(CONFIGURING)
})

/**
 * What still sizes what a Pane draws by an observer of its own, outside
 * the resize gate (`@banda/ui/lib/tile`), by its file and how many it
 * makes: its size comes from its Tile once it reads it there, and it
 * leaves the list, which only falls. The terminal and the browser's page
 * read their Tiles' (ADR 0088, decision 5).
 */
// list: web-sizing
const SIZING: Record<string, number> = {
  // T3's own, for a host that says no size: Banda's terminal hears its
  // Tile's, so it makes none.
  "client/ghostty/src/t3/lib/observeResize.ts": 1,
  // An image fitted to its stage, under the file view's bar; it reads its
  // Tile once the Person's pick says when a size settles (the client's
  // plan, P7).
  "apps/files/pane/src/views/image.tsx": 1,
}

/**
 * What else observes a size, as it should, by its file and how many it
 * makes: a part inside a Pane laid out by the Pane itself, a list it
 * windows, or the Tiling's own boxes and the pages' layer. None sizes a
 * Pane's content to its Tile. A new one is added on purpose, with what it
 * measures.
 */
const MEASURING: Record<string, number> = {
  // A Visual's frame guesses its height from its width, in a Thread.
  "apps/agents/pane/src/visual/Frame.tsx": 1,
  // The browser's top row of tabs, laid out by its Pane: which tabs it
  // holds whole, for its +N (#291).
  "apps/browser/pane/src/TabsInView.tsx": 1,
  // The window's size, which moves every page; each slot's own comes from
  // its Tile.
  "apps/browser/pane/src/pages.ts": 1,
  // Files: the film's items drawn in view, the newest column kept in view,
  // the crumbs that fit the path bar, and a view's width for its parts.
  "apps/files/pane/src/Columns.tsx": 1,
  "apps/files/pane/src/Gallery.tsx": 1,
  "apps/files/pane/src/PathBar.tsx": 1,
  "apps/files/pane/src/views/near.ts": 1,
  // A list's own window, and a part's own width for its layout.
  "client/ui/src/components/virtual-list.tsx": 1,
  "client/ui/src/hooks/use-wider-than.ts": 1,
  // The Tiling's own boxes: the overview's room, a Strip's room, and the
  // Group plates' pieces.
  "client/web/src/tiling/Overview.tsx": 1,
  "client/web/src/tiling/Strip.tsx": 1,
  "client/web/src/tiling/usePlates.ts": 1,
}

const observing = Object.fromEntries(
  drawing.flatMap((file) => {
    const found = readFileSync(file, "utf8").match(/\bnew ResizeObserver\s*\(/g)
    return found ? [[relative(root, file), found.length]] : []
  })
)

test("a Pane's content takes its size from its Tile, through the gate's one observer", () => {
  const { [TILE_LIB]: gate, ...others } = observing
  expect(gate).toBe(1)
  expect(others).toEqual({ ...SIZING, ...MEASURING })
})

test("a Pane's props carry no state of its Tile: it reads it", () => {
  const props = readFileSync(join(app, "ui/src/pane.ts"), "utf8").match(
    /export type PaneProps<A> = \{\n([\s\S]*?)\n\}/
  )
  expect(props).not.toBeNull()
  const fields = [...props![1].matchAll(/^ {2}(\w+)\??:/gm)].map(
    (found) => found[1]
  )
  expect(fields).toContain("focused")
  expect(
    fields.filter((field) =>
      /^(?:tile|configure|state|visible|hidden|shown|moving)$/.test(field)
    )
  ).toEqual([])
})

/**
 * What draws on a terminal's canvas (ADR 0088, step P4): its renderer,
 * with the glyphs it draws itself. The renderer keeps what each row of
 * the canvas shows, and draws only the rows that differ from it, or moves
 * them as the screen scrolls: anything else drawn there would stay on
 * screen, or be moved with them, until the row changed.
 */
const TERMINAL_DRAWING = [
  "client/ghostty/src/glyphs.ts",
  "client/ghostty/src/t3/renderer.ts",
]

test("only the terminal's renderer draws on its canvas", () => {
  const terminal = join(app, "ghostty/src")
  const drawingThere = drawing
    .filter((file) => file.startsWith(terminal))
    .filter((file) =>
      /\.(?:fillText|strokeText|fillRect|strokeRect|clearRect|drawImage|putImageData)\(/.test(
        readFileSync(file, "utf8")
      )
    )
    .map((file) => relative(root, file))
    .sort()
  expect(drawingThere).toEqual(TERMINAL_DRAWING)
})

/**
 * A mark's rank (`MARK_ORDER`) is read only to pick the loudest of a few:
 * each line that reads it is listed here, by its file. What calls has one
 * order, the Person's sidebar arrangement, which the sidebar list, the
 * bar's counts and Alt+U go by (ADR 0087, decision 8), so no list sorts
 * by the rank. A line that goes leaves the list; a new one is added on
 * purpose.
 */
const RANKING = [
  // `loudest`
  "client/ui/src/lib/mark-state.ts",
  // the loudest of what an Agent's Thread calls about
  "client/web/src/calls/fold.ts",
  // the loudest chime, and whether it is louder than the last
  "platform/notifications/pane/src/sound.ts",
  "platform/notifications/pane/src/sound.ts",
]

test("a mark's rank is read only to pick the loudest, where the list holds", () => {
  const reading = drawing
    .flatMap((file) =>
      readFileSync(file, "utf8")
        .split("\n")
        .filter((line) => /\bMARK_ORDER\[/.test(line))
        .map(() => relative(root, file))
    )
    .sort()
  expect(reading).toEqual(RANKING)
})

/**
 * What calls has one order, the Person's arrangement of the sidebar (ADR
 * 0087, decision 8; the plan's §6.3): the sidebar list, and the small
 * inbox the bar's counts open with it, the counts themselves and Alt+U
 * each take what the sidebar draws from `sidebarOf`, and only
 * `sidebarOf` works the arrangement out, so the engine can give it in its
 * place (SE7). Each places another machine's Threads alike (ADR 0079,
 * decision 4; #999): the list and the counts take the other machines
 * from `useElsewhere` in `useDrawn`, by its sources, and Alt+U takes them on the key,
 * through `useOrderNow`. Alt+U sorts what it shows by its keys in
 * `byOrder`: the sidebar list's file, the counts', Alt+U's, and a file
 * that reads a place in it, as Alt+U's start does, sort nothing by
 * themselves. What a file takes is read in each form of import and
 * re-export (`valuesTaken`), and neither the rows' module nor
 * `sidebarOf`'s is taken whole, so none gathers the rows by another
 * name. Outside the sidebar they come through its door
 * (`sidebar/index.ts`), which hands `useOrderNow`, `byOrder` and
 * `placeIn` on and never `sidebarOf` itself.
 */
test("the sidebar list, the counts and Alt+U go by one order", () => {
  const sidebar = join(app, "web/src/sidebar")
  const rowing = join(sidebar, "model/rows")
  const deciding = join(sidebar, "model/drawn")
  const ordering = join(sidebar, "model/order")
  const using = join(sidebar, "list/useOrdered")
  const taken = new Map(
    sources(join(app, "web/src"), { tests: false }).map((file) => [
      relative(app, file),
      valuesTaken(readFileSync(file, "utf8"), file),
    ])
  )
  // The door, and what a file takes of the order's module: by itself
  // inside the sidebar, through the door outside it.
  const door = "web/src/sidebar/index.ts"
  const ofOrder = (of: Record<string, string[]>) => [
    ...(of[ordering] ?? []),
    ...(of[sidebar] ?? []),
  ]
  const taking = (module: string, name: string) =>
    [...taken]
      .filter(
        ([file, of]) =>
          file !== door &&
          (module === ordering ? ofOrder(of) : (of[module] ?? [])).includes(
            name
          )
      )
      .map(([file]) => file)
  expect([
    ...taking(rowing, "*"),
    ...taking(deciding, "*"),
    ...taking(ordering, "*"),
  ]).toEqual([])
  expect(taken.get(door)?.[ordering]?.toSorted()).toEqual([
    "byOrder",
    "placeIn",
    "useOrderNow",
  ])
  expect(taken.get(door)?.[deciding]).toBeUndefined()
  expect(taking(rowing, "rowsOf")).toEqual(["web/src/sidebar/model/drawn.ts"])
  const list = "web/src/sidebar/list/useOrdered.ts"
  const counts = "web/src/sidebar/bar/Counts.tsx"
  const altU = "web/src/window/parts.ts"
  // Only the list's hook and Alt+U's ask `sidebarOf`, each with the
  // other machines; the counts and the list take its answer from them.
  expect(taking(deciding, "sidebarOf").toSorted()).toEqual([
    "web/src/sidebar/list/useOrdered.ts",
    "web/src/sidebar/model/order.ts",
  ])
  // The other machines come in with the rows' other sources, which only
  // the list's hook reads (ADR 0143, decision 4).
  const origin = join(sidebar, "sources")
  expect(taken.get("web/src/sidebar/sources.ts")?.[ordering]).toContain(
    "useElsewhere"
  )
  expect(taking(origin, "useSources")).toEqual([list])
  expect(taking(using, "useDrawn")).toEqual([counts])
  expect(taking(ordering, "useOrderNow")).toEqual([altU])
  // The parts that draw the list take its order as it comes.
  const drawing = [
    "Sidebar.tsx",
    "SectionView.tsx",
    "HostPart.tsx",
    "ThreadRow.tsx",
  ].map((file) => `web/src/sidebar/list/${file}`)
  expect(readFileSync(join(app, "web/src/calls/sight.ts"), "utf8")).toMatch(
    /\bbyOrder\(/
  )
  const placing = taking(ordering, "placeIn")
  expect(placing).toEqual(["web/src/calls/sight.ts"])
  const counting = ["web/src/sidebar/model/drawn.ts", counts]
  for (const file of [...counting, ...placing, list, ...drawing, altU])
    expect(readFileSync(join(app, file), "utf8"), file).not.toMatch(
      /\.(?:sort|toSorted)\(/
    )
})

/**
 * Where the Tiling makes an ID of its own (`newId`, or the browser's
 * `randomUUID`), by file. What a change makes takes IDs derived from its
 * command's ID (ADR 0088, decision 11), so these are all there are:
 * `model.ts`'s, for what the view works out, which reach the engine only
 * in the arrangement of the very first start, sent once; `store.ts`'s, for
 * that arrangement's Group; and `useTiling.ts`'s, each change's command
 * ID. None joins the list, and the counts only fall.
 */
// list: web-making-ids
const MAKING_IDS: Record<string, number> = {
  "web/src/tiling/model.ts": 5,
  "web/src/tiling/store.ts": 1,
  "web/src/tiling/useTiling.ts": 1,
}

const making = Object.fromEntries(
  sources(join(app, "web/src/tiling"), { tests: false }).flatMap((file) => {
    const found = readFileSync(file, "utf8").match(/\bnewId\(|\brandomUUID\(/g)
    return found ? [[relative(app, file), found.length]] : []
  })
)

test("the Tiling makes no more IDs of its own than the list holds", () => {
  for (const [file, count] of Object.entries(making))
    expect(count, `${file} makes an ID`).toBeLessThanOrEqual(
      MAKING_IDS[file] ?? 0
    )
})

test("a place that no longer makes one comes off the list", () => {
  expect(making).toEqual(MAKING_IDS)
})

/**
 * A key's change is drawn at once, before the engine answers (ADR 0088,
 * decision 11): the Tiling's controller awaits nothing. keys.spec.ts
 * holds the rest, as no frame begins between a key and its commit.
 */
test("the Tiling's controller waits on no answer to draw a change", () => {
  const file = readFileSync(join(app, "web/src/tiling/useTiling.ts"), "utf8")
  expect(file.match(/\bawait\b/g)).toBeNull()
})

/** Every page part's code: the Window's, `@banda/ui`'s and each module's
 * Pane part's; not what only tests use. */
const pageFiles = pageCode.flatMap((folder) =>
  sources(folder, { tests: false })
)

/** The Apps, by their ids: the modules in `apps/` (ADR 0062, decision 11),
 * not the platform's. */
const APPS = new Set(
  [...folders]
    .filter(([, folder]) => folder.startsWith(join(root, "apps")))
    .map(([id]) => id)
)

/**
 * A Thread's verbs are Threads' item actions (ADR 0087, decision 12): no
 * page code but Threads' names one by its id, as the Window did, and none
 * imports the `Listing` a module gave the Window before them. The Window
 * finds an Item's by what each does, and runs it by the id it gives.
 */
test("no page code but Threads' names a Thread's verb", () => {
  const threads = join(root, "apps/agents/pane/src")
  // What others may name of a Thread's: New Thread, an intent with B8, the
  // facts they hear, and the Slots they fill, of its details card and of
  // what docks on its composer. Any other `task.…` or `thread.…`, a template's
  // too, is a verb.
  const others = new Set([
    "task.new",
    "thread.started",
    "thread.rewound",
    "thread.details",
    "thread.docked",
  ])
  const verb = (what: string) =>
    ((what.startsWith("task.") || what.startsWith("thread.")) &&
      !others.has(what)) ||
    /^agents\.(?:previous-title|make-project|archive-task|delete-task)$/.test(
      what
    )
  const listing = /[{,]\s*(?:type\s+)?Listing\s*[,}]/
  const naming = pageFiles
    .filter((file) => !file.startsWith(threads))
    .flatMap((file) => {
      const text = readFileSync(file, "utf8")
      return [
        ...appStrings(text, file).filter(verb),
        ...(listing.test(text) ? ["Listing"] : []),
      ].map((what) => `${relative(root, file)}: ${what}`)
    })
  expect(naming).toEqual([])
})

/**
 * A machine's settings files are followed in one place (#3345):
 * `useMachineFiles`, which reads each again as its machine says it
 * changed. Settings' rows, Files' pins and the browser's sites each did it
 * by hand. `useAgentsTold` hears only that `agents.toml` was told, for who
 * asks the Harnesses what follows from it, and reads no file. The stream
 * has two names, as the contract says them.
 */
test("the page follows a machine's settings files in one hook", () => {
  const following = pageFiles
    .filter((file) =>
      /\b(?:keys\.settings_|settings\.)changed\b/.test(code(file))
    )
    .map((file) => relative(join(app, "ui/src/hooks"), file))
  expect(following.sort()).toEqual(["use-machine-files.ts", "use-starts-on.ts"])
})

/**
 * No module global asks the focused Thread's card to show, or says which
 * cards are drawn (ADR 0087, decision 12): Threads' own action opens a
 * part of its rows, as git's Switch branch runs it, and git keeps what it
 * draws.
 */
test("@banda/ui holds no global of a Thread's details card", () => {
  const globals = /\b(?:askDetails|hearAsks|showDetails|detailsShown)\b/
  const holding = sources(join(app, "ui/src"), { tests: false })
    .filter((file) => globals.test(readFileSync(file, "utf8")))
    .map((file) => relative(root, file))
  expect(holding).toEqual([])
})

/**
 * Where the Window still asks an App's engine part by a method's name
 * (`engine.call`, `engine.command`), by file, once for each place: the
 * App's own parts ask theirs. None joins the list, and one that goes
 * leaves it.
 */
// list: web-app-methods
const APP_METHODS = [
  // The read a window's file act checks its file with, on the machine of
  // the file's Project, in place of this device's disk (ADR 0106, step 3a);
  // it moves into the Files App (#1441).
  "web/src/window/actions.ts: files.stat",
]

test("the Window asks an App's engine part by name no more than the list holds", () => {
  const method = /\.(?:command|call)\(\s*["'`]([a-z]+)\.([\w.-]+)["'`]/g
  const asking = sources(join(app, "web/src"), { tests: false }).flatMap(
    (file) =>
      [...readFileSync(file, "utf8").matchAll(method)]
        .filter(([, of]) => APPS.has(of))
        .map(([, of, name]) => `${relative(app, file)}: ${of}.${name}`)
  )
  expect(asking).toEqual(APP_METHODS)
})

/**
 * Where an App runs another App's action by its id (`run`), by file, once
 * for each place: an intent takes its place (B8). The Window's actions and
 * the platform's are not another App's. None joins the list, and one
 * that goes leaves it.
 */
// list: web-app-runs
const APP_RUNS = [
  "apps/agents/pane/src/thread/Thread.tsx: browser.open",
  "apps/agents/pane/src/thread/run-line.ts: terminal.run",
  "apps/files/pane/src/views/markdown.tsx: browser.open",
  "apps/git/pane/src/index.ts: agents.task.details",
  "apps/terminal/pane/src/Servers.tsx: browser.open",
  "apps/terminal/pane/src/TerminalPane.tsx: browser.open",
]

test("an App runs another App's action by its id no more than the list holds", () => {
  const owner = new Map(
    modules.flatMap((module) =>
      [...module.actions, ...module.items].map((action) => [
        action.id,
        module.id,
      ])
    )
  )
  const running = /\brun(?:\?\.)?\(\s*["'`]([\w.-]+)["'`]/g
  const runs = [...APPS].flatMap((id) => {
    const folder = join(folders.get(id)!, "pane/src")
    if (!existsSync(folder)) return []
    return sources(folder, { tests: false }).flatMap((file) =>
      [...readFileSync(file, "utf8").matchAll(running)]
        .map(([, action]) => action)
        .filter((action) => {
          const of = owner.get(action)
          return of !== undefined && of !== id && APPS.has(of)
        })
        .map((action) => `${relative(root, file)}: ${action}`)
    )
  })
  expect(runs.sort()).toEqual(APP_RUNS)
})

/**
 * Where an App writes the title field's store, a module global in
 * `@banda/ui` the Window's title and row read (#861): Threads asks for the
 * field by the Window's actions once the store is the Window's again. None
 * joins the list, and one that goes leaves it.
 */
// list: web-naming-store
const NAMING_STORE = ["apps/agents/pane/src/list/items.ts"]

test("an App reaches the title field's store no more than the list holds", () => {
  const reaching = pageFiles
    .filter((file) => file.startsWith(join(root, "apps")))
    .filter((file) =>
      imports(readFileSync(file, "utf8")).includes("@banda/ui/lib/naming")
    )
    .map((file) => relative(root, file))
  expect(reaching).toEqual(NAMING_STORE)
})

/**
 * Where the Window finds an item action by what it does
 * (`ItemAction.does`), by file, once for each place: a stand-in for the
 * intents of B8 (#862). None joins the list, and one that goes leaves it.
 */
// list: web-by-does
const BY_DOES = [
  "web/src/menu/menu.ts: action.does",
  "web/src/sidebar/list/LaterPicker.tsx: itemActionOf",
  "web/src/sidebar/list/LaterPicker.tsx: itemActionOf",
  "web/src/sidebar/list/SectionView.tsx: itemActionOf",
  "web/src/sidebar/list/useActs.ts: itemActionOf",
  "web/src/sidebar/model/undo.ts: itemActionOf",
  "web/src/titles/Title.tsx: itemActionOf",
  "web/src/titles/Title.tsx: itemActionOf",
  "web/src/titles/Title.tsx: itemActionOf",
  "web/src/window/items.ts: action.does",
  "web/src/window/items.ts: itemActionOf",
]

test("the Window finds an item action by what it does no more than the list holds", () => {
  const finding = /(?<!function )\bitemActionOf(?=\()|\baction\.does\b/g
  const places = sources(join(app, "web/src"), { tests: false }).flatMap(
    (file) =>
      (readFileSync(file, "utf8").match(finding) ?? []).map(
        (what) => `${relative(app, file)}: ${what}`
      )
  )
  expect(places.sort()).toEqual(BY_DOES)
})

/**
 * The page's stores kept in a module, not one per Window (#863), by file,
 * over all the page's code: the Window's, the core's, `@banda/ui`'s and
 * each module's Pane part. Most hold what an unlisted action sets for a
 * part to draw: the Later's picker, the new Project's field and the
 * limits' look a refused write answers (#1020); Threads' holds the
 * Person's marks on their way to a host (ADR 0096). The core keeps none
 * (ADR 0089). None joins the list, and one that goes leaves it.
 */
// list: web-module-stores
const MODULE_STORES = [
  "apps/agents/pane/src/list/sent.ts: sent",
  "client/web/src/sidebar/list/LaterPicker.tsx: picking",
  "client/web/src/titles/MakeProject.tsx: making",
  "platform/harnesses/pane/src/look.ts: picked",
]

test("the page keeps no more stores in a module than the list holds", () => {
  const store = /^(?:export )?const (\w+) = new Store\b/gm
  const kept = pageCode
    .flatMap((folder) => sources(folder, { tests: false }))
    .flatMap((file) =>
      [...readFileSync(file, "utf8").matchAll(store)].map(
        ([, name]) => `${relative(root, file)}: ${name}`
      )
    )
  expect(kept.sort()).toEqual(MODULE_STORES)
})

/**
 * Each Slot is read in one place, by its owner (ADR 0082, decision 8):
 * Threads draws its details card and what docks on its composer, each
 * through one part, the Tiling a Pane's header and its
 * tile's label in the Overview, through one part, and Harnesses a spent
 * account in the limits widget, Settings a Project's rows from the
 * Apps on its page, and the Bar's bell the last notices. Only the Window gives
 * what fills them, as it gives the previewers; no module gives a Slot's
 * fillers a field of its own, as `threadDetails` was.
 */
const SLOT_READERS = {
  "account.starts": "platform/harnesses/pane/src/accounts/AccountPage.tsx",
  "bar.bell": "client/web/src/bar/bell/Bell.tsx",
  "limits.account": "platform/harnesses/pane/src/LimitsWidget.tsx",
  "pane.header": "client/web/src/tiling/PaneSlot.tsx",
  "project.settings": "client/web/src/settings/ProjectsSettings.tsx",
  "settings.accounts": "apps/agents/pane/src/settings/Section.tsx",
  "thread.details": "apps/agents/pane/src/thread/Details.tsx",
  "thread.docked": "apps/agents/pane/src/thread/Docked.tsx",
  "task.connect": "apps/agents/pane/src/thread/Start.tsx",
  "task.signin": "apps/agents/pane/src/thread/signs-in.tsx",
  "task.signin_elsewhere": "apps/agents/pane/src/composer/WhoPicker.tsx",
}

test("each Slot is read in one place, and only the Window gives what fills them", () => {
  // By its name as it is written: a Slot read by a name worked out is
  // not one place.
  const read = pageFiles.flatMap((file) =>
    [
      ...readFileSync(file, "utf8").matchAll(/\buseSlot\(\s*([^)]*?)\s*\)/g),
    ].map(([, slot]) => [
      slot.replace(/^"([\w.]+)"$/, "$1"),
      relative(root, file),
    ])
  )
  expect(Object.fromEntries(read)).toEqual(SLOT_READERS)
  expect(read).toHaveLength(Object.keys(SLOT_READERS).length)
  // Nor by `useSlot` under another name; and what fills them all is
  // built only where the Window gives it.
  const naming = (word: RegExp) =>
    pageFiles
      .filter((file) => word.test(readFileSync(file, "utf8")))
      .map((file) => relative(root, file))
      .sort()
  expect(naming(/\buseSlot\b/)).toEqual(
    [...Object.values(SLOT_READERS), "client/ui/src/slots.ts"].sort()
  )
  expect(naming(/\bslotsOf\b/)).toEqual([
    "client/web/src/App.tsx",
    "client/web/src/registry.tsx",
    "client/web/src/window/Popped.tsx",
  ])
  const giving = pageFiles
    .filter((file) => /<Slots\s+value=/.test(readFileSync(file, "utf8")))
    .map((file) => relative(root, file))
    .sort()
  expect(giving).toEqual([
    "client/web/src/App.tsx",
    "client/web/src/window/Popped.tsx",
  ])
  const around = pageFiles
    .filter((file) => file !== join(app, "ui/src/slots.ts"))
    .filter((file) =>
      /\buseContext\(\s*Slots\b|\bthreadDetails\b/.test(
        readFileSync(file, "utf8")
      )
    )
    .map((file) => relative(root, file))
  expect(around).toEqual([])
})

/**
 * A Pane's header gives what fills it the Pane alone (#943): its Project,
 * its args and where it is drawn, never an Item, so no App is handed
 * another's. By what `HeaderProps` declares, in each of its forms.
 */
test("a Pane's header gives what fills it the Pane alone", () => {
  const file = join(app, "ui/src/slots.ts")
  const { statements } = ts.createSourceFile(
    file,
    readFileSync(file, "utf8"),
    ts.ScriptTarget.Latest,
    true
  )
  const header = statements
    .filter(ts.isTypeAliasDeclaration)
    .find(({ name }) => name.text === "HeaderProps")
  expect(header).toBeDefined()
  // Its keys, through each form it joins; a type named among them, not
  // as a key's, would hide what it gives.
  const keysOf = (node: ts.TypeNode): string[] =>
    ts.isTypeLiteralNode(node)
      ? node.members.map((member) =>
          member.name && ts.isIdentifier(member.name)
            ? member.name.text
            : member.getText()
        )
      : ts.isIntersectionTypeNode(node) || ts.isUnionTypeNode(node)
        ? node.types.flatMap(keysOf)
        : ts.isParenthesizedTypeNode(node)
          ? keysOf(node.type)
          : [`type ${node.getText()}`]
  const keys = new Set(keysOf(header!.type))
  expect([...keys].sort()).toEqual(["at", "calling", "pane", "project"])
  // And the Slot gives `HeaderProps` itself: nothing joined to it there.
  const slots = statements
    .filter(ts.isTypeAliasDeclaration)
    .find(({ name }) => name.text === "SlotProps")?.type
  const given =
    slots && ts.isTypeLiteralNode(slots)
      ? slots.members.find(
          (member) => member.name?.getText() === '"pane.header"'
        )
      : undefined
  expect(
    given && ts.isPropertySignature(given) ? given.type?.getText() : given
  ).toBe("HeaderProps")
})

/**
 * What the Apps list reaches them from the Window alone, through the kit
 * (`hooks/use-item.ts`), until B7a gives the Item a store of its own: only
 * the Window's `Kept` gives it, and only the Window's root draws a `Kept`,
 * by any name, so a popped-out Pane's window, which is given no Items,
 * never draws a Mark by its kind's icon. The files that read an Item by
 * it are listed: it lets any App read every Item, so only what fills a
 * Pane's header with its own does, and the list only falls. The Window's
 * pill over a Pane on a machine out of reach reads none: the line that
 * says what waits tells it so (`useSayWaiting`, #4130).
 */
// list: web-item-readers
const ITEM_READERS = ["apps/agents/pane/src/list/header.tsx"]

/** Who says that a line of theirs tells what waits for an Item
 * (`useSayWaiting`), so the Window's pill over its Pane counts none of
 * those (#4130): any App could hide another's count by it, so only the
 * line where an Arc's chat stopped does. */
// list: web-waits-sayers
const WAITS_SAYERS = ["apps/agents/pane/src/thread/ArcAway.tsx"]

/** Who reads the Tasks a Thread's Agent started (`useStarted`), of every
 * Project: the tab of the Tasks an Arc leads alone (#3886). It names the
 * Thread and gets its children, never every Item. */
// list: web-started-readers
const STARTED_READERS = ["apps/agents/pane/src/thread/LedPane.tsx"]

/** Who reads the title of another machine's Task by its ID
 * (`useTitleElsewhere`): the title after an Arc's wake line alone (#4729).
 * It gets the title, never an Item. */
// list: web-title-readers
const TITLE_READERS = ["apps/agents/pane/src/entries/parts/NoticeTask.tsx"]

/** What `file` takes, by name, or `*` for all of it, of each module
 * whose path, as `file` writes it, `from` matches: by an import, or an
 * export from it. */
function takenOf(
  file: string,
  from: (path: string, file: string) => boolean
): string[] {
  const { statements } = ts.createSourceFile(
    file,
    readFileSync(file, "utf8"),
    ts.ScriptTarget.Latest
  )
  return statements.flatMap((statement) => {
    if (
      !ts.isImportDeclaration(statement) &&
      !ts.isExportDeclaration(statement)
    )
      return []
    const path = statement.moduleSpecifier
    if (!path || !ts.isStringLiteral(path) || !from(path.text, file)) return []
    const named = ts.isImportDeclaration(statement)
      ? statement.importClause?.namedBindings
      : statement.exportClause
    return named && (ts.isNamedImports(named) || ts.isNamedExports(named))
      ? named.elements.map(
          ({ name, propertyName }) => (propertyName ?? name).text
        )
      : ["*"]
  })
}

/** The functions of `file` that draw an element `tag`, or `tag.Provider`,
 * by name: one for each it draws, `?` for one with no name of its own. */
function drawingIn(file: string, tag: string): string[] {
  const drawing: string[] = []
  const visit = (node: ts.Node) => {
    if (
      (ts.isJsxOpeningElement(node) || ts.isJsxSelfClosingElement(node)) &&
      [tag, `${tag}.Provider`].includes(node.tagName.getText())
    ) {
      let around = node.parent
      while (!ts.isFunctionLike(around) && !ts.isSourceFile(around))
        around = around.parent
      drawing.push(
        ts.isFunctionDeclaration(around) && around.name ? around.name.text : "?"
      )
    }
    ts.forEachChild(node, visit)
  }
  visit(
    ts.createSourceFile(
      file,
      readFileSync(file, "utf8"),
      ts.ScriptTarget.Latest,
      true,
      ts.ScriptKind.TSX
    )
  )
  return drawing
}

/** The files of `files` that draw an element `tag`, or `tag.Provider`. */
function drawingTag(files: readonly string[], tag: string): string[] {
  return files
    .filter((file) => file.endsWith(".tsx"))
    .filter((file) => drawingIn(file, tag).length > 0)
    .map((file) => relative(root, file))
    .sort()
}

test("only the Window gives the Apps what they list, and only what fills a Pane's header reads it", () => {
  const kit = join(app, "ui/src/hooks/use-item.ts")
  const here = join(app, "web/src/window/here")
  // Who takes `name` of a module `from` matches, under any name of
  // their own.
  const taking = (name: string, from: Parameters<typeof takenOf>[1]) =>
    pageFiles
      .filter((file) =>
        takenOf(file, from).some((one) => one === name || one === "*")
      )
      .map((file) => relative(root, file))
      .sort()
  const fromKit = (path: string, file: string) =>
    file !== kit && /(^|\/)use-item$/.test(path)
  expect(taking("useItem", fromKit)).toEqual(ITEM_READERS)
  expect(taking("useStarted", fromKit)).toEqual(STARTED_READERS)
  expect(taking("useTitleElsewhere", fromKit)).toEqual(TITLE_READERS)
  expect(
    taking("useSayWaiting", (path) => path === "@banda/core/react")
  ).toEqual(WAITS_SAYERS)
  expect(taking("ItemsContext", fromKit)).toEqual([
    "client/web/src/window/here.tsx",
  ])
  // Only `Kept` gives it, and only the root takes `Kept`: no wrapper of
  // another name gives a window the items.
  expect(drawingTag(pageFiles, "ItemsContext")).toEqual([
    "client/web/src/window/here.tsx",
  ])
  expect(drawingIn(`${here}.tsx`, "ItemsContext")).toEqual(["Kept"])
  expect(
    taking("Kept", (path, file) => join(dirname(file), path) === here)
  ).toEqual(["client/web/src/window/Shell.tsx"])
  expect(drawingTag(pageFiles, "Kept")).toEqual([
    "client/web/src/window/Shell.tsx",
  ])
})

/**
 * What the Tiling's parts read of it, its workspaces as it draws them,
 * the workspaces set aside and the Flow this device shows
 * (`tiling/kept.ts`), only the Window's `Kept` gives, as it gives the
 * items and Here, and only the Window's root draws a `Kept` (above). The
 * workspaces are read by selector alone (`useTiled`): no file but
 * `Kept`'s takes their context.
 */
test("only the Window's Kept gives the Tiling's workspaces, the aside and the Flow here, and the workspaces are read by selector", () => {
  const here = join(app, "web/src/window/here.tsx")
  for (const tag of ["TilingContext", "AsideContext", "FlowContext"]) {
    expect(drawingTag(pageFiles, tag), tag).toEqual([
      "client/web/src/window/here.tsx",
    ])
    expect(drawingIn(here, tag), tag).toEqual(["Kept"])
  }
  const kept = join(app, "web/src/tiling/kept")
  const taking = pageFiles
    .filter((file) =>
      takenOf(file, (path, file) => join(dirname(file), path) === kept).some(
        (name) => name === "TilingContext" || name === "*"
      )
    )
    .map((file) => relative(root, file))
  expect(taking).toEqual(["client/web/src/window/here.tsx"])
})

/**
 * The window's old marks (ADR 0096, decision 9): their keys stay, read
 * only, for one stable release, for the move to read. Only the move, and
 * the renaming that brings older names to them first, name them: no page
 * code keeps a mark there again. One that no longer names them leaves the
 * list.
 */
const OLD_MARKS = [
  "apps/agents/pane/src/list/marks-moved.ts",
  "client/web/src/renamed.ts",
]

test("only the move names the window's old marks' keys", () => {
  const old = /["'`]banda\.(?:agents\.seen|sidebar\.archived(?:-before)?)["'`]/
  const naming = pageFiles
    .filter((file) => old.test(readFileSync(file, "utf8")))
    .map((file) => relative(root, file))
  expect(naming.sort()).toEqual(OLD_MARKS)
})

/** The client's core (ADR 0089, decision 1), its code and its tests. A
 * `testing.ts` holds what its tests share, and is read as one. */
const core = join(app, "core/src")
const coreFiles = sources(core)
const isTest = (file: string) => /\.test\.tsx?$|testing\.ts$/.test(file)
const coreCode = coreFiles.filter((file) => !isTest(file))
/** Whether `file` is in `folder`, at any depth. */
const inside = (folder: string, file: string) => file.startsWith(folder + sep)

/**
 * The core imports itself, the contract and, in its bindings, React,
 * nothing more (ADR 0089, decision 11), as the lint holds it too: no kit,
 * no page, no desktop, no App, no Node. Its main files never import its
 * bindings, and its bindings import its main files, not their barrel. A
 * test may use its runner and what the tests share, which only a test
 * takes, and one of the bindings may draw to text.
 */
test("the core imports only itself, the contract, and React in its bindings", () => {
  const bindings = join(core, "react")
  expect(coreFiles).toContain(join(core, "index.ts"))
  const outside = coreFiles.flatMap((file) => {
    const binding = inside(bindings, file)
    const allowed = (name: string) => {
      if (/^\.\.?\//.test(name)) {
        const to = join(dirname(file), name)
        return (
          inside(core, to) &&
          (binding || !(to === bindings || inside(bindings, to))) &&
          !(binding && to === join(core, "index")) &&
          (isTest(file) || !isTest(`${to}.ts`))
        )
      }
      return (
        /^@banda\/contract(\/[\w-]+)?$/.test(name) ||
        (binding && name === "react") ||
        (isTest(file) && name === "vitest") ||
        (isTest(file) && binding && name === "react-dom/server")
      )
    }
    return imports(readFileSync(file, "utf8"))
      .filter((name) => !allowed(name))
      .map((name) => `${relative(app, file)}: ${name}`)
  })
  // The bindings' barrel re-exports the core whole: its one way to it.
  expect(outside).toEqual(["core/src/react/index.ts: ../index"])
})

/** Where `source`, the code of `file`, reads a global only a device has,
 * by its name, once for each place: `window.…`, `document.…`,
 * `localStorage.…` and the like, as TypeScript reads it, so a comment
 * that names one is not a place. */
function deviceGlobals(source: string, file: string): string[] {
  const device = new Set([
    "window",
    "document",
    "localStorage",
    "sessionStorage",
    "navigator",
    "location",
  ])
  const found: string[] = []
  const visit = (node: ts.Node): void => {
    if (
      (ts.isPropertyAccessExpression(node) ||
        ts.isElementAccessExpression(node)) &&
      ts.isIdentifier(node.expression) &&
      device.has(node.expression.text)
    )
      found.push(node.expression.text)
    ts.forEachChild(node, visit)
  }
  visit(ts.createSourceFile(file, source, ts.ScriptTarget.Latest))
  return found
}

/**
 * The core reads no device (ADR 0089, decision 1): no `window.banda`, and
 * no global only a browser or the desktop has. What it needs of the device
 * comes through the Window's port.
 */
test("the core reads no device", () => {
  const reading = coreFiles.flatMap((file) => {
    const source = readFileSync(file, "utf8")
    return [
      ...(desktopReads(source, file) > 0 ? ["window.banda"] : []),
      ...deviceGlobals(source, file),
    ].map((what) => `${relative(app, file)}: ${what}`)
  })
  expect(reading).toEqual([])
})

/** The core names no App (ADR 0089, decision 11): no App's string, and no
 * module's package. */
test("the core names no App", () => {
  const naming = coreCode.flatMap((file) => {
    const source = readFileSync(file, "utf8")
    return [
      ...appStrings(source, file, words),
      ...imports(source).filter(reachesModule),
    ].map((what) => `${relative(app, file)}: ${what}`)
  })
  expect(naming).toEqual([])
})

/**
 * What the core may keep at a module's top level as an instance, an array
 * or an object, by file and name: constants nothing changes, and a
 * context's default made there, which outside a Window holds nothing to
 * change.
 */
const CORE_CONSTANTS = [
  "core/src/hosts.ts: FORGETTING",
  "core/src/hosts.ts: NONE",
  "core/src/hosts.ts: THIS_MACHINE",
  "core/src/queue.ts: KEEPS",
  "core/src/react/here.ts: HereContext",
  "core/src/react/here.ts: NOWHERE",
  "core/src/react/hosts.ts: HostsContext",
  "core/src/react/hosts.ts: NOWHERE",
  "core/src/react/waiting.ts: NONE",
]

/** What `value` makes, past a cast: `new Map() as Kept` makes a Map. */
function made(value: ts.Expression): ts.Expression {
  return ts.isAsExpression(value) ||
    ts.isSatisfiesExpression(value) ||
    ts.isParenthesizedExpression(value) ||
    ts.isNonNullExpression(value)
    ? made(value.expression)
    : value
}

/** Whether `value` makes an instance, an array or an object: itself, by
 * any call but a context's, as `tickingClock(1_000)` would make a store,
 * or what a context takes, as `createContext(new Store(…))` does. */
function makes(value: ts.Expression): boolean {
  const what = made(value)
  if (ts.isCallExpression(what))
    return ts.isIdentifier(what.expression) &&
      what.expression.text === "createContext"
      ? what.arguments.some(makes)
      : true
  return (
    ts.isNewExpression(what) ||
    ts.isArrayLiteralExpression(what) ||
    ts.isObjectLiteralExpression(what)
  )
}

/**
 * The core keeps no state of its own at a module's top level (ADR 0089,
 * decisions 1 and 5): each store is made by its owner, one per Window,
 * keyed by host as it grows. No `let` or `var` there, and no instance,
 * array or object made there, by itself or as what a call takes, but the
 * constants listed.
 */
test("the core keeps no state of its own at a module's top level", () => {
  const top = coreCode.flatMap((file) =>
    ts
      .createSourceFile(
        file,
        readFileSync(file, "utf8"),
        ts.ScriptTarget.Latest
      )
      .statements.filter(ts.isVariableStatement)
      .flatMap(({ declarationList }) =>
        declarationList.declarations.flatMap((held) => {
          const name = ts.isIdentifier(held.name) ? held.name.text : "{…}"
          const what = `${relative(app, file)}: ${name}`
          if (!(declarationList.flags & ts.NodeFlags.Const))
            return [{ what, kept: true }]
          return held.initializer && makes(held.initializer)
            ? [{ what, kept: !CORE_CONSTANTS.includes(what) }]
            : []
        })
      )
  )
  expect(top.filter(({ kept }) => kept).map(({ what }) => what)).toEqual([])
  // One that goes leaves the list.
  expect(top.map(({ what }) => what).sort()).toEqual(CORE_CONSTANTS)
})

/**
 * Only the Window makes the store that keeps its Here (ADR 0087, decision
 * 4): what the Window draws reads it, and nothing else writes one.
 */
test("only the Window makes a KeptHere", () => {
  const making = pageCode
    .flatMap((folder) => sources(folder, { tests: false }))
    .filter((file) => /\bnew KeptHere\b/.test(readFileSync(file, "utf8")))
    .map((file) => relative(root, file))
  expect(making).toEqual(["client/web/src/window/here.tsx"])
})

/**
 * Only the Window makes the store that keeps the hosts it shows (ADR
 * 0081, decision 4), handing it this device's memory of their names, and
 * gives it to what it draws, as it gives Here: its root, and a popped-out
 * Pane's window. The machines a new Thread starts on, which that store
 * tells, both give through one wrapper, `window/machines.tsx` (#1010).
 * The core's own store is the default where no Window gives one, with no
 * host and no memory.
 */
test("only the Window makes and gives the hosts, and gives the machines", () => {
  const naming = (word: RegExp) =>
    pageCode
      .flatMap((folder) => sources(folder, { tests: false }))
      .filter((file) => word.test(readFileSync(file, "utf8")))
      .map((file) => relative(root, file))
      .sort()
  expect(naming(/\bnew KeptHosts\b/)).toEqual([
    "client/core/src/react/hosts.ts",
    "client/web/src/App.tsx",
    "client/web/src/main.tsx",
  ])
  expect(naming(/<HostsContext\b|HostsContext\.Provider/)).toEqual([
    "client/web/src/App.tsx",
    "client/web/src/main.tsx",
  ])
  expect(naming(/<MachinesContext\b|MachinesContext\.Provider/)).toEqual([
    "client/web/src/window/machines.tsx",
  ])
  expect(naming(/<Machines\b/)).toEqual([
    "client/web/src/App.tsx",
    "client/web/src/window/Popped.tsx",
  ])
})

/**
 * A popped-out Pane's window is a chunk of the page's build of its own,
 * which `main.tsx` imports apart from `App.tsx` (ADR 0025, decision 9):
 * what it takes in, file by file, reaches neither `App.tsx` nor the
 * Window's root, `Shell.tsx`. The machines it gives come from the wrapper
 * the root's window gives them by too (#1010).
 */
test("a popped-out Pane's window takes in neither App.tsx nor the Shell", () => {
  const taken = new Set<string>()
  const take = (file: string) => {
    if (taken.has(file)) return
    taken.add(file)
    for (const name of imports(readFileSync(file, "utf8"))) {
      if (!/^\.\.?\//.test(name)) continue
      const base = join(dirname(file), name)
      const found = ["", ".ts", ".tsx", "/index.ts", "/index.tsx"]
        .map((end) => base + end)
        .find((path) => /\.tsx?$/.test(path) && existsSync(path))
      if (found) take(found)
    }
  }
  take(join(app, "web/src/window/Popped.tsx"))
  const files = [...taken].map((file) => relative(app, file))
  expect(files).toContain("web/src/window/machines.tsx")
  expect(
    files.filter((file) =>
      ["web/src/App.tsx", "web/src/window/Shell.tsx"].includes(file)
    )
  ).toEqual([])
})

/**
 * An App's view, and a platform part's, takes the core only from
 * `@banda/core/react` (ADR 0089, decision 11), its tests too: the one
 * door it reaches what the Window gives by.
 */
test("an App or a platform part takes the core only from @banda/core/react", () => {
  const taking = [...folders.values()]
    .map((folder) => join(folder, "pane/src"))
    .filter((folder) => existsSync(folder))
    .flatMap((folder) => sources(folder))
    .flatMap((file) =>
      imports(readFileSync(file, "utf8"))
        .filter((name) => /^@banda\/core(\/|$)/.test(name))
        .filter((name) => name !== "@banda/core/react")
        .map((name) => `${relative(root, file)}: ${name}`)
    )
  expect(taking).toEqual([])
})

/**
 * What an App or a platform part takes of the hosts from
 * `@banda/core/react`, its tests too (#1041): what reads them, never the
 * store that keeps them, its context or what writes it, so no App changes
 * what the Window keeps of each host. Its acts go to a host through
 * `WindowApi.sessionOf`, which throws `Unreachable` for one out of reach.
 * A name joins the list only by review; one no App takes leaves it.
 */
const HOSTS_FOR_APPS = [
  "Machine",
  "Unreachable",
  "heldWords",
  "unreachedWords",
  // The machine a Pane is on, this one too, to say why it cannot reach
  // it (ADR 0124).
  "useMachineOf",
  "useMachines",
  "useNamedOf",
  "usePlaced",
  // Which machine a Thread says it is written from (ADR 0122).
  "useWrittenFrom",
  // What a message waits for, in words.
  "waitedName",
]

/** The names the core's hosts files export: the store, its words and
 * its hooks, as `@banda/core/react` hands them on. */
const HOSTS_FILES = ["hosts.ts", "react/hosts.ts", "react/machines.ts"]

/** The names `source` exports of its own, types too. */
function exported(source: string): string[] {
  const file = ts.createSourceFile("x.ts", source, ts.ScriptTarget.Latest)
  return file.statements.flatMap((node) => {
    if (ts.isExportDeclaration(node) && !node.moduleSpecifier)
      return node.exportClause && ts.isNamedExports(node.exportClause)
        ? node.exportClause.elements.map((element) => element.name.text)
        : []
    const exports = ts
      .getModifiers(node as ts.HasModifiers)
      ?.some((one) => one.kind === ts.SyntaxKind.ExportKeyword)
    if (!exports) return []
    if (ts.isVariableStatement(node))
      return node.declarationList.declarations.flatMap((held) =>
        ts.isIdentifier(held.name) ? [held.name.text] : []
      )
    const named = (node as ts.DeclarationStatement).name
    return named && ts.isIdentifier(named) ? [named.text] : []
  })
}

/** What `source`, the text of `file`, takes of `module` by name, types
 * too, by the name it has there, past `as`: imports, re-exports, and `*`
 * for all of it, as a namespace or a dynamic import takes. It is read as
 * its own kind, so `<T>` in a .ts file is no JSX that hides what follows. */
function takenFrom(source: string, file: string, module: string): string[] {
  const of = (specifier: ts.Node | undefined) =>
    specifier !== undefined &&
    ts.isStringLiteralLike(specifier) &&
    specifier.text === module
  const named = (
    elements: ts.NodeArray<ts.ImportSpecifier | ts.ExportSpecifier>
  ) => elements.map((element) => (element.propertyName ?? element.name).text)
  // `import("…").Store.Kind` takes `Store`.
  const first = (name: ts.EntityName): string =>
    ts.isIdentifier(name) ? name.text : first(name.left)
  const taken: string[] = []
  const visit = (node: ts.Node): void => {
    if (ts.isImportDeclaration(node) && of(node.moduleSpecifier)) {
      const bound = node.importClause?.namedBindings
      if (node.importClause?.name) taken.push("default")
      if (bound && ts.isNamespaceImport(bound)) taken.push("*")
      if (bound && ts.isNamedImports(bound))
        taken.push(...named(bound.elements))
    } else if (ts.isExportDeclaration(node) && of(node.moduleSpecifier)) {
      const clause = node.exportClause
      if (clause && ts.isNamedExports(clause))
        taken.push(...named(clause.elements))
      else taken.push("*")
    } else if (
      ts.isCallExpression(node) &&
      node.expression.kind === ts.SyntaxKind.ImportKeyword &&
      of(node.arguments[0])
    )
      taken.push("*")
    else if (
      ts.isImportTypeNode(node) &&
      ts.isLiteralTypeNode(node.argument) &&
      of(node.argument.literal)
    )
      taken.push(node.qualifier ? first(node.qualifier) : "*")
    ts.forEachChild(node, visit)
  }
  visit(ts.createSourceFile(file, source, ts.ScriptTarget.Latest))
  return taken
}

/** What of the hosts, `hosts`, `source`, the text of `file`, takes from
 * `@banda/core/react` past the list. */
const hostsBeyond = (
  source: string,
  file: string,
  hosts: ReadonlySet<string>
) =>
  takenFrom(source, file, "@banda/core/react").filter(
    (name) =>
      (name === "*" || hosts.has(name)) && !HOSTS_FOR_APPS.includes(name)
  )

test("an App or a platform part takes of the hosts only what reads them (#1041)", () => {
  const hosts = new Set(
    HOSTS_FILES.flatMap((file) =>
      exported(readFileSync(join(core, file), "utf8"))
    )
  )
  expect(hosts).toContain("KeptHosts")
  expect(hosts).toContain("useMachines")
  const apps = [...folders.values()]
    .map((folder) => join(folder, "pane/src"))
    .filter((folder) => existsSync(folder))
    .flatMap((folder) => sources(folder))
  const said = apps.map((file) => ({
    file: relative(root, file),
    source: readFileSync(file, "utf8"),
  }))
  expect(
    said.flatMap(({ file, source }) =>
      hostsBeyond(source, file, hosts).map((name) => `${file}: ${name}`)
    )
  ).toEqual([])
  const taken = said.flatMap(({ file, source }) =>
    takenFrom(source, file, "@banda/core/react").filter((name) =>
      hosts.has(name)
    )
  )
  expect([...new Set(taken)].sort()).toEqual(HOSTS_FOR_APPS)

  // An App that takes the store, its context or a writer, by any name,
  // is caught.
  const app = [
    `import { KeptHosts, HostsContext as Hosts } from "@banda/core/react"`,
    `import { type Machine, useOurs } from "@banda/core/react"`,
    `export { useEngineOf as engine } from "@banda/core/react"`,
    `import * as core from "@banda/core/react"`,
    `type K = import("@banda/core/react").KeptHosts`,
    `const later = () => import("@banda/core/react")`,
  ].join("\n")
  expect(hostsBeyond(app, "app.tsx", hosts)).toEqual([
    "KeptHosts",
    "HostsContext",
    "useOurs",
    "useEngineOf",
    "*",
    "KeptHosts",
    "*",
  ])
  // A .ts file is read as one: a generic arrow there hides no later take.
  const generic = [
    `const g = <T>(x: T) => x`,
    `export { useOurs } from "@banda/core/react"`,
  ].join("\n")
  expect(hostsBeyond(generic, "app.ts", hosts)).toEqual(["useOurs"])
})

/**
 * The device's desktop adapter is taken in by one file, `boot/index.ts`,
 * the one import of its callers (ADR 0089, decision 4). Where the desktop
 * is not, the same adapter's parts do nothing but its engine, which is
 * the browser's (`boot/browser.ts`). Its tests read it as it is.
 */
test("only boot/index.ts takes in the device's desktop adapter", () => {
  const adapter = join(app, "web/src/boot/desktop")
  const taking = sources(join(app, "web/src"), { tests: false })
    .filter((file) =>
      imports(readFileSync(file, "utf8")).some(
        (name) =>
          /^\.\.?\//.test(name) &&
          join(dirname(file), name).replace(/\.tsx?$/, "") === adapter
      )
    )
    .map((file) => relative(app, file))
  expect(taking).toEqual(["web/src/boot/index.ts"])
})

/**
 * The device port is written once, `Device` in the core, and one object
 * satisfies it: the adapter's `device` (ADR 0089, decision 2). So a part
 * the adapter gains or changes is the port's first, and no second
 * object answers the port beside it.
 */
test("the device's adapter, and nothing else in the page, satisfies the port", () => {
  const satisfying = sources(join(app, "web/src"), { tests: false })
    .filter((file) => /\bsatisfies Device\b/.test(readFileSync(file, "utf8")))
    .map((file) => relative(root, file))
  expect(satisfying).toEqual([DEVICE])
})

/**
 * Electron main, the preload and the desktop's tests import nothing of the
 * page (ADR 0089, decisions 4 and 11), by its package or by a path into
 * it: the bridge's table is the desktop's, and the page takes its type
 * from there.
 */
test("the desktop imports nothing of the page", () => {
  const desktop = join(app, "desktop")
  const page = join(app, "web")
  const files = ["src", "e2e", "trials"].flatMap((folder) =>
    sources(join(desktop, folder))
  )
  expect(files).toContain(join(desktop, "src/bridge.ts"))
  const naming = files.flatMap((file) =>
    imports(readFileSync(file, "utf8"))
      .filter(
        (name) =>
          /^@banda\/web(\/|$)/.test(name) ||
          (/^\.\.?\//.test(name) && inside(page, join(dirname(file), name)))
      )
      .map((name) => `${relative(app, file)}: ${name}`)
  )
  expect(naming).toEqual([])
  const manifest = JSON.parse(
    readFileSync(join(desktop, "package.json"), "utf8")
  ) as Record<string, Record<string, string> | undefined>
  const depending = ["dependencies", "devDependencies", "peerDependencies"]
    .flatMap((field) => Object.keys(manifest[field] ?? {}))
    .filter((name) => name === "@banda/web")
  expect(depending).toEqual([])
})

/**
 * The page takes the bridge's table only as a type, `Host` (ADR 0089,
 * decision 4), so none of main's code nor the modules' parts of the table
 * come into its build: `import type` or `export type`, never an import
 * that stays, as `import { type Host }` does. Only the device's adapter
 * takes it (WS10 part 12): what else needs of the desktop is a part of
 * the port, `Device`.
 */
// list: web-bridge-types
const BRIDGE_TYPES = ["web/src/boot/desktop.ts"]

test("the page takes the bridge's table only as a type, in the files listed", () => {
  const fromDesktop = (node: ts.Expression | undefined) =>
    !!node &&
    ts.isStringLiteral(node) &&
    /^@banda\/desktop(\/|$)/.test(node.text)
  const taking = new Set<string>()
  const values: string[] = []
  for (const file of sources(join(app, "web/src"))) {
    const at = relative(app, file)
    const visit = (node: ts.Node): void => {
      if (
        (ts.isImportDeclaration(node) || ts.isExportDeclaration(node)) &&
        fromDesktop(node.moduleSpecifier)
      ) {
        taking.add(at)
        const typeOnly = ts.isImportDeclaration(node)
          ? !!node.importClause?.isTypeOnly
          : node.isTypeOnly
        if (!typeOnly) values.push(at)
      } else if (
        ts.isCallExpression(node) &&
        node.expression.kind === ts.SyntaxKind.ImportKeyword &&
        fromDesktop(node.arguments[0])
      )
        values.push(at)
      ts.forEachChild(node, visit)
    }
    visit(
      ts.createSourceFile(
        file,
        readFileSync(file, "utf8"),
        ts.ScriptTarget.Latest
      )
    )
  }
  expect(values).toEqual([])
  expect([...taking].sort()).toEqual(BRIDGE_TYPES)
})

/**
 * The paths the core, the bridge's table and the device's adapter left
 * (W0a1, W0a2). W0a1 kept the first five, only re-exporting from the new
 * place, so the open PRs of the time kept building; W0a2 pointed every
 * importer to the new path and took them away. None stands again, and no
 * file of the kit or the page only re-exports what moved.
 */
const LEFT = [
  "client/ui/src/here.ts",
  "client/ui/src/hooks/use-run.ts",
  "client/ui/src/lib/store.ts",
  "client/web/src/host.ts",
  "client/web/src/window/device.ts",
  "client/ui/src/hooks/use-machines.ts",
  "client/web/src/calls/hosts.ts",
]

test("no path the core or the bridge left stands, nor a file that only re-exports what moved", () => {
  expect(LEFT.filter((path) => existsSync(join(root, path)))).toEqual([])
  const boot = join(app, "web/src/boot")
  const moved = (file: string, name: string) =>
    /^@banda\/(core|core\/react|desktop\/bridge)$/.test(name) ||
    (/^\.\.?\//.test(name) && join(dirname(file), name) === boot)
  const standing = [join(app, "ui/src"), join(app, "web/src")]
    .flatMap((folder) => sources(folder, { tests: false }))
    .filter((file) => {
      const { statements } = ts.createSourceFile(
        file,
        readFileSync(file, "utf8"),
        ts.ScriptTarget.Latest
      )
      return (
        statements.length > 0 &&
        statements.every(
          (statement) =>
            ts.isExportDeclaration(statement) &&
            !!statement.moduleSpecifier &&
            ts.isStringLiteral(statement.moduleSpecifier) &&
            moved(file, statement.moduleSpecifier.text)
        )
      )
    })
    .map((file) => relative(root, file))
    .sort()
  expect(standing).toEqual([])
})

/**
 * What `@banda/ui` names of the core again, by file and name, for the
 * modules that take it from the kit until L3 splits it (ADR 0089,
 * decision 1). The list only falls.
 */
// list: web-ui-from-core
const UI_FROM_CORE = [
  "client/ui/src/lib/projects.ts: openProjects",
  "client/ui/src/lib/projects.ts: shownProjects",
  "client/ui/src/module.ts: Args",
  "client/ui/src/pane.ts: PaneState",
  "client/ui/src/pane.ts: Place",
  "client/ui/src/pane.ts: paneHost",
]

test("the kit names the core again only as listed", () => {
  const core = /^@banda\/core(\/react)?$/
  const naming = sources(join(app, "ui/src"), { tests: false })
    .flatMap((file) => {
      const { statements } = ts.createSourceFile(
        file,
        readFileSync(file, "utf8"),
        ts.ScriptTarget.Latest
      )
      const fromCore = (node: ts.Expression | undefined) =>
        !!node && ts.isStringLiteral(node) && core.test(node.text)
      const taken = new Set(
        statements
          .filter(ts.isImportDeclaration)
          .filter(({ moduleSpecifier }) => fromCore(moduleSpecifier))
          .flatMap(({ importClause }) => {
            const named = importClause?.namedBindings
            return named && ts.isNamedImports(named)
              ? named.elements.map(({ name }) => name.text)
              : []
          })
      )
      return statements
        .filter(ts.isExportDeclaration)
        .flatMap(({ exportClause, moduleSpecifier }) =>
          exportClause && ts.isNamedExports(exportClause)
            ? exportClause.elements
                .filter(({ name, propertyName }) =>
                  moduleSpecifier
                    ? fromCore(moduleSpecifier)
                    : taken.has((propertyName ?? name).text)
                )
                .map(({ name }) => `${relative(root, file)}: ${name.text}`)
            : fromCore(moduleSpecifier)
              ? [`${relative(root, file)}: *`]
              : []
        )
    })
    .sort()
  expect(naming).toEqual(UI_FROM_CORE)
})

/**
 * The files, tests aside, that still read a Later against the clock by
 * themselves (`sleeps`, `wokeOf`), not through `@banda/ui/status`: a
 * Thread's own lines of its Later, read off its own events. None joins
 * the list, and one that goes leaves it.
 */
// list: web-later-readers
const LATER_READERS = [
  "apps/agents/pane/src/lines/ended.tsx",
  "apps/agents/pane/src/thread/Later.tsx",
]

test("where a Thread stands is read from status.ts, and no more files read a Later themselves", () => {
  const said = ["client/ui/src/status.ts", "client/ui/src/lib/later.ts"].map(
    (file) => join(root, file)
  )
  const folders = [
    join(app, "web/src"),
    join(app, "ui/src"),
    ...["apps", "platform"].flatMap((top) =>
      readdirSync(join(root, top), { withFileTypes: true })
        .filter((entry) => entry.isDirectory())
        .map((entry) => join(root, top, entry.name, "pane/src"))
        .filter((folder) => existsSync(folder))
    ),
  ]
  const reading = folders
    .flatMap((folder) => sources(folder, { tests: false }))
    .filter((file) => !said.includes(file))
    .filter((file) => /\b(sleeps|wokeOf)\(/.test(readFileSync(file, "utf8")))
    .map((file) => relative(root, file))
    .sort()
  expect(reading).toEqual(LATER_READERS)
})

/**
 * What each kind of Pane that opens on another machine (`elsewhere`)
 * still reaches past its three handles, its owner, its window and the
 * device (ADR 0106, law 1): the places `kindReaches` finds in all the
 * code the kind takes, through every import, by kind, file and what it
 * reaches, each with the step of ADR 0106's plan that takes it away. The
 * Thread, the terminal, New Pane, the Diff, Files and the Visual open
 * elsewhere today, and since step 4c none reaches past them, so the list
 * is empty.
 *
 * None joins the list, and a place that goes leaves it, as its step
 * lands. A kind that comes to say `elsewhere` reaches none, or says here
 * why with its step.
 *
 * The checker is a lint: it reads names as written, so what code reaches
 * dynamically, by a computed name, a callback handed in from outside or
 * a global another file set, it does not see. The same-path test and the
 * kit catch what runs.
 */
// list: web-reaching
const REACHING: Record<string, { places: number; until: string }> = {}

/**
 * The device's own helpers, which any kind may reach for what they do
 * (ADR 0106, decision 2): they put the text the Person copies on this
 * device's clipboard, which is the device's whichever machine the Pane's
 * Project is on. A helper is the device's by an ADR, not to pass this
 * test.
 */
const DEVICE_HELPERS: Record<string, PastHandle[]> = {
  "client/ui/src/lib/clipboard.ts": ["navigator.clipboard"],
  // The terminal renderer's own copy and paste of the Person's selection
  // (decision 4): its only clipboard use, as no OSC 52 handler exists.
  "client/ghostty/src/t3/surface.ts": ["navigator.clipboard"],
  // Decision 3: a file this computer holds, as `device.local` gives it,
  // opens in its apps; the rows draw only where that gives one, and the
  // drag out of Banda only with one.
  "client/ui/src/lib/outside.ts": ["@banda/ui/desktop"],
  "client/ui/src/lib/file-drag-out.ts": ["@banda/ui/desktop"],
  // Decision 3: a public page opens in this device's browser.
  "client/ui/src/lib/links.ts": ["window.open"],
  // ADR 0132, decision 1: a browser Pane is one kind for both of a tab's
  // places. A tab of the Person's runs in this device's web view,
  // whichever machine its Pane's Project is on; a machine's tab reaches
  // nothing of the device, and is watched through its handles.
  "apps/browser/pane/src/host.ts": ["@banda/ui/desktop"],
}

/** The steps of ADR 0106's plan. */
const STEPS = [
  ...["0′", "1a", "1a″", "1a′", "1b", "1c", "1d", "2a"],
  ...["3a", "3b", "3c", "4a", "4b", "4c", "4d", "5a", "5b"],
]

/** Each kind of Pane the window has, by its ID: the file that declares
 * it, and the name it exports it by. */
const declared = new Map(
  pageCode
    .flatMap((folder) => sources(folder, { tests: false }))
    .flatMap((file) =>
      kindsIn(readFileSync(file, "utf8"), file).map(
        ({ kind, name }) => [kind, { file, name }] as const
      )
    )
)
const kinds = [...modules, windowModule].flatMap((module) => module.panes ?? [])
const resolveImport = workspaceResolver(root)
const previewersDeclared = new Map(
  pageCode
    .flatMap((folder) => sources(folder, { tests: false }))
    .flatMap((file) =>
      [
        ...readFileSync(file, "utf8").matchAll(
          /export const (\w+) = definePreviewer\(\{\s*id: "([^"]+)"/g
        ),
      ].map(([, name, id]) => [id, { file, name }] as const)
    )
)
const previewers = [...modules, windowModule].flatMap(
  (module) => module.previewers ?? []
)
/** What the checker walks: each kind that opens elsewhere, and each
 * previewer that says so, which no kind imports (ADR 0106, decision 2). */
const checked = [
  ...kinds
    .filter((kind) => kind.elsewhere)
    .flatMap(({ kind }) => {
      const at = declared.get(kind)
      return at ? [{ kind, ...at }] : []
    }),
  ...previewers
    .filter((previewer) => previewer.elsewhere)
    .flatMap(({ id }) => {
      const at = previewersDeclared.get(id)
      return at ? [{ kind: id, ...at }] : []
    }),
]
const reached = checked
  .flatMap(({ kind, file, name }) =>
    kindReaches(file, resolveImport, { name }).map((place) => ({
      kind,
      ...place,
    }))
  )
  .filter(
    (place) => !DEVICE_HELPERS[relative(root, place.file)]?.includes(place.what)
  )
const reachKey = (place: (typeof reached)[number]) =>
  `${place.kind}: ${relative(root, place.file)}: ${place.what}`
const reachingPast: Record<string, number> = {}
for (const place of reached)
  reachingPast[reachKey(place)] = (reachingPast[reachKey(place)] ?? 0) + 1

test("the kind checker finds the file of each kind of Pane, and the Thread and the terminal open elsewhere", () => {
  expect(
    kinds.map(({ kind }) => kind).filter((kind) => !declared.has(kind))
  ).toEqual([])
  expect(
    kinds.filter((kind) => kind.elsewhere).map(({ kind }) => kind)
  ).toEqual(
    expect.arrayContaining([
      "agents.task",
      "terminal.terminal",
      "files.tree",
      "files.file",
    ])
  )
  // Previewers are in no kind's imports, so each is found by its own id.
  expect(
    previewers.map(({ id }) => id).filter((id) => !previewersDeclared.has(id))
  ).toEqual([])
  expect(previewers.filter((one) => one.elsewhere).map(({ id }) => id)).toEqual(
    expect.arrayContaining(["files.code", "files.markdown"])
  )
})

test("a kind that opens elsewhere reaches past its handles no more than the list holds", () => {
  const over = Object.entries(reachingPast)
    .filter(([key, count]) => count > (REACHING[key]?.places ?? 0))
    .map(([key]) => key)
  expect(
    reached
      .filter((place) => over.includes(reachKey(place)))
      .map(
        (place) =>
          `${place.kind} reaches ${place.what} at ${relative(root, place.file)}:${place.line}, by ${place.chain.map((file) => relative(root, file)).join(" → ")}`
      )
  ).toEqual([])
})

test("a place that no longer reaches past the handles leaves the list, and each says its step", () => {
  expect(reachingPast).toEqual(
    Object.fromEntries(
      Object.entries(REACHING).map(([key, { places }]) => [key, places])
    )
  )
  for (const [key, { until }] of Object.entries(REACHING))
    expect(STEPS, key).toContain(until)
})

test("no OSC 52: nothing another machine prints reaches this device's clipboard, as the terminal renderer writes it only on the Person's own copy", () => {
  const renderer = join(root, "client/ghostty/src")
  for (const file of sources(renderer))
    expect(readFileSync(file, "utf8"), file).not.toMatch(/osc[ _-]?52/i)
  const surface = readFileSync(join(renderer, "t3/surface.ts"), "utf8")
  const writes = [...surface.matchAll(/\.writeText\(/g)].map(
    ({ index }) => index
  )
  expect(writes).toHaveLength(1)
  // In the handler of the Person's own copy key, past any line of output.
  const copy = surface.lastIndexOf("isTerminalCopyShortcut(event)", writes[0])
  expect(surface.slice(copy, writes[0])).not.toContain("onData")
})

test("each of the device's own helpers still does what it is the device's for", () => {
  for (const [file, what] of Object.entries(DEVICE_HELPERS)) {
    const source = readFileSync(join(root, file), "utf8")
    const does: string[] = pastHandles(source, file).map(({ what }) => what)
    if (imports(source).some((name) => /(^|\/)desktop$/.test(name)))
      does.push("@banda/ui/desktop")
    expect(new Set(does), file).toEqual(new Set(what))
  }
})

/**
 * The only places that stamp a file with its Project or its device (ADR
 * 0106, decision 3). Elsewhere a path becomes one by being handed down:
 * the Pane's `file`, the device's `local`. The Thread's links wait for 3c.
 */
const FILE_STAMPS: Record<string, string[]> = {
  "client/web/src/tiling/mount.tsx": ["projectFile"],
  "client/web/src/window/attach.ts": ["projectFile"],
  "client/core/src/files.ts": ["deviceFile", "projectFile"],
  "client/core/src/route.ts": ["deviceFile"],
}

test("a file is stamped with its Project or its device only in the places listed", () => {
  const stamping: Record<string, string[]> = {}
  const apps = readdirSync(join(root, "apps"))
    .map((one) => join(root, "apps", one, "pane/src"))
    .filter((folder) => existsSync(folder))
  const parts = ["core", "ui", "web"].map((one) =>
    join(root, "client", one, "src")
  )
  for (const file of [...apps, ...parts].flatMap((folder) =>
    sources(folder, { tests: false })
  )) {
    const called = [
      ...readFileSync(file, "utf8").matchAll(
        /(?<![\w.])(projectFile|deviceFile)\(/g
      ),
    ].map((call) => call[1]!)
    if (called.length)
      stamping[relative(root, file)] = [...new Set(called)].sort()
  }
  expect(stamping).toEqual(FILE_STAMPS)
})

/**
 * Where App code asks where its Pane is (ADR 0106, law 6; `hostReads`), by
 * file: what reads its args' `host`, Here's Pane's or `paneHost`, and
 * each check of what they read. Today's counts, which only fall: the
 * Thread's checks go a few with each of its slices, and Send when back's
 * as its queue is keyed by the Pane (#1324). The title's went with the
 * router (1a); New Thread's as the directory names a Project's machine,
 * and a notification's as the Window marks which machine lists what calls
 * (`Listed.host`), with the directory (1a″).
 */
// list: web-asking-where
const ASKING_WHERE: Record<string, number> = {
  "apps/agents/pane/src/ThreadPane.tsx": 1,
  "apps/agents/pane/src/thread/Thread.tsx": 10,
}

const askingWhere = Object.fromEntries(
  [...folders.values()]
    .map((folder) => join(folder, "pane/src"))
    .filter((folder) => existsSync(folder))
    .flatMap((folder) => sources(folder, { tests: false }))
    .flatMap((file) => {
      const count = hostReads(readFileSync(file, "utf8"), file).length
      return count > 0 ? [[relative(root, file), count] as const] : []
    })
)

test("App code asks where its Pane is no more than the list holds", () => {
  for (const [file, count] of Object.entries(askingWhere))
    expect(count, `${file} asks where its Pane is`).toBeLessThanOrEqual(
      ASKING_WHERE[file] ?? 0
    )
})

test("a file that asks less where its Pane is lowers its count", () => {
  expect(askingWhere).toEqual(ASKING_WHERE)
})

/** Each Harness's ID, as its row in the registry says it: the `id: "…",`
 * lines of `kinds.rs`, outside its tests, as the kernel's test reads
 * them. Finding none fails, so a row renamed cannot leave the check
 * checking nothing. */
const harnessIds = (() => {
  const rows = readFileSync(
    join(root, "platform/harnesses/engine/src/kinds.rs"),
    "utf8"
  ).split("#[cfg(test)]")[0]!
  const ids = [...rows.matchAll(/^\s*id: "([^"]+)",$/gm)].map(([, id]) => id!)
  expect(ids.length, "kinds.rs has no row's `id`").toBeGreaterThan(0)
  return ids
})()

/** How often `text` names one of `ids` as a string of its own: `"<id>"`,
 * `'<id>'` or `` `<id>` ``. */
function namesAHarness(text: string, ids: readonly string[]): number {
  const named = new RegExp(`(["'\`])(?:${ids.join("|")})\\1`, "g")
  return [...text.matchAll(named)].length
}

/**
 * Where TypeScript outside the Harnesses' registry names a Harness by its
 * ID, by file and how often (the deep refactor plan's §7, row 5): the
 * rest asks the registry, so a Harness added is a row and not a hunt. Its
 * tests and the generated contract are not read. A list that only falls.
 */
// list: ts-harness-names
const TS_HARNESS_NAMES: [string, number][] = [
  // Each Harness's own emblems, and the one it falls back to.
  ["client/ui/src/components/emblem.tsx", 4],
  // The program a machine's sign-in runs in its terminal.
  ["client/web/src/settings/MachinesSettings.tsx", 2],
]

test("TypeScript names a Harness only in its registry, but the listed", () => {
  const registry = join(root, "platform/harnesses")
  const places = [
    ...["client", "sdk"].flatMap((top) =>
      readdirSync(join(root, top)).map((one) => join(root, top, one, "src"))
    ),
    ...[...folders.values()]
      .filter((folder) => folder !== registry)
      .flatMap((folder) =>
        readdirSync(folder).map((one) => join(folder, one, "src"))
      ),
  ].filter((folder) => existsSync(folder))
  const generated = join(root, "sdk/contract/src/generated")
  const naming = places
    .flatMap((folder) => sources(folder, { tests: false }))
    .filter((file) => !file.startsWith(generated))
    .flatMap((file): [string, number][] => {
      const count = namesAHarness(code(file), harnessIds)
      return count > 0 ? [[relative(root, file), count]] : []
    })
    .sort(([a], [b]) => a.localeCompare(b))
  expect(naming).toEqual(TS_HARNESS_NAMES)
})

test("the count sees a Harness named as a string of its own", () => {
  const ids = ["ant", "bee"]
  expect(
    namesAHarness(`if (id === "ant" || id === 'bee' || id === \`ant\`) {}`, ids)
  ).toBe(3)
  expect(
    namesAHarness(`const a = "ant-2", b = "beetle", c = "a ant"`, ids)
  ).toBe(0)
})

/**
 * Where `source`, the code of `file`, folds a fact into a view itself: each
 * `apply` of an object a live Source is made of (`@banda/ui/hooks/use-live`;
 * beside its `read` or `filter`, or over a spread of one) that does more
 * than read the view again, `() => READ_AGAIN`: an arrow that folds, and a
 * function named for one.
 */
function factFolds(source: string, file: string): number {
  let found = 0
  const visit = (node: ts.Node): void => {
    if (ts.isObjectLiteralExpression(node)) {
      const named = (part: ts.ObjectLiteralElementLike) =>
        part.name && ts.isIdentifier(part.name) ? part.name.text : undefined
      const names = node.properties.map(named)
      const aSource =
        names.includes("read") ||
        names.includes("filter") ||
        node.properties.some(ts.isSpreadAssignment)
      for (const part of node.properties)
        if (
          aSource &&
          named(part) === "apply" &&
          !(
            ts.isPropertyAssignment(part) &&
            ts.isArrowFunction(part.initializer) &&
            ts.isIdentifier(part.initializer.body) &&
            part.initializer.body.text === "READ_AGAIN"
          )
        )
          found += 1
    }
    ts.forEachChild(node, visit)
  }
  visit(ts.createSourceFile(file, source, ts.ScriptTarget.Latest))
  return found
}

/**
 * The files where the page folds a fact into a view itself, each with its
 * parity test, which holds the fold to the engine's, or the issue that
 * asks for one (the deep refactor plan's §7, check 8). A fold is the
 * engine's to make: a new one reads the view again, and a file leaves the
 * list when its fold does.
 */
// list: web-fact-folds
const FACT_FOLDS: [string, string][] = [
  ["apps/agents/pane/src/list/list.ts", "none yet: #2759"],
  ["apps/agents/pane/src/thread/live-lane.ts", "none yet: #2758"],
  ["apps/agents/pane/src/thread/live-thread.ts", "none yet: #2757"],
  ["apps/agents/pane/src/thread/writers.ts", "none yet: #2756"],
  ["client/web/src/problems/live.ts", "none yet: #2755"],
  ["client/web/src/tiling/arrange.ts", "client/web/src/tiling/parity.test.ts"],
]

test("the page folds a fact only in the listed files, each with a parity test or its issue", () => {
  const folding = pageCode
    .flatMap((folder) => sources(folder, { tests: false }))
    .filter((file) =>
      imports(code(file)).some((name) => name.endsWith("/hooks/use-live"))
    )
    .filter((file) => factFolds(code(file), file) > 0)
    .map((file) => relative(root, file).split(sep).join("/"))
    .sort()
  expect(folding).toEqual(FACT_FOLDS.map(([file]) => file))
  for (const [file, parity] of FACT_FOLDS)
    expect(
      /^none yet: #\d+$/.test(parity) || existsSync(join(root, parity)),
      `${file}: ${parity} is no parity test`
    ).toBe(true)
})

test("the fold lint finds an apply that folds, named or written, and none that reads again", () => {
  const count = (source: string) => factFolds(source, "x.ts")
  expect(
    count(`const a = { read, filter, apply: (s, e) => ({ ...s, e }) }`)
  ).toBe(1)
  expect(count(`const a = { read, filter, apply: follow }`)).toBe(1)
  expect(
    count(`const a = { ...threadsSource(e, p), apply: applyThreads }`)
  ).toBe(1)
  expect(count(`const a = { read, filter, apply: () => READ_AGAIN }`)).toBe(0)
  expect(count(`const a = { apply: "build" }; plugin.apply(this, args)`)).toBe(
    0
  )
})

/** A cipher of the page's own is one place's (ADR 0184, #3053): a device
 * opens a Project's file there, by its seal key, and hands the engine
 * that file's key alone. */
test("only the device's seal imports a cipher", () => {
  const ciphering = pageCode
    .flatMap((folder) => sources(folder))
    .filter((file) => file !== import.meta.filename)
    .filter((file) =>
      imports(code(file)).some((name) => name.startsWith("@noble/"))
    )
    .map((file) => relative(root, file).split(sep).join("/"))
  expect(ciphering).toEqual(["client/web/src/devices/seal.ts"])
})

/** Two networks are made one by the engine of the window's own machine
 * (`network.unite`, #3381): it takes the steps to their end, or says where
 * it stopped, so the page drives none of them across engines. */
// list: page-drives-unite
const PAGE_DRIVES_UNITE: string[] = []

test("the page names neither step of a unite", () => {
  const driving = pageCode
    .flatMap((folder) => sources(folder, { tests: false }))
    .filter((file) => /["'`]network\.(admit|join)["'`]/.test(code(file)))
    .map((file) => relative(root, file).split(sep).join("/"))
  expect(driving).toEqual(PAGE_DRIVES_UNITE)
})

test("a check that reads every drawing file says how long it may take, as READS_EVERY_FILE does (#4426)", () => {
  // Each test file is a process of its own and reads them all again: past
  // vitest's 5 s on a busy machine, as #4426's and #4425's checks went.
  const repo = join(import.meta.dirname, "../../..")
  const short = ["client/web/src", "client/ui/src"]
    .flatMap((folder) => sources(join(repo, folder)))
    .filter((file) => file.includes(".test."))
    .filter((file) => {
      const text = readFileSync(file, "utf8")
      return text.includes("drawingFiles(") && !text.includes("testTimeout")
    })
    .map((file) => relative(repo, file).split(sep).join("/"))
  expect(short).toEqual([])
})

/**
 * The modules that still read their engine for each Project themselves, by
 * a Watch, where the machine's inbox says no list of theirs (`calls.inbox`,
 * P4-5b, #4967). A module whose lists the inbox says declares `inbox`, and
 * its Watch is drawn only for an engine from before (#4968). The list only
 * falls: terminal's goes with b2.
 */
// list: web-inbox-watches
const INBOX_WATCHES = ["browser", "pulls", "terminal"]

test("only the listed modules read each Project themselves, beside the machine's inbox", () => {
  const reading = modules
    .filter((module) => module.watches.length > 0 && !module.inbox)
    .map((module) => module.id)
    .sort()
  expect(reading).toEqual(INBOX_WATCHES)
})
