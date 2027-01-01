/**
 * Run in the desktop's window alone. Those that run at a door too are in
 * `projects.spec.ts` (`AT_THE_DOOR`, playwright.config.ts).
 */
import {
  existsSync,
  mkdirSync,
  mkdtempSync,
  symlinkSync,
  writeFileSync,
} from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { expect, test } from "@playwright/test"
import {
  toSection,
  addProject,
  bandaMenu,
  draftTask,
  leaveSidebar,
  lineOf,
  startWindow,
  type Window,
} from "./window"

let window: Window

test.afterEach(async () => {
  await window?.close()
})

test("Add Project adds a folder on disk from the Banda menu, and one banda project add made shows at once (ADR 0127)", async () => {
  window = await startWindow()
  const { page, dir, banda } = window
  await draftTask(window)
  const work = join(dir, "work")
  for (const folder of ["app", "api", "cli"])
    mkdirSync(join(work, folder), { recursive: true })
  const menu = page.getByRole("dialog", { name: "Banda menu" })
  const search = menu.getByRole("combobox", { name: "Search" })

  // The Banda menu's "Add Project"; "Local folder" starts the path at ~ and
  // lists the folders that fit what is typed.
  await addProject(page)
  await search.fill("local")
  await search.press("Enter")
  await expect(search).toHaveValue("~/")
  await search.fill(`${work}/ap`)
  await expect(menu.getByRole("option").first()).toContainText("Create & Add")
  await expect(menu.getByRole("option", { name: "api" })).toBeVisible()
  await page.screenshot({ path: "test-results/30-add-project-folder.png" })
  await menu.getByRole("option", { name: "app" }).click()
  await expect(search).toHaveValue(`${work}/app/`)
  await expect(menu.getByRole("option").first()).toHaveText(/^Add/)

  // Enter adds it, and its new Thread opens.
  await search.press("Enter")
  await expect(menu).toBeHidden()
  await expect(page.getByRole("button", { name: "Project: app" })).toBeVisible()

  // A Project added from a terminal shows as the engine says so (ADR
  // 0127): the window is not brought to the front for it.
  banda("project", "add", join(work, "cli"))
  await bandaMenu(page)
  await search.fill("cli")
  await expect(menu.getByRole("group", { name: "Results" })).toContainText(
    "cli"
  )
})

test("Enter in Local folder goes into the first folder, and the home folder is a Project only by choosing it (#5778)", async () => {
  const home = mkdtempSync(join(tmpdir(), "banda-home-"))
  for (const folder of ["code", "docs"]) mkdirSync(join(home, folder))
  window = await startWindow({ env: { HOME: home } })
  const { page } = window
  await draftTask(window)
  const menu = page.getByRole("dialog", { name: "Banda menu" })
  const search = menu.getByRole("combobox", { name: "Search" })
  const picked = menu.getByRole("option", { selected: true })
  await addProject(page)
  await search.fill("local")
  await search.press("Enter")
  await expect(search).toHaveValue("~/")
  await expect(menu.getByRole("option").first()).toHaveText(/^Add/)
  await expect(picked).toHaveText("code")
  await page.screenshot({ path: "test-results/home-folder.png" })
  await search.press("Enter")
  await expect(search).toHaveValue("~/code/")
  await expect(picked).toHaveText(/^Add/)
  await search.press("Enter")
  await expect(menu).toBeHidden()
  await expect(
    page.getByRole("button", { name: "Project: code" })
  ).toBeVisible()
})

test("with no Agent installed, a first start says so of each, and not that one is signed out (#5778)", async () => {
  const dir = mkdtempSync(join(tmpdir(), "banda-none-"))
  for (const folder of ["home", "clean", "bin"]) mkdirSync(join(dir, folder))
  symlinkSync(process.execPath, join(dir, "bin/node"))
  window = await startWindow({
    dir,
    asked: false,
    env: {
      HOME: join(dir, "home"),
      BANDA_CONFIG: join(dir, "clean"),
      PATH: `${join(dir, "bin")}:/usr/bin:/bin`,
    },
  })
  const { page } = window
  const connect = page.getByRole("region", { name: "Connect an Agent" })
  await expect(connect.getByText(/^Not installed/).first()).toBeVisible()
  await expect(page.getByText(/is signed out/)).toHaveCount(0)
})

test("Add Project asks in the menu whether to trust a folder that looks foreign, Not yet puts its card off, and its settings change it later", async () => {
  window = await startWindow()
  const { page, dir, banda } = window
  await draftTask(window)
  const widget = join(dir, "work", "widget")
  mkdirSync(join(widget, ".claude"), { recursive: true })
  writeFileSync(join(widget, ".mcp.json"), "{}\n")
  const menu = page.getByRole("dialog", { name: "Banda menu" })
  const search = menu.getByRole("combobox", { name: "Search" })
  const listed = (name: string) =>
    (
      JSON.parse(banda("call", "projects.list")) as {
        ok: { name: string; trusted: boolean; trust_said?: boolean }[]
      }
    ).ok.find((one) => one.name === name)
  const trusted = () => listed("widget")?.trusted
  /** The settings at the Project `name`, by their route. */
  const projectSettings = async (name: string) => {
    banda("menu", "settings.projects")
    const pane = page.getByRole("main").filter({ hasText: "Settings" })
    const picker = pane.getByRole("combobox", { name: "Project" })
    await picker.click()
    await page
      .getByRole("option", { name: new RegExp(`(^| )${name}$`) })
      .click()
    await expect(picker).toContainText(name)
    return pane
  }

  // Add on a folder that holds what a Harness loads asks first, in the
  // menu: what waits, Not yet then Trust, and isolation greyed for now.
  await addProject(page)
  await search.fill("local")
  await search.press("Enter")
  await search.fill(`${widget}/`)
  await expect(menu.getByRole("option").first()).toHaveText(/^Add/)
  await search.press("Enter")
  await expect(
    menu.getByRole("heading", { name: "Code you didn't write?" })
  ).toBeVisible()
  await expect(menu.getByRole("status")).toHaveText(
    "It has .claude/ and .mcp.json"
  )
  await expect(menu.getByRole("list", { name: "What waits" })).toContainText(
    ".mcp.json"
  )
  await expect(menu.getByRole("option", { selected: true })).toContainText(
    "Not yet"
  )
  await expect(
    menu.getByRole("switch", { name: "Run it isolated" })
  ).toBeDisabled()
  // Trust gives its Agents the Person's GitHub token and ssh-agent too
  // (ADR 0083).
  await expect(menu.getByRole("option", { name: /^Trust/ })).toContainText(
    "Its Agents also get your GitHub token and ssh-agent."
  )
  await page.screenshot({ path: "test-results/31-add-project-trust.png" })
  // ⌫ goes back to the path as it was typed, and Add asks again.
  await search.press("Backspace")
  await expect(search).toHaveValue(`${widget}/`)
  await search.press("Enter")
  await expect(menu.getByRole("option", { name: /^Trust/ })).toBeVisible()

  // Enter takes Not yet: the Project is added, not trusted, and its sign
  // wears the corner.
  await search.press("Enter")
  await expect(menu).toBeHidden()
  await expect(
    page.getByRole("button", { name: "Project: widget" })
  ).toBeVisible()
  expect(trusted()).toBe(false)
  await expect(page.locator("[data-untrusted]").first()).toBeVisible()

  // A Project not trusted is no card in Your turn (ADR 0098, decision 16,
  // as amended 2026-12-17; #4008). Its settings trust it, on a card that
  // says what trust gives, a line each, and keeps Cancel.
  const sidebar = page.getByRole("complementary", { name: "Sidebar" })
  await expect(sidebar.locator("[data-project-card]")).toHaveCount(0)
  const settings = await projectSettings("widget")
  await settings.getByRole("button", { name: "Trust…" }).click()
  const card = page.getByRole("dialog", { name: "Trust widget?" })
  await expect(card).toContainText(".claude/")
  await expect(card).toContainText("Push and open pull requests")
  await expect(card.getByRole("button", { name: "Cancel" })).toBeVisible()
  await card.getByRole("button", { name: "Trust widget", exact: true }).click()
  await expect(card).toBeHidden()
  await expect.poll(trusted).toBe(true)
  expect(listed("widget")?.trust_said).toBe(true)
  await expect(page.locator("[data-untrusted]")).toHaveCount(0)

  // Added again, a folder that already is a Project asks nothing, and
  // keeps the trust it has.
  await addProject(page)
  await search.fill("local")
  await search.press("Enter")
  await search.fill(`${widget}/`)
  await expect(menu.getByRole("option").first()).toHaveText(/^Add/)
  await search.press("Enter")
  await expect(menu).toBeHidden()
  expect(trusted()).toBe(true)

  // Its settings take the trust back, and offer it again; its card in
  // Your turn stays off.
  await projectSettings("widget")
  await expect(
    settings.getByRole("switch", { name: "Isolated" })
  ).toBeDisabled()
  await expect(settings.getByRole("button", { name: "Trust…" })).toBeHidden()
  await settings.getByRole("button", { name: "Stop trusting" }).click()
  await expect(settings.getByRole("button", { name: "Trust…" })).toBeVisible()
  await expect.poll(trusted).toBe(false)
  await expect(sidebar.locator("[data-project-card]")).toHaveCount(0)

  // A Project of the Person's own folder is trusted, as nothing marked
  // it foreign, and its Agents get the ssh-agent only once the Person says
  // they trust it, fence or none. Where no fence holds, as here, `gh`
  // reaches the GitHub token itself, so its settings say nothing of it;
  // where the fence holds, they do (the fence holding's test).
  const mine = join(dir, "work", "mine")
  mkdirSync(mine, { recursive: true })
  banda("project", "add", mine)
  expect(listed("mine")?.trusted).toBe(true)
  expect(listed("mine")?.trust_said).toBeFalsy()
  await projectSettings("mine")
  const trust = page.locator('[data-key$=".trust"]')
  await expect(trust).toContainText(
    "Trusted, as nothing marked it foreign: its settings, hooks and MCP servers load. Its Agents get your ssh-agent once you say you trust it."
  )
  await expect(trust).not.toContainText("GitHub")
  await trust.getByRole("button", { name: "Say you trust it…" }).click()
  const saying = page.getByRole("dialog", {
    name: "Give mine's Agents your ssh-agent?",
  })
  await expect(saying).toContainText(
    "Say you trust it, and its Agents get your ssh-agent from their next turn."
  )
  await saying.getByRole("button", { name: "Trust", exact: true }).click()
  await expect(trust).toContainText(
    "Trusted. Claude Code and Codex load its own settings, hooks and MCP servers, from their next turn. Its Agents also get your ssh-agent."
  )
  await expect.poll(() => listed("mine")?.trust_said).toBe(true)
  await expect(
    trust.getByRole("button", { name: "Stop trusting" })
  ).toBeVisible()
  await expect(
    trust.getByRole("button", { name: /Trust…|trust it…/ })
  ).toHaveCount(0)
})

test("Open in Files adds the folder picked in the system's picker, opened where the path points", async () => {
  window = await startWindow()
  const { page, dir, app } = window
  await draftTask(window)
  const work = join(dir, "work")
  const picked = join(work, "picked")
  mkdirSync(picked, { recursive: true })
  // The system's picker answers with the folder, and keeps where it opened.
  await app.evaluate(({ dialog }, folder) => {
    const at = globalThis as { pickedAt?: string }
    dialog.showOpenDialog = async (...args: unknown[]) => {
      const options = args.at(-1) as { defaultPath?: string }
      at.pickedAt = options.defaultPath
      return { canceled: false, filePaths: [folder] }
    }
  }, picked)
  const menu = page.getByRole("dialog", { name: "Banda menu" })
  const search = menu.getByRole("combobox", { name: "Search" })

  await addProject(page)
  await search.fill("local")
  await search.press("Enter")
  await search.fill(`${work}/pi`)
  await expect(menu.getByRole("option", { name: "picked" })).toBeVisible()
  await page.screenshot({ path: "test-results/31-open-in-files.png" })
  await menu.getByRole("button", { name: "Open in Files" }).click()
  await expect(menu).toBeHidden()
  await expect(
    page.getByRole("button", { name: "Project: picked" })
  ).toBeVisible()
  expect(
    await app.evaluate(() => (globalThis as { pickedAt?: string }).pickedAt)
  ).toBe(work)
})

test("a Project is pinned, named, archived and removed in its settings, as in T3 Code (ADR 0098, decision 16)", async () => {
  window = await startWindow()
  const { page, dir, banda } = window
  const { thread, composer } = await draftTask(window)
  await composer.fill("hello")
  await composer.press("Enter")
  await expect(thread).not.toHaveAccessibleName(/^New( Task)?$/)
  const lab = join(dir, "lab")
  mkdirSync(lab)
  banda("project", "add", lab)
  // Settings, at the Projects.
  await page.keyboard.press("Alt+Comma")
  const settings = page.getByRole("main").filter({ hasText: "Settings" })
  await toSection(settings, "Projects")
  const picker = settings.getByRole("combobox", { name: "Project" })
  await expect(picker).toContainText("Work")
  const pin = settings.getByRole("switch", { name: "Pin Project" })
  await pin.click()
  await expect(pin).toBeChecked()

  // A new name shows in the sidebar.
  const name = settings.getByRole("textbox", { name: "Project name" })
  await name.fill("Home")
  await name.press("Enter")
  await expect(
    lineOf(page, "hello").getByRole("img", { name: "Home" })
  ).toBeVisible()

  // Its words to its Agents are kept as the field goes (ADR 0165).
  const words = settings.getByRole("textbox", { name: "Instructions" })
  await words.fill("Never push to main.")
  await picker.click()
  await page.getByRole("option", { name: "lab" }).click()
  await expect(words).toHaveValue("")
  await picker.click()
  // The sidebar has a Home too: the picker's own.
  await page.locator('[data-slot="select-item"]', { hasText: "Home" }).click()
  await expect(words).toHaveValue("Never push to main.")

  // Archived, lab stays only in the settings, where it can come back.
  await picker.click()
  await page.getByRole("option", { name: "lab" }).click()
  await settings.getByRole("button", { name: "Archive" }).click()
  await expect(picker).toContainText("lab (archived)")
  await expect(
    settings.getByRole("button", { name: "Unarchive" })
  ).toBeVisible()
  await page.screenshot({ path: "test-results/33-project-settings.png" })

  // Remove asks first, then the Project goes and its folder stays.
  await settings.getByRole("button", { name: "Remove Project" }).click()
  const ask = page.getByRole("dialog", {
    name: 'Remove Project "lab" and delete its 0 Tasks?',
  })
  await expect(ask).toContainText(lab)
  await expect(ask).toContainText("This action cannot be undone.")
  await page.screenshot({ path: "test-results/34-remove-project.png" })
  await ask.getByRole("button", { name: "Remove Project" }).click()
  await expect(ask).toBeHidden()
  await expect(picker).toContainText("Home")
  await picker.click()
  await expect(page.getByRole("option", { name: /lab/ })).toBeHidden()
  await page.keyboard.press("Escape")
  expect(existsSync(lab)).toBe(true)
})

test("a Project whose folder is gone is a card in Your turn, and Locate folder opens it where its work is now (ADR 0098, decision 16)", async () => {
  // A Project from before, whose folder is no longer there.
  const id = "01a192e5-5e2b-76a7-931a-79a494cb1801"
  const manifest = {
    id,
    name: "old",
    folder: "/nonexistent/banda-old",
    author: { kind: "person", id: "01a192e5-416d-7657-825a-a16f9f43fba6" },
    command: "01a192e5-5e28-794a-b76c-76ef600978a9",
    created_at: 1,
  }
  window = await startWindow({
    files: { [`data/projects/${id}/project.json`]: JSON.stringify(manifest) },
  })
  const { page, dir } = window
  const moved = join(dir, "moved")
  mkdirSync(moved)
  const sidebar = page.getByRole("complementary", { name: "Sidebar" })
  const old = sidebar.getByRole("option", { name: "“old” is missing" })
  await expect(old).toContainText("Project /nonexistent/banda-old")

  // The bar's Mark calls for it, as its card does (#3898).
  const logo = page.getByRole("banner").locator("[data-logo]")
  await expect(logo).toHaveAccessibleName("Banda: Failed")

  // The New Task the start draws takes the keys as it comes: after the
  // click below, that would close the small Inbox (#5228).
  await expect(
    page.getByRole("region", { name: "New", exact: true }).getByRole("textbox")
  ).toBeFocused()

  // The bar's count says it too with the sidebar hidden, and leads to it.
  await page.keyboard.press("Alt+A")
  await expect(sidebar).toBeHidden()
  const count = page.getByRole("banner").getByRole("button", {
    name: "1 ask you",
    exact: true,
  })
  // It opens the small Inbox once it has heard the sidebar went, a drawing
  // after it went: pressed before, the click lands on neither (#4938).
  await expect(count).toHaveAttribute("aria-haspopup", "dialog")
  await count.click()
  await expect(
    page
      .getByRole("dialog", { name: "Inbox" })
      .getByRole("option", { name: "“old” is missing" })
  ).toBeVisible()
  await page.screenshot({ path: "test-results/35-count-project.png" })
  await page.keyboard.press("Escape")
  await page.keyboard.press("Alt+A")

  // Its menu's first entry, Locate folder, opens "Locate
  // folder" where the folder was.
  const menu = page.getByRole("dialog", { name: "Banda menu" })
  const search = menu.getByRole("combobox", { name: "Search" })
  await old.click({ button: "right" })
  await page.getByRole("menuitem", { name: "Locate folder" }).click()
  await expect(search).toHaveValue("/nonexistent/")
  await page.keyboard.press("Escape")
  await expect(menu).toBeHidden()

  // So does its card's Locate….
  await old.getByText("Locate…", { exact: true }).click()
  await expect(search).toHaveValue("/nonexistent/")
  await search.fill(moved)
  await expect(menu.getByRole("option").first()).toHaveText(/^Locate/)
  await page.screenshot({ path: "test-results/35-locate-folder.png" })
  await search.press("Enter")
  await expect(menu).toBeHidden()
  await expect(page.getByRole("button", { name: "Project: old" })).toBeVisible()
  await expect(logo).toHaveAccessibleName("Banda")
  // Found, its card goes, and the list is drawn as it is once the pointer
  // is off it (ADR 0098, decision 6).
  await leaveSidebar(page)
  await expect(old).toHaveCount(0)
})
