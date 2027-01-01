import { readFileSync } from "node:fs"
import { join } from "node:path"
import { expect, test } from "@playwright/test"
import {
  agentCalls,
  agentRuns,
  bandaMenu,
  cardTask,
  draftTask,
  startWindow,
  type Window,
  sidebarOf,
} from "./window"

let window: Window

test.afterEach(async () => {
  await window?.close()
})

test("keys.toml binds a key, frees one, and the bar names what is wrong", async () => {
  window = await startWindow({
    files: {
      "config/keys.toml":
        '[binds]\n"Alt+M" = "pane.new"\n"Alt+W" = "none"\n"Alt+J" = "pane.nothing"\n',
    },
  })
  const { page } = window
  await cardTask(window)
  const problem = page.getByRole("status", { name: /^The look: / })
  await expect(problem).toHaveAttribute(
    "aria-label",
    /keys\.toml:4:1: Alt\+J: Banda has no action pane\.nothing/
  )
  // Alt+M opens a New Task, as Alt+N still does.
  await page.keyboard.press("Alt+KeyM")
  const draft = page.getByRole("region", { name: "New", exact: true })
  await expect(draft).toHaveAttribute("data-focused", "true")
  // Alt+W is the Pane's now: nothing closes.
  await page.keyboard.press("Alt+KeyW")
  await page.waitForTimeout(300)
  await expect(draft).toBeVisible()
})

test("Alt+K is the key sheet: sections and families, and Tab binds or frees a key in keys.toml", async () => {
  window = await startWindow()
  const { page, dir } = window
  const file = join(dir, "config/keys.toml")
  const { composer } = await draftTask(window)
  await expect(composer).toBeFocused()
  const menu = page.getByRole("dialog", { name: "Banda menu" })
  const search = menu.getByRole("combobox", { name: "Search" })

  // Every action by section; a family is one row, which Enter goes into.
  await page.keyboard.press("Alt+KeyK")
  for (const section of ["Tasks", "Panes", "Banda"])
    await expect(menu.getByRole("group", { name: section })).toBeVisible()
  const focus = menu.getByRole("option", { name: /^Focus a Pane(?!,)/ })
  await expect(focus).toContainText("←")
  await page.screenshot({ path: "test-results/36-key-sheet.png" })
  await focus.click()
  await expect(menu.getByRole("option")).toHaveCount(4)
  await search.press("Backspace")

  // Tab, then Add a key: the next key pressed is bound, Alt+K too, and
  // written to keys.toml; the row shows it beside its own.
  await search.fill("over the whole window")
  await search.press("Tab")
  const acts = menu.getByRole("listbox", { name: "Actions" })
  await acts.getByRole("option", { name: "Add a key…" }).click()
  await expect(search).toHaveAttribute("placeholder", /^Press the keys for/)
  await search.press("KeyM")
  await expect(menu.getByRole("status")).toContainText(
    "hold Alt, Ctrl or Super"
  )
  await search.press("Alt+KeyK")
  await expect(menu.getByRole("status")).toContainText(
    "Alt+K runs “The Pane over the whole window, or back” now, not “Every action and its key”"
  )
  await expect
    .poll(() => readFileSync(file, "utf8"))
    .toContain('"Alt+K" = "pane.zoom"')
  await search.fill("over the whole window")
  const row = menu.getByRole("option").first()
  const keys = row.locator("[data-slot=menu-key]")
  await expect(keys).toHaveCount(2)
  await expect(keys.last()).toHaveAttribute("title", /^keys\.toml, line \d+$/)

  // Free Alt+K: it goes to the Pane.
  await search.press("Tab")
  await acts.getByRole("option", { name: "Free Alt+K" }).click()
  await expect
    .poll(() => readFileSync(file, "utf8"))
    .toContain('"Alt+K" = "none"')
  await expect(keys).toHaveCount(1)
})

test("an Agent binds Banda's keys for its Person: Alt+M fills the window with the Pane, Ctrl+Alt+H opens an address (ADR 0071)", async () => {
  window = await startWindow()
  const { page, dir } = window
  const file = join(dir, "config/keys.toml")
  const { thread, composer } = await draftTask(window)
  // A session of the Thread's opens, whose Agent has Banda's commands
  // under its pass.
  await composer.fill("hello")
  await composer.press("Enter")
  await expect(thread.getByText("You said: hello")).toBeVisible()

  // It finds the action by words of its title, and binds it; and one
  // with what it takes, an address. They are commands of `banda`, which
  // an Agent runs seldom, and no tools (ADR 0173, decision 4).
  const found = await agentRuns(
    window,
    "keys_list",
    "--find",
    "over the whole window"
  )
  expect(found.code, found.stderr).toBe(0)
  const [fill] = JSON.parse(found.stdout)
  expect(fill.id).toBe("pane.zoom")
  const bound = await agentRuns(
    window,
    ...["keys_bind", "--key", "Alt+M", "--action", fill.id]
  )
  expect(bound.stdout).toContain("Alt+M runs")
  const address = JSON.stringify({ address: "https://example.com/banda" })
  const opens = await agentRuns(
    window,
    ...["keys_bind", "--key", "Ctrl+Alt+H", "--action", "browser.open"],
    ...["--args", address]
  )
  expect(opens.code, opens.stderr).toBe(0)
  const written = readFileSync(file, "utf8")
  expect(written).toContain('"Alt+M" = "pane.zoom"')
  expect(written).toContain('args = { address = "https://example.com/banda" }')
  // A line the look would name is refused, and the file kept.
  const refused = await agentRuns(
    window,
    ...["keys_bind", "--key", "Alt+J", "--action", "no.such"]
  )
  expect(refused.code).not.toBe(0)
  expect(refused.stderr).toContain("Banda has no action no.such")
  expect(readFileSync(file, "utf8")).toBe(written)
  // A key that acts as the Person is theirs alone to bind (ADR 0083).
  const asPerson = await agentRuns(
    window,
    ...["keys_bind", "--key", "Ctrl+Alt+J", "--action", "task.new"],
    ...["--args", JSON.stringify({ ask: "hello" })]
  )
  expect(asPerson.code).toBe(5)
  expect(asPerson.stderr).toContain("Only your Person binds")
  expect(readFileSync(file, "utf8")).toBe(written)
  // By the tool's name, `banda mcp` says which command does it now.
  const left = await agentCalls(window, "keys_bind", {
    key: "Alt+J",
    action: fill.id,
  })
  expect(left.isError).toBe(true)
  expect(left.content[0].text).toContain("run `banda keys_bind --help`")
  expect(readFileSync(file, "utf8")).toBe(written)

  // The key sheet shows Alt+M in force beside Banda's own: the window has
  // the new keys.
  const menu = page.getByRole("dialog", { name: "Banda menu" })
  const search = menu.getByRole("combobox", { name: "Search" })
  await page.keyboard.press("Alt+KeyK")
  await search.fill("over the whole window")
  await expect(
    menu.getByRole("option").first().locator("[data-slot=menu-key]")
  ).toHaveCount(2)
  // The first clears the words.
  await search.press("Escape")
  await search.press("Escape")
  await expect(menu).toBeHidden()
  // As other tests do after the menu, the focus is the composer's again.
  await composer.click()

  // Each key works: the Pane fills the window and comes back, and the
  // address opens.
  await page.keyboard.press("Alt+KeyM")
  await expect(sidebarOf(page)).toBeHidden()
  await expect(thread).toBeVisible()
  await page.keyboard.press("Alt+KeyM")
  await expect(sidebarOf(page)).toBeVisible()
  await page.keyboard.press("Control+Alt+KeyH")
  // The address shows its site.
  await expect(page.getByRole("textbox", { name: "Address" })).toHaveValue(
    "example.com"
  )
})

test('the Banda menu never turns off the Person\'s own keys by itself: "own keys" and Enter leave them, "keys" opens their settings, ↓ and Enter do not (#5863)', async () => {
  window = await startWindow({
    files: { "config/keys.toml": '[binds]\n"Ctrl+Alt+Y" = "menu.keys"\n' },
  })
  const { page } = window
  await cardTask(window)
  const menu = page.getByRole("dialog", { name: "Banda menu" })
  const search = menu.getByRole("combobox", { name: "Search" })
  const reset = menu.getByRole("option", { name: /^Banda's own keys/ })
  // The Person's own key, which opens the key sheet.
  const mine = async () => {
    await page.keyboard.press("Control+Alt+KeyY")
    await expect(search).toHaveAttribute("placeholder", "Search actions…")
    await page.keyboard.press("Escape")
    await expect(menu).toBeHidden()
  }
  await mine()
  await bandaMenu(page)
  await search.fill("keys")
  await search.press("Enter")
  await expect(menu).toBeHidden()
  await expect(page.locator("[data-sheet]")).toContainText("Keys")
  await page.keyboard.press("Escape")
  await expect(page.locator("[data-sheet]")).toBeHidden()
  await mine()
  await bandaMenu(page)
  await search.fill("own keys")
  await expect(reset).toHaveAttribute("aria-selected", "false")
  await search.press("Enter")
  await expect(menu).toBeVisible()
  await page.keyboard.press("Escape")
  await page.keyboard.press("Escape")
  await expect(menu).toBeHidden()
  await mine()
  await bandaMenu(page)
  await search.fill("own keys")
  await search.press("ArrowDown")
  await expect(reset).toHaveAttribute("aria-selected", "true")
  await search.press("Enter")
  await expect(menu).toBeHidden()
  await page.keyboard.press("Control+Alt+KeyY")
  await page.waitForTimeout(300)
  await expect(menu).toBeHidden()
})
