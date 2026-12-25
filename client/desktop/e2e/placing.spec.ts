import { mkdirSync, writeFileSync } from "node:fs"
import { join, resolve } from "node:path"
import { expect, test } from "@playwright/test"
import type { Arranged } from "@banda/contract/workspaces"
import {
  bandaMenu,
  addWork,
  cardTask,
  draftTask,
  openTerminal,
  sidebarOf,
  newProject,
  projectId,
  startWindow,
  textOf,
  type Window,
} from "./window"

let window: Window

/** A Thread's kind of Pane. */
const THREAD = "agents.task"

test.afterEach(async () => {
  await window?.close()
})

/** The workspaces as the engine keeps them, read from outside the Window. */
function kept(window: Window) {
  const listed = JSON.parse(window.banda("call", "workspaces.list"))
    .ok as Arranged
  return listed.workspaces
}

/**
 * Where the one Files Pane stands, as the engine keeps it: its workspace
 * and its column, from 0, whether that workspace is a Project's, and
 * whether its column is in a Group. None while no workspace shows one.
 */
function filesAt(window: Window) {
  for (const [w, workspace] of kept(window).entries())
    for (const [c, column] of workspace.columns.entries()) {
      const pane = column.panes.find((one) => one.kind === "files.tree")
      if (!pane) continue
      const grouped = column.group !== undefined
      const owned = workspace.project !== undefined
      return { pane: pane.id, at: { workspace: w, column: c, owned, grouped } }
    }
  return undefined
}

for (const flow of ["free", "row", "solo"] as const)
  test(`in the Flow ${flow}, Files lands in the same place opened by its key, by a program that names no place and by banda files (ADR 0110)`, async () => {
    window = await startWindow({
      files: { "config/tiling.toml": `flow = "${flow}"\n` },
    })
    const { page, dir } = window
    await addWork(window)
    const work = projectId(window, "Work")
    const folder = join(dir, "root", "Work")
    // A terminal alone on the workspace, the Pane in front.
    await expect(page.locator("section[data-tile]")).toHaveCount(0)
    await page.keyboard.press("Control+Alt+Enter")
    const screen = page.getByRole("region", { name: "Terminal screen" })
    await expect(screen).toHaveAttribute("data-state", "running")

    /** Where Files stands once `open` opened it, drawn there by the
     * window too; then it closes, and the terminal is in front again. */
    const placed = async (open: () => Promise<unknown> | unknown) => {
      await open()
      await expect.poll(() => filesAt(window)?.at).toBeDefined()
      const { pane, at } = filesAt(window)!
      await expect(page.locator(`section[data-tile="${pane}"]`)).toBeAttached()
      await expect(
        sidebarOf(page).locator(`[data-pane="${pane}"]`)
      ).toBeVisible()
      window.banda("call", "workspaces.close", "--params", `{"pane":"${pane}"}`)
      await expect.poll(() => filesAt(window)).toBeUndefined()
      await expect(page.locator("section[data-tile]")).toHaveCount(1)
      return at
    }

    // The Person's key, from the terminal.
    const byKey = await placed(() => page.keyboard.press("Alt+KeyE"))
    // Right of the terminal on its workspace, in no Group: in the row and
    // solo, the Project's; in the Flow free, no one's.
    expect(byKey).toEqual({
      workspace: 0,
      column: 1,
      owned: flow !== "free",
      grouped: false,
    })
    // A program that names no place, as an Agent's tool and any App do.
    const params = { project: work, kind: "files.tree", args: { dir: folder } }
    const byProgram = await placed(() =>
      window.banda(
        "call",
        "workspaces.open",
        "--params",
        JSON.stringify(params)
      )
    )
    expect(byProgram).toEqual(byKey)
    // The CLI.
    const byCli = await placed(() => window.banda("files", folder))
    expect(byCli).toEqual(byKey)
  })

test("a rule of tiling.toml holds from a key, a program and banda: what width and place the engine keeps for a Pane (ADR 0127, decision 4)", async () => {
  // A terminal opens a third wide, and Files two thirds, over the narrow
  // width its kind asks for.
  const rules =
    '[rule.terminal.terminal]\nwidth = "1/3"\n\n[rule.files.tree]\nwidth = "2/3"\n'
  window = await startWindow({
    files: { "config/tiling.toml": `flow = "free"\n\n${rules}` },
  })
  const { page, dir } = window
  await addWork(window)
  const work = projectId(window, "Work")
  const folder = join(dir, "root", "Work")
  await expect(page.locator("section[data-tile]")).toHaveCount(0)
  const tiles = page.locator("section[data-tile]")
  const columns = () => kept(window)[0].columns

  // The Person's key: the terminal's column is a third of the screen.
  await page.keyboard.press("Control+Alt+Enter")
  const screen = page.getByRole("region", { name: "Terminal screen" })
  await expect(screen).toHaveAttribute("data-state", "running")
  expect(columns().map((column) => column.width)).toEqual(["1/3"])

  /** Files' column once `open` opened it, as the engine keeps it; then
   * Files closes. */
  const opened = async (open: () => Promise<unknown> | unknown) => {
    await open()
    await expect.poll(() => filesAt(window)?.at).toBeDefined()
    const { pane, at } = filesAt(window)!
    await expect(tiles).toHaveCount(2)
    const column = columns()[at.column]
    await expect(
      tiles.and(page.locator(`[data-tile="${pane}"]`))
    ).toBeAttached()
    window.banda("call", "workspaces.close", "--params", `{"pane":"${pane}"}`)
    await expect.poll(() => filesAt(window)).toBeUndefined()
    await expect(tiles).toHaveCount(1)
    return {
      at: at.column,
      width: column.width,
      panes: column.panes.length,
    }
  }
  const params = { project: work, kind: "files.tree", args: { dir: folder } }
  const program = () =>
    window.banda("call", "workspaces.open", "--params", JSON.stringify(params))
  const ways = [
    () => page.keyboard.press("Alt+KeyE"),
    program,
    () => window.banda("files", folder),
  ]
  for (const way of ways) {
    const files = await opened(way)
    expect(files).toMatchObject({ at: 1, width: "2/3", panes: 1 })
  }

  // A rule written through banda holds from the next Pane, with no
  // restart: Files opens under the Pane in front, in its column.
  window.banda(
    "settings",
    "set",
    "tiling.toml",
    "rule.files.tree.opens",
    "below"
  )
  expect(textOf(join(dir, "config/tiling.toml"))).toContain(
    '[rule.files.tree]\nwidth = "2/3"\nopens = "below"\n'
  )
  // By the key, from the terminal in front.
  expect(await opened(ways[0])).toMatchObject({ at: 0, panes: 2 })
  // A program names no Pane in front, so the rule gives way to the Flow.
  expect(await opened(program)).toMatchObject({ at: 1, width: "2/3" })

  // A rule of a kind no App has, and a value that is none, are refused
  // as they are written, and the file stays as it was.
  const before = textOf(join(dir, "config/tiling.toml"))
  for (const [key, value] of [
    ["rule.files.shelf.width", "1/3"],
    ["rule.files.tree.width", "wide"],
    ["rule.files.tree.opens", "sideways"],
  ])
    expect(() =>
      window.banda("settings", "set", "tiling.toml", key, value)
    ).toThrow()
  expect(textOf(join(dir, "config/tiling.toml"))).toBe(before)
})

/** What `banda` said as it refused: its JSON on stderr, and no exit 0
 * (ADR 0171, decisions 5 and 6). */
function refusedBy(window: Window, ...args: string[]) {
  try {
    window.banda(...args)
  } catch (error) {
    const { status, stderr } = error as { status: number; stderr: string }
    expect(status).not.toBe(0)
    const said = stderr
      .split("\n")
      .reverse()
      .find((line) => line.startsWith("{"))
    return (
      JSON.parse(said ?? "") as { error: { code: string; message: string } }
    ).error
  }
  throw new Error(`banda ${args.join(" ")} was not refused`)
}

test("in the row, banda moves no Pane onto another Project's workspace: the engine refuses it and in the Flow free it goes (ADR 0110, decision 8)", async () => {
  window = await startWindow({
    files: { "config/tiling.toml": 'flow = "row"\n' },
  })
  const { page, dir } = window
  await addWork(window)
  await newProject(page, "Play")
  await expect(
    page.getByRole("button", { name: "Project: Play" })
  ).toBeVisible()
  const [work, play] = [projectId(window, "Work"), projectId(window, "Play")]
  const call = (method: string, params: object) =>
    [
      "call",
      `workspaces.${method}`,
      "--params",
      JSON.stringify(params),
    ] as const
  // Files of each Project, where the row puts it: on its own workspace.
  for (const [project, name] of [
    [work, "Work"],
    [play, "Play"],
  ]) {
    const args = { dir: join(dir, "root", name) }
    window.banda(...call("open", { project, kind: "files.tree", args }))
  }
  const owned = (project: string) =>
    kept(window).findIndex((workspace) => workspace.project === project)
  await expect.poll(() => owned(play)).toBeGreaterThan(-1)
  const files = (project: string) => {
    const workspace = kept(window)[owned(project)]
    const column = workspace.columns.find((one) =>
      one.panes.some((pane) => pane.kind === "files.tree")
    )!
    return { workspace: workspace.id, pane: column.panes[0].id }
  }
  const [ours, theirs] = [files(work), files(play)]
  // But for the names the window gives them meanwhile, once each has stood.
  const placed = () =>
    JSON.parse(
      JSON.stringify(kept(window), (key, value: unknown) =>
        key === "named" ? undefined : value
      )
    ) as unknown
  const before = placed()

  // By every command that moves, and a Pane brought there.
  const there = { to: "column", workspace: theirs.workspace, index: 0 }
  const words = `Workspace ${owned(play) + 1} is another Project's. A Pane goes to its Project's workspace, a free one or a new one.`
  const refused = { code: "conflict", message: words }
  const moved = { pane: ours.pane, place: there }
  expect(refusedBy(window, ...call("move_pane", moved))).toEqual(refused)
  const beside = { to: "beside", pane: theirs.pane, side: "right" }
  expect(
    refusedBy(window, ...call("move_pane", { pane: ours.pane, place: beside }))
  ).toEqual(refused)
  const brought = {
    project: work,
    kind: "files.tree",
    args: { dir: join(dir, "root") },
    again: true,
    brought: true,
    place: there,
  }
  expect(refusedBy(window, ...call("open", brought))).toEqual(refused)
  expect(placed()).toEqual(before)

  // In the Flow free every workspace takes any Pane.
  window.banda("settings", "set", "tiling.toml", "flow", "free")
  expect(textOf(join(dir, "config/tiling.toml"))).toMatch(/^flow = "free"$/m)
  window.banda(...call("move_pane", moved))
  const columns = kept(window).find((one) => one.id === theirs.workspace)!
  expect(columns.columns[0].panes[0].id).toBe(ours.pane)
})

for (const flow of ["free", "row"] as const)
  test(`in the Flow ${flow}, a path clicked in a Task and Alt+E and Alt+D all open tabs in its Group (ADR 0134)`, async () => {
    window = await startWindow({
      files: { "config/tiling.toml": `flow = "${flow}"\n` },
    })
    const { page, dir } = window
    const { thread, composer } = await draftTask(window)
    mkdirSync(join(dir, "root", "Work", "src"))
    writeFileSync(join(dir, "root", "Work", "src", "app.js"), "export {}\n")
    await composer.fill("See src/app.js in prose.")
    await composer.press("Enter")
    const link = thread.locator("[data-quotable] a[data-file]")
    await expect(link).toHaveText("src/app.js")

    /** Each column of the Thread's workspace by its Panes' kinds, and by
     * whether it is in the Thread's Group. */
    const columns = () => {
      const workspace = kept(window).find((one) =>
        one.columns.some((c) => c.panes.some((p) => p.kind === THREAD))
      )!
      const group = workspace.columns.find((c) =>
        c.panes.some((p) => p.kind === THREAD)
      )!.group
      return workspace.columns.map((c) => ({
        kinds: c.panes.map((p) => p.kind),
        inGroup: group !== undefined && c.group === group,
      }))
    }
    // A click: into the Thread's Group.
    await link.click()
    await expect.poll(columns).toEqual([
      { kinds: [THREAD], inGroup: true },
      { kinds: ["files.file"], inGroup: true },
    ])

    // From the Agent, a key opens a tab in this Task too (#3956).
    const tabs = page.locator("[data-carries]")
    await expect(tabs).toHaveCount(1)
    await composer.click()
    await page.keyboard.press("Alt+KeyE")
    await expect(tabs).toHaveCount(2)
    await composer.click()
    await page.keyboard.press("Alt+KeyD")
    await expect(tabs).toHaveCount(3)
    await expect.poll(columns).toEqual([
      { kinds: [THREAD], inGroup: true },
      { kinds: ["files.file", "files.tree", "git.diff"], inGroup: true },
    ])
    await page.screenshot({ path: `test-results/placing-via-${flow}.png` })
  })

/** Two standalone terminals after a Task. The first is in front, so
 * “after the Pane in front” and “last on the workspace” differ. */
async function twoTerminals(window: Window) {
  const { page } = window
  await cardTask(window)
  const rows = sidebarOf(page).locator("[data-pane]")
  for (const n of [1, 2]) {
    await openTerminal(page)
    await expect(rows).toHaveCount(n)
  }
  const first = await rows.first().getAttribute("data-pane")
  const second = await rows.last().getAttribute("data-pane")
  await rows.first().click()
  const tile = page.locator(`section[data-tile="${first}"]`)
  await expect(tile).toHaveAttribute("data-focused", "true")
  return {
    first,
    second,
    terminal: tile.getByRole("region", { name: "Terminal screen" }),
  }
}

test("banda files typed in a standalone terminal lands where Alt+E in that terminal does (ADR 0134, decision 4)", async () => {
  window = await startWindow({
    files: { "config/tiling.toml": 'flow = "free"\n' },
  })
  const { page } = window
  const { terminal, first } = await twoTerminals(window)
  /** Each column of the Thread's workspace by its Panes' kinds, and
   * whether it is in a Group. */
  const columns = () => {
    const workspace = kept(window).find((one) =>
      one.columns.some((c) => c.panes.some((p) => p.kind === THREAD))
    )!
    return workspace.columns.map((c) => ({
      kinds: c.panes.map((p) => p.kind),
      grouped: c.group !== undefined,
    }))
  }
  /** The columns once `open` opened Files from the first terminal;
   * then Files closes. */
  const placed = async (open: () => Promise<unknown>) => {
    await sidebarOf(page).locator(`[data-pane="${first}"]`).click()
    await terminal.click()
    await open()
    await expect.poll(() => filesAt(window)).toBeDefined()
    const at = columns()
    const { pane } = filesAt(window)!
    window.banda("call", "workspaces.close", "--params", `{"pane":"${pane}"}`)
    await expect.poll(() => filesAt(window)).toBeUndefined()
    return at
  }

  const byKey = await placed(() => page.keyboard.press("Alt+KeyE"))
  expect(byKey).toEqual([
    { kinds: [THREAD], grouped: true },
    { kinds: ["terminal.terminal"], grouped: false },
    { kinds: ["files.tree"], grouped: false },
    { kinds: ["terminal.terminal"], grouped: false },
  ])
  // The CLI typed in that terminal, which tells it its Pane.
  const banda = join(import.meta.dirname, "../../../target/debug/banda")
  const typed = await placed(async () => {
    await page.keyboard.type(`'${banda}' files .`)
    await page.keyboard.press("Enter")
  })
  expect(typed).toEqual(byKey)
  await page.screenshot({
    path: `test-results/placing-banda-pane.png`,
  })
})

/** The clients App of the apps module's tests, an App from a folder: no
 * code of Banda's names it, and its Pane's kind declares nothing of where
 * it stands. */
const CLIENTS = resolve(
  import.meta.dirname,
  "../../../platform/apps/engine/tests/folders/clients"
)

for (const ruled of [false, true])
  test(`an App from elsewhere opens by the first rule, right of the Pane in front and in focus${ruled ? "; a line of tiling.toml for its kind moves it and says how wide" : ""} (ADR 0135, decision 1, step 5)`, async () => {
    const rule = '[rule.apps.view]\nopens = "here"\nwidth = "1/3"\n'
    window = await startWindow({
      files: {
        "config/tiling.toml": `flow = "free"\n${ruled ? `\n${rule}` : ""}`,
      },
    })
    const { page } = window
    const { first, second } = await twoTerminals(window)
    window.banda("app", "install", CLIENTS)

    // The Person finds the App in the Banda menu, by its name.
    const menu = await bandaMenu(page)
    await menu.getByRole("combobox", { name: "Search" }).fill("clients")
    await menu.getByRole("option", { name: /^Clients/ }).click()
    const pane = page.getByRole("region", { name: "Clients" })
    await expect(pane.getByText("The people I work with:")).toBeVisible()

    const columns = kept(window)[0].columns
    const at = columns.findIndex((column) =>
      column.panes.some((one) => one.kind === "apps.view")
    )
    const app = columns[at].panes[0].id
    if (ruled) {
      // The Person's line: last on the workspace on screen, a third wide.
      expect(columns.map((column) => column.panes[0].id).slice(1)).toEqual([
        first,
        second,
        app,
      ])
      expect(columns[at].width).toBe("1/3")
    } else {
      // The first rule: right of the Pane in front, as wide as any.
      expect(columns.map((column) => column.panes[0].id).slice(1)).toEqual([
        first,
        app,
        second,
      ])
      expect(columns[at].width).toBeUndefined()
    }
    // Either way it is the Person's, and takes the focus.
    await expect(page.locator(`[data-tile="${app}"]`)).toHaveAttribute(
      "data-focused",
      "true"
    )
    // The file's check knows the kind: the line is no stranger's.
    expect(window.banda("settings", "check")).not.toContain("apps.view")
  })
