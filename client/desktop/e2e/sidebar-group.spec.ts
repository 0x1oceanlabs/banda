/** How a missing Project is found again or removed (ADR 0098, S11). */
import { writeFileSync } from "node:fs"
import { join } from "node:path"
import { expect, test } from "@playwright/test"
import {
  GLASS,
  leaveSidebar,
  nextCard,
  sidebarOf,
  startWindow,
  wallpaper,
  type Window,
} from "./window"

let window: Window
test.afterEach(async () => {
  await window?.close()
})

/** The window at 1440×900, its desk's glass made of a picture. */
async function wide({ app, page, dir }: Window) {
  wallpaper(dir)
  await app.evaluate(({ BrowserWindow }) =>
    BrowserWindow.getAllWindows()[0]?.setContentSize(1440, 900)
  )
  await page.setViewportSize({ width: 1440, height: 900 })
}

/** The window in `mode`, on its glass, with no motion, once the desk's
 * picture has painted and no toast is on its way out. */
async function look({ page, dir }: Window, mode: "dark" | "light") {
  const html = page.locator("html")
  writeFileSync(
    join(dir, "config/look.toml"),
    `mode = "${mode}"\n${GLASS}[motion]\noff = true\n`
  )
  if (mode === "dark") await expect(html).toHaveClass(/\bdark\b/)
  else await expect(html).not.toHaveClass(/\bdark\b/)
  await page.waitForTimeout(250)
  await expect(
    page.locator('[data-sonner-toast][data-removed="true"]')
  ).toHaveCount(0)
}

/** The window as it is now, dark and light, as
 * `sidebar-<step>-<name>-<mode>`; with `pointer`, the pointer stays where
 * it is. */
async function shots(
  window: Window,
  name: string,
  { pointer = false, step = "s8b" } = {}
) {
  if (!pointer) await window.page.mouse.move(1400, 450)
  for (const mode of ["dark", "light"] as const) {
    await look(window, mode)
    await window.page.screenshot({
      path: `test-results/sidebar-${step}-${name}-${mode}.png`,
      animations: "disabled",
    })
  }
}

test("a Project whose folder is missing is a card in Your turn: Enter opens Locate…, and Remove… asks first, then removes it (ADR 0098, S11)", async () => {
  test.setTimeout(240_000)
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
  const { page } = window
  await expect(nextCard(page)).toBeVisible()
  await wide(window)
  const panel = sidebarOf(page).getByRole("listbox")
  const old = panel.getByRole("option", { name: "“old” is missing" })
  await expect(old).toContainText("Project /nonexistent/banda-old")
  await expect(old).toHaveAttribute(
    "aria-description",
    "Project /nonexistent/banda-old. Its folder moved or was deleted. Locate… or Remove…"
  )
  await expect(old).toContainText("Locate…")
  await expect(old).toContainText("Remove…")
  await leaveSidebar(page)
  await shots(window, "missing-card", { step: "s11" })

  // Enter on it opens the Banda menu's Locate folder where it was.
  await page.keyboard.press("Alt+KeyL")
  await expect(panel).toBeFocused()
  await expect(async () => {
    await page.keyboard.press("ArrowDown")
    await expect(old).toHaveAttribute("aria-selected", "true", { timeout: 500 })
  }).toPass()
  await page.keyboard.press("Enter")
  const menu = page.getByRole("dialog", { name: "Banda menu" })
  await expect(menu.getByRole("combobox", { name: "Search" })).toHaveValue(
    "/nonexistent/"
  )
  await page.keyboard.press("Escape")
  await expect(menu).toBeHidden()

  // Remove… asks first, as the settings do, though with its folder gone
  // the agents module counts no Threads; Remove Project removes it.
  await old.hover()
  await old.getByText("Remove…", { exact: true }).click()
  const ask = page.getByRole("dialog", {
    name: 'Remove Project "old" and delete its Tasks?',
  })
  await expect(ask).toContainText("/nonexistent/banda-old")
  await ask.getByRole("button", { name: "Remove Project" }).click()
  await expect(ask).toBeHidden()
  await expect(old).toHaveCount(0)
  expect(window.banda("call", "projects.list")).not.toContain("banda-old")
})
