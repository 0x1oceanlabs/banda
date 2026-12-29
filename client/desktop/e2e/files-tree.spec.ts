import { execFileSync } from "node:child_process"
import {
  mkdirSync,
  readFileSync,
  renameSync,
  rmSync,
  writeFileSync,
} from "node:fs"
import { join } from "node:path"
import { expect, type Locator, test } from "@playwright/test"
import {
  atDoor,
  bandaMenu,
  besideTab,
  cardTab,
  draftTask,
  editorsOn,
  leaveSidebar,
  openedIn,
  pictures,
  projectId,
  sidebarOf,
  startWindow,
  type Window,
} from "./window"

let window: Window

test.afterEach(async () => {
  await window?.close()
})

/** Drops on `box` what a drag brings: files by their names, as main's
 * drag brings them back, or files with their Project in Banda's own
 * type, as the page's drag carries them. */
async function dropOn(
  box: Locator,
  {
    files = [],
    carried,
  }: { files?: string[]; carried?: { project: string; path: string }[] }
) {
  await box.evaluate(
    (element, { files, carried }) => {
      const data = new DataTransfer()
      for (const name of files) data.items.add(new File(["x"], name))
      if (carried) {
        data.setData("application/x-banda-paths", JSON.stringify(carried))
        data.setData("text/plain", carried.map((c) => c.path).join("\n"))
      }
      for (const type of ["dragenter", "dragover", "drop"])
        element.dispatchEvent(
          new DragEvent(type, {
            bubbles: true,
            cancelable: true,
            dataTransfer: data,
          })
        )
    },
    { files, carried }
  )
}

/** Writes `text` at `path` under `folder`, its folders first. */
function put(folder: string, path: string, text = "") {
  mkdirSync(join(folder, path, ".."), { recursive: true })
  writeFileSync(join(folder, path), text)
}

test("Files shows a folder as a tree: it opens folders, greys what git ignores, shows hidden files, filters, opens a file beside, follows the disk, goes up and to a path typed, and pins", async () => {
  window = await startWindow()
  const { page, dir } = window
  await draftTask(window)
  const project = join(dir, "root", "Work")
  put(project, "src/main.ts", "export const one = 1\n")
  put(project, "src/lib/util.ts", "export const two = 2\n")
  put(project, "built/out.js", "x")
  put(project, ".gitignore", "built/\n")
  put(project, ".env", "SECRET=1\n")
  put(project, "README.md", "# Work\n")
  execFileSync("git", ["init", "-q"], { cwd: project })

  // The Banda menu's Files opens the focused Project's folder.
  await bandaMenu(page)
  const menu = page.getByRole("dialog", { name: "Banda menu" })
  await menu.getByRole("combobox", { name: "Search" }).fill("Files")
  await menu
    .getByRole("option", { name: /^Files/ })
    .first()
    .click()
  await expect(menu).toBeHidden()
  const pane = page
    .locator("section")
    .filter({ has: page.getByRole("navigation", { name: "Places" }) })
  // The side panel's tab names the folder shown.
  await expect(cardTab(page, "Work")).toHaveAttribute("aria-selected", "true")
  const tree = pane.getByRole("tree")
  const row = (name: string) =>
    tree.getByRole("treeitem", { name, exact: true })

  // A folder opens as it is listed; what git ignores is greyed, not left
  // out; a dotfile shows only once hidden files do.
  await expect(row("src")).toBeVisible()
  await expect(row("built")).toHaveAttribute("data-item-git-status", "ignored")
  await expect(row(".env")).toHaveCount(0)
  await row("src").click()
  await expect(row("main.ts")).toBeVisible()
  await expect(row("lib")).toBeVisible()
  await page.keyboard.press("Control+Shift+Period")
  await expect(row(".env")).toBeVisible()
  await expect(
    pane.getByRole("button", { name: "Hidden files" })
  ).toHaveAttribute("aria-pressed", "true")
  await page.keyboard.press("Control+Shift+Period")
  await expect(row(".env")).toHaveCount(0)
  await page.screenshot({ path: "test-results/files-tree.png" })

  // Typing filters as one types, the matches under their folders;
  // Escape gives the tree back.
  await row("main.ts").click()
  await page.keyboard.type("util")
  const filter = pane.getByRole("textbox", { name: "Filter" })
  await expect(filter).toHaveValue("util")
  await expect(row("util.ts")).toBeVisible()
  await expect(row("README.md")).toHaveCount(0)
  await filter.press("Escape")
  await expect(filter).toBeHidden()
  await expect(row("README.md")).toBeVisible()

  // ↵ opens a file beside, in files.file.
  await row("main.ts").click()
  await page.keyboard.press("Enter")
  const file = page.getByRole("region", { name: "main.ts", exact: true })
  await expect(file).toBeVisible()
  await expect(file.locator('[data-line="1"]').first()).toContainText(
    "export const one"
  )

  // A file made on disk shows in the folder open, in Files' tab.
  await besideTab(page, "Work")
  put(project, "src/fresh.ts")
  await expect(row("fresh.ts")).toBeVisible()

  // Ctrl+↑ goes to the folder above, the folder it came from picked.
  await row("README.md").click()
  await page.keyboard.press("Control+ArrowUp")
  await expect(cardTab(page, "root")).toHaveAttribute("aria-selected", "true")
  await expect(row("Work")).toHaveAttribute("aria-selected", "true")

  // Ctrl+L types a path, from the folder shown; Tab completes a folder.
  await page.keyboard.press("Control+l")
  const path = pane.getByRole("combobox", { name: "Path" })
  await expect(path).toBeFocused()
  await path.press("End")
  await path.pressSequentially("Wo")
  await path.press("Tab")
  await expect(path).toHaveValue(/\/Work\/$/)
  await path.pressSequentially("sr")
  await path.press("Tab")
  await expect(path).toHaveValue(/\/Work\/src\/$/)
  await path.press("Enter")
  await expect(cardTab(page, "src")).toHaveAttribute("aria-selected", "true")
  await expect(row("main.ts")).toBeVisible()

  // A folder's menu pins it among the places, in files.toml.
  await row("lib").click({ button: "right" })
  await page.getByRole("menuitem", { name: "Pin" }).click()
  const pinned = pane
    .getByRole("navigation", { name: "Places" })
    .getByRole("group", { name: "Pinned" })
  await expect(pinned.getByRole("button", { name: "lib" })).toBeVisible()
  expect(readFileSync(join(dir, "config/files.toml"), "utf8")).toContain(
    `pinned = [${JSON.stringify(join(project, "src/lib"))}]`
  )
  await page.screenshot({ path: "test-results/files-tree-pinned.png" })
})

test("a row goes into a Thread's message by its menu or a drag, opens in an editor, and shows in its folder; so does a file's header", async () => {
  window = await startWindow()
  const { page, dir } = window
  // A tab at a door has no editor, app or folder of the machine's, and
  // drags nothing out to them: its files go into a Thread alone (#4678).
  const door = atDoor()
  const { thread, composer } = await draftTask(window)
  const project = join(dir, "root", "Work")
  put(project, "src/main.ts", "export const one = 1\nexport const two = 2\n")
  put(project, "src/util.ts", "export {}\n")
  put(project, "README.md", "# Work\n")
  const main = join(project, "src/main.ts")
  const readme = join(project, "README.md")
  // The editors this machine has; what the system shows, opens and drags.
  if (!door) {
    await editorsOn(window.app, [
      { id: "zed", name: "Zed" },
      { id: "vscode", name: "VS Code" },
    ])
    await window.app.evaluate(({ ipcMain, shell }) => {
      const done: string[] = []
      ;(globalThis as { outside?: string[] }).outside = done
      shell.openPath = async (path) => {
        done.push(`open ${path}`)
        return ""
      }
      shell.showItemInFolder = (path) => {
        done.push(`show ${path}`)
      }
      ipcMain.removeAllListeners("files.drag")
      ipcMain.on("files.drag", (_event, paths: string[]) => {
        done.push(`drag ${paths.join(" ")}`)
      })
    })
  }
  const outside = () =>
    window.app.evaluate(() => (globalThis as { outside?: string[] }).outside)
  const chips = composer.locator("[data-chip=file]")

  // The Thread first, as Files opens beside it.
  await composer.fill("Hello")
  await composer.press("Enter")
  await expect(thread.getByText("You said: Hello")).toBeVisible()
  await page.keyboard.press("Alt+e")
  const pane = page
    .locator("section")
    .filter({ has: page.getByRole("navigation", { name: "Places" }) })
  const tree = pane.getByRole("tree")
  const row = (name: string) =>
    tree.getByRole("treeitem", { name, exact: true })
  await row("src").click()
  await expect(row("main.ts")).toBeVisible()

  // A row's menu: the editor files.toml names, or the first; the others;
  // the system's app; the system's file manager; the Thread.
  const menu = page.getByRole("menu", { name: "Row" })
  await row("README.md").click({ button: "right" })
  await expect(menu.getByRole("menuitem")).toHaveText([
    /^Open/,
    /^Quick Look/,
    ...(door
      ? []
      : ["Open in Zed", "Open in", "Open with the system", /^Reveal in /]),
    "Add to chat",
    "Copy path",
    /^New file/,
    /^New folder/,
    /^Rename/,
    /^Duplicate/,
    /^Copy/,
    /^Cut/,
    /^Move to Trash/,
  ])
  await page.screenshot({ path: "test-results/files-row-menu.png" })
  if (door) await page.keyboard.press("Escape")
  else {
    await menu.getByRole("menuitem", { name: "Open in Zed" }).click()
    await expect
      .poll(() => openedIn(window.app))
      .toEqual([["zed", readme, null, null]])
    await row("README.md").click({ button: "right" })
    await menu.getByRole("menuitem", { name: "Open in", exact: true }).hover()
    await page.getByRole("menuitem", { name: "VS Code" }).click()
    await expect
      .poll(() => openedIn(window.app))
      .toEqual([
        ["zed", readme, null, null],
        ["vscode", readme, null, null],
      ])
    await row("README.md").click({ button: "right" })
    await menu.getByRole("menuitem", { name: /^Reveal in / }).click()
    await expect.poll(outside).toEqual([`show ${readme}`])
  }

  // Add to chat names it in the Thread's message, from the Project's
  // folder, as `@` does; and the Thread gets the focus.
  await row("README.md").click({ button: "right" })
  await menu.getByRole("menuitem", { name: "Add to chat" }).click()
  await expect(chips).toHaveAttribute("data-value", "README.md")
  await expect(page.locator("section[data-focused=true]")).toContainText(
    "You said: Hello"
  )

  // A row dragged out is main's drag, of the file itself; dropped back on
  // the composer, it is named there, not copied in. A tab has no path of
  // a file the system drops, which comes in by its bytes (drop.spec).
  if (!door) {
    await row("main.ts").dragTo(composer)
    await expect.poll(outside).toContain(`drag ${main}`)
    await dropOn(composer, { files: ["main.ts"] })
    await expect(chips).toHaveCount(2)
    await expect(chips.nth(1)).toHaveAttribute("data-value", "src/main.ts")
  }
  // A drag the page runs, as outside Banda's window, carries Banda's own
  // type, which the composer names too.
  await dropOn(composer, {
    carried: [
      {
        project: projectId(window, "Work"),
        path: join(project, "src/util.ts"),
      },
    ],
  })
  const named = door ? 2 : 3
  await expect(chips).toHaveCount(named)
  await expect(chips.nth(named - 1)).toHaveAttribute(
    "data-value",
    "src/util.ts"
  )
  await expect(composer).not.toContainText(project)

  // A file's header: in the editor at the line it opened at, and in its
  // folder.
  await composer.press("Control+a")
  await composer.press("Backspace")
  await composer.fill("See `src/main.ts:2`")
  await composer.press("Enter")
  await thread
    .locator("[data-quotable] a[data-file][data-kind=code]")
    .last()
    .click()
  const file = page.getByRole("region", { name: "main.ts", exact: true })
  await expect(file).toBeVisible()
  if (door) {
    await page.screenshot({ path: "test-results/files-header.png" })
    await expect(
      file.getByRole("button", {
        name: /^Open in |^Open with the system$|^Reveal in /,
      })
    ).toHaveCount(0)
    return
  }
  const open = file.getByRole("button", { name: "Open in Zed" })
  await expect(open).toHaveAttribute("data-tip", "Open in Zed at line 2")
  await open.click()
  await expect
    .poll(async () => (await openedIn(window.app))?.at(-1))
    .toEqual(["zed", main, 2, null])
  await file.getByRole("button", { name: /^Reveal in / }).click()
  await expect.poll(async () => (await outside())?.at(-1)).toBe(`show ${main}`)
  await page.screenshot({ path: "test-results/files-header.png" })
})

test("Add to chat with no Thread in the Project says so", async () => {
  window = await startWindow()
  const { page, dir } = window
  const { thread, composer } = await draftTask(window)
  put(join(dir, "root", "Work"), "README.md", "# Work\n")
  // The window has the keys once the new Thread's box has the focus.
  await expect(composer).toBeFocused()
  // No Thread: the new one becomes Files, offered under it, and Files is all
  // there is.
  await thread.getByRole("button", { name: "Files", exact: true }).click()
  await expect(composer).toBeHidden()
  const pane = page
    .locator("section")
    .filter({ has: page.getByRole("navigation", { name: "Places" }) })
  const row = pane.getByRole("treeitem", { name: "README.md", exact: true })
  await expect(row).toBeVisible()
  await row.click({ button: "right" })
  await page.getByRole("menuitem", { name: "Add to chat" }).click()
  await expect(
    page.getByText("No Task in this Project to add it to.")
  ).toBeVisible()
})

test("Files says its Project's folder is not there, and lists it once it is located (#3969)", async () => {
  // A Project from before, whose folder is no longer there.
  const project = "01a192e5-5e2b-76a7-931a-79a494cb1801"
  const manifest = {
    id: project,
    name: "old",
    folder: "/nonexistent/banda-old",
    author: { kind: "person", id: "01a192e5-416d-7657-825a-a16f9f43fba6" },
    command: "01a192e5-5e28-794a-b76c-76ef600978a9",
    created_at: 1,
  }
  window = await startWindow({
    files: {
      [`data/projects/${project}/project.json`]: JSON.stringify(manifest),
    },
  })
  const { page, dir } = window
  await expect(sidebarOf(page)).toBeVisible()
  // Brought forward by its row: the window shows one at a time.
  const front = async (pane: string) => {
    await page.locator(`[data-pane="${pane}"]`).click()
    // The list holds still under the pointer (ADR 0098): away from it.
    await leaveSidebar(page)
    return { id: pane, tile: page.locator(`[data-tile="${pane}"]`) }
  }
  const open = async (kind: string, args: object) => {
    const opened = await window.asWindow("workspaces.open", {
      project,
      kind,
      args,
    })
    return front((opened as { pane: string }).pane)
  }
  const opens = (folder = "") => open("files.tree", { dir: folder })
  const files = await opens()
  await expect(files.tile).toContainText("This folder is not there")
  await expect(files.tile).toContainText("is gone: locate it first.")
  await pictures(window, "files-folder-missing")
  // So does one that was on that folder before it went.
  const before = await opens(manifest.folder)
  await expect(before.tile).toContainText("This folder is not there")
  // A file of it is not read either.
  const file = await open("files.file", { path: "plan.md" })
  await expect(file.tile).toContainText("This file cannot be read")

  // Located where its work is now, the same Panes list it.
  const moved = join(dir, "moved")
  put(moved, "plan.md", "# Plan\n")
  const locate = JSON.stringify({ project, folder: moved })
  window.banda("call", "projects.locate", "--params", locate)
  for (const { id } of [before, files]) {
    const { tile: pane } = await front(id)
    await expect(pane.getByRole("treeitem", { name: "plan.md" })).toBeVisible()
    await expect(pane).not.toContainText("This folder is not there")
  }

  const { tile: plan } = await front(file.id)
  await expect(plan).toContainText("Plan")
  await expect(plan).not.toContainText("This file cannot be read")

  // Moved again, a Pane in a folder of it stays in that one (#5466). At a
  // door no window starts the engine again, which finds the folder gone.
  let last = moved
  if (!atDoor()) {
    put(moved, "src/deep.ts", "")
    const { tile: inside } = await opens(join(moved, "src"))
    const deep = inside.getByRole("treeitem", { name: "deep.ts" })
    await expect(deep).toBeVisible()
    last = join(dir, "third")
    renameSync(moved, last)
    const engine = window.engine()!
    process.kill(engine, "SIGKILL")
    await expect.poll(() => window.engine() ?? engine).not.toBe(engine)
    await expect(() => {
      const { ok } = JSON.parse(window.banda("call", "projects.list"))
      expect(ok).toContainEqual(
        expect.objectContaining({ id: project, missing: true })
      )
    }).toPass()
    const again = JSON.stringify({ project, folder: last })
    window.banda("call", "projects.locate", "--params", again)
    await expect(inside).toContainText(join(last, "src"))
    await expect(deep).toBeVisible()
  }

  // Gone while the engine runs, which lists the Project as open still.
  rmSync(last, { recursive: true })
  const later = await opens()
  await expect(later.tile).toContainText("This folder is not there")
})
