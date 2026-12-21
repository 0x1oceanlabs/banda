/**
 * The sidebar's foot and the bar (ADR 0098, decisions 19–21). The sidebar
 * has no header: no Search and no ✎, as Roma amended decisions 17 and 19
 * on 2026-11-12; the Banda menu searches, and a Thread starts in the New
 * Thread Pane. The Flow left the header for the bar, after the
 * workspaces, as it arranges the desk, not the list (decision 20, S9b).
 * The foot keeps Settings and View, each tooltip with its key; the key
 * sheet, the theme and Add Project are the Banda menu's, which the bar's
 * key opens (decision 21, S9c); the logo shows and hides the sidebar.
 * Quiet is the Bar's bell's (#4436), no longer the foot's: on for 30
 * minutes, nothing calls, and both bells are crossed (S9d). Pictures for Roma, dark and light, with glass and
 * without, at 1440×900: `test-results/sidebar-s9b-*.png`,
 * `test-results/sidebar-s9c-*.png` and `test-results/sidebar-s9d-*.png`.
 */
import { readFileSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { expect, test } from "@playwright/test"
import {
  cardTask,
  countNotes,
  desktopOf,
  draftTask,
  firstThread,
  GLASS,
  newProject,
  placeOf,
  sendAndLeave,
  setInFront,
  sidebarOf,
  startWindow,
  wallpaper,
  type Window,
} from "./window"

let window: Window | undefined

test.afterEach(async () => {
  await window?.close()
  window = undefined
})

/** Still, so the pictures are of what stays. */
const STILL = "[motion]\noff = true\n"

/** The window at 1440×900, as Roma's pictures are. */
async function wide({ app, page }: Window) {
  await app.evaluate(({ BrowserWindow }) =>
    BrowserWindow.getAllWindows()[0]?.setContentSize(1440, 900)
  )
  await page.setViewportSize({ width: 1440, height: 900 })
}

/** Pictures of the window as it is, in the dark and the light, on glass
 * made of a wallpaper, as Banda's desk is by default (ADR 0100), and with
 * glass off: `sidebar-<name>-<mode>.png` and
 * `sidebar-<name>-<mode>-noglass.png`, the name led by its step,
 * `s9c-menu`. */
async function shots({ dir, page }: Window, name: string) {
  const html = page.locator("html")
  wallpaper(dir)
  for (const glass of [true, false])
    for (const mode of ["dark", "light"] as const) {
      const desk = glass ? GLASS : "[desk]\nglass = false\n"
      writeFileSync(
        join(dir, "config/look.toml"),
        `mode = "${mode}"\n${desk}${STILL}`
      )
      if (glass) await expect(html).toHaveAttribute("data-glass", "")
      else await expect(html).not.toHaveAttribute("data-glass")
      if (mode === "dark") await expect(html).toHaveClass(/dark/)
      else await expect(html).not.toHaveClass(/dark/)
      await page.screenshot({
        path: `test-results/sidebar-${name}-${mode}${glass ? "" : "-noglass"}.png`,
        animations: "disabled",
      })
    }
}

/** The old window, the one with a Flow, with a Thread of Work started, and
 * a draft of lab after it, on Fake AI and Other AI. */
async function withTwoProjects() {
  window = await startWindow({
    old: true,
    other: true,
    look: `mode = "dark"\n${STILL}`,
  })
  await wide(window)
  const { page } = window
  const { composer } = await firstThread(page)
  await composer.fill("hello")
  await composer.press("Enter")
  await expect(page.getByText("You said: hello")).toBeVisible()
  await newProject(page, "lab")
  return { window, page }
}

test("the Flow on the bar, and its menu: the one in force checked, its key beside the two it goes between", async () => {
  // Where it stands, its words, a pick and Alt+Shift+M are roma-day's
  // Flow test; this one takes the pictures.
  const { window, page } = await withTwoProjects()
  const flow = page.getByRole("banner").getByRole("button", { name: /^Flow: / })
  await expect(flow).toHaveAccessibleName("Flow: Row")
  // The pointer off the bar, for the picture of it at rest.
  await page.mouse.move(900, 450)
  await shots(window, "s9b-bar")

  await flow.click()
  const items = page
    .getByRole("menu", { name: "Flow" })
    .getByRole("menuitemradio")
  await expect(items).toHaveCount(3)
  await expect(items.nth(1)).toHaveAttribute("aria-checked", "true")
  const shortcut = '[data-slot="dropdown-menu-shortcut"]'
  await expect(items.nth(0).locator(shortcut)).toHaveCount(0)
  await expect(items.nth(1).locator(shortcut)).toHaveText("Alt+Shift+M")
  await expect(items.nth(2).locator(shortcut)).toHaveText("Alt+Shift+M")
  // In the row it offers Arrange by Project too (ADR 0102, decision 9).
  await expect(
    page.getByRole("menuitem", { name: "Arrange by Project" })
  ).toBeVisible()
  await shots(window, "s9b-menu")
})

test("the foot keeps the gear and the view; the bar's logo shows and hides the sidebar; the Banda menu's root holds the sidebar's toggle, the key sheet and the theme, and the theme writes look.toml", async () => {
  window = await startWindow({ look: `mode = "dark"\n${STILL}` })
  await wide(window)
  const { page } = window
  const sidebar = sidebarOf(page)
  await cardTask(window)
  const html = page.locator("html")
  const file = join(window.dir, "config/look.toml")

  // The foot: the gear and the view, no words; the gear's tooltip names
  // its key in force. The key sheet, the theme and Add Project left it.
  await expect(
    sidebar.getByRole("button", { name: "Settings" })
  ).toHaveAttribute("data-tip", "Settings (Alt+,)")
  await expect(
    sidebar.getByRole("button", { name: "View", exact: true })
  ).toBeVisible()
  for (const gone of ["Every action and its key", /^Theme/, "Add Project"])
    await expect(sidebar.getByRole("button", { name: gone })).toHaveCount(0)
  // The pointer off the sidebar, for the picture of its foot at rest.
  await page.mouse.move(900, 450)
  await shots(window, "s9c-foot")

  // The bar's logo shows and hides the sidebar, as its key does
  // (decision 21, as amended); its tooltip names that key in force.
  const logo = page
    .getByRole("banner")
    .getByRole("button", { name: /^Banda(:|$)/ })
  await expect(logo).toHaveAttribute("data-tip", /^Sidebar \(Alt\+A\)/)
  await logo.click()
  await expect(sidebar).toBeHidden()
  await logo.click()
  await expect(sidebar).toBeVisible()
  // The Banda menu, by its key.
  const openMenu = () => page.keyboard.press("Alt+Space")
  await openMenu()
  const banda = page.getByRole("dialog", { name: "Banda menu" })
  const actions = banda.getByRole("group", { name: "Actions" })
  await expect(
    actions.getByRole("option", { name: /^Show or hide the sidebar/ })
  ).toBeVisible()
  await expect(
    actions.getByRole("option", { name: /^Every action and its key/ })
  ).toBeVisible()
  await expect(actions.getByRole("option", { name: /^Theme/ })).toBeVisible()
  // The key left the sidebar shown. The menu is modal, so the page
  // behind it is hidden from the accessibility tree: the sidebar is
  // found by its element, not its role.
  await expect(page.locator('aside[aria-label="Sidebar"]')).toBeVisible()
  await shots(window, "s9c-menu")

  // The key sheet's row opens the menu at its Actions, as Alt+K does.
  await actions
    .getByRole("option", { name: /^Every action and its key/ })
    .click()
  await expect(banda.getByRole("group", { name: "Banda" })).toBeVisible()
  await page.keyboard.press("Escape")
  await expect(banda).toBeHidden()

  // The toggle's row hides the sidebar, and Alt+A shows it again.
  await openMenu()
  await actions
    .getByRole("option", { name: /^Show or hide the sidebar/ })
    .click()
  await expect(banda).toBeHidden()
  await expect(sidebar).toBeHidden()
  await page.keyboard.press("Alt+A")
  await expect(sidebar).toBeVisible()

  // The theme: Light, Dark and As the system, the one in force ticked by
  // look.toml, then Themes…; Dark writes look.toml, and the window darkens.
  await expect(html).not.toHaveClass(/dark/)
  await openMenu()
  await actions.getByRole("option", { name: /^Theme/ }).click()
  await expect(banda.getByRole("option")).toHaveText([
    /^Light/,
    /^Dark/,
    /^As the system/,
    /^Themes…\s*Banda/,
  ])
  await shots(window, "s9c-theme")
  await banda.getByRole("option", { name: /^Dark/ }).click()
  await expect(banda).toBeHidden()
  await expect(html).toHaveClass(/dark/)
  await expect
    .poll(() => readFileSync(file, "utf8"))
    .toMatch(/^mode = "dark"$/m)

  // Themes…: this device's first, the default, which a look.toml with no
  // theme takes; then Banda's own pairs, by the names the menu gives them
  // (ADR 0100, decision 2). A pick writes look.toml's theme.
  const themes = async () => {
    await openMenu()
    await actions.getByRole("option", { name: /^Theme/ }).click()
    await banda.getByRole("option", { name: /^Themes…/ }).click()
  }
  await themes()
  const options = banda.getByRole("option")
  await expect(options.nth(0)).toHaveText(
    /^This device's\s*the default, Banda here/
  )
  await expect(options.nth(1)).toHaveText(/^Banda\s*light and dark/)
  await expect(options.nth(2)).toHaveText(/^Banda macOS/)
  await shots(window, "s9c-themes")
  await banda.getByRole("option", { name: /^Banda macOS/ }).click()
  await expect(banda).toBeHidden()
  await expect
    .poll(() => readFileSync(file, "utf8"))
    .toMatch(/^theme = "macos"$/m)

  // And back to this device's.
  await themes()
  await banda.getByRole("option", { name: /^This device's/ }).click()
  await expect(banda).toBeHidden()
  await expect
    .poll(() => readFileSync(file, "utf8"))
    .toMatch(/^theme = "platform"$/m)
})

// ADR 0098, decision 21, as amended (#4436); ADR 0099, decision 7 (S9d):
// Quiet. The Bar's bell turns it on for 30 minutes: a Thread that finishes
// out of sight makes no sound and no toast, nor, the window behind, a
// notice on the desktop, and still lands in Your turn. The bell and the
// logo's small one are crossed. Turned off, nothing is played back.
test("with Quiet on for 30 minutes, a finished Thread makes no sound, no toast and no notice, and still lands in Your turn; both bells are crossed", async () => {
  window = await startWindow({ look: `mode = "dark"\n${STILL}` })
  await wide(window)
  const { app, page, banda } = window
  const html = page.locator("html")
  const sidebar = sidebarOf(page)
  const logo = page
    .getByRole("banner")
    .getByRole("button", { name: /^Banda(:|$)/ })
  const { composer } = await draftTask(window)
  const notes = await countNotes(page)

  // The bell, uncrossed, on the Bar; none in the foot.
  const bell = page
    .getByRole("banner")
    .getByRole("button", { name: /^(Notifications|Quiet)/ })
  await expect(bell).toHaveAccessibleName("Notifications")
  await expect(
    sidebar.getByRole("button", { name: /^(Notifications|Quiet)/ })
  ).toHaveCount(0)
  await expect(bell.locator("svg").first()).toHaveCSS("opacity", "1")
  await expect(bell.locator("svg").last()).toHaveCSS("opacity", "0")
  await expect(logo.locator("[data-quiet]")).toHaveCount(0)

  // Its card, Quiet in the prototype's words, its key beside its switch.
  await bell.click()
  const bellCard = page.getByRole("dialog", { name: "Notifications" })
  const popover = bellCard.getByRole("region", { name: "Quiet" })
  await expect(popover).toContainText(
    "No sounds, no notifications, marks do not call. The inbox still fills."
  )
  await expect(popover).toContainText("Alt+Q")
  await expect(popover.getByRole("button")).toHaveText([
    "30 minutes",
    "1 hour",
    /^Until (tomorrow )?9:00$/,
  ])
  await shots(window, "s9d-popover")

  // On for 30 minutes: both bells crossed, the page says so.
  const picked = Date.now()
  await popover.getByRole("button", { name: "30 minutes" }).click()
  await expect(bell).toHaveAttribute("data-quiet", "")
  await expect(popover.getByRole("switch")).toHaveAttribute(
    "aria-checked",
    "true"
  )
  await page.keyboard.press("Escape")
  await expect(bellCard).toBeHidden()
  // Past midnight in half an hour, the time has its day: "Sat 0:01".
  await expect(bell).toHaveAccessibleName(/^Quiet until (\w{3} )?\d{1,2}:\d\d$/)
  await expect(bell.locator("svg").first()).toHaveCSS("opacity", "0")
  await expect(bell.locator("svg").last()).toHaveCSS("opacity", "1")
  await expect(html).toHaveAttribute("data-quiet", "")
  await expect(logo).toHaveAccessibleName(/^Banda: (.+, )?Quiet on$/)
  await expect(logo.locator("svg[data-quiet]")).toBeVisible()
  // The engine keeps it, the Person's on every machine (ADR 0181).
  const quieted = () =>
    JSON.parse(banda("call", "network.quieted", "--count", "1")) as {
      quiet: { until: number | null } | null
    }
  // The bell draws it ahead of the engine's answer: wait for the answer.
  await expect.poll(() => typeof quieted().quiet?.until).toBe("number")
  const until = Number(quieted().quiet?.until)
  expect(until - picked).toBeGreaterThan(29 * 60_000)
  expect(until - picked).toBeLessThan(31 * 60_000)

  // A Thread that ends while the Person is in another: no sound, no
  // toast, and it lands in Your turn all the same. The pointer leaves the
  // sidebar, which holds its list still under it.
  await page.mouse.move(900, 450)
  await sendAndLeave(page, composer, "slow hello")
  const card = sidebar.getByRole("option", { name: /slow hello/ })
  await expect(card.getByRole("img", { name: "Done" })).toBeVisible()
  await expect(placeOf(sidebar, "Your turn")).toHaveText([
    /^Your turn/,
    /slow hello/,
  ])
  await page.waitForTimeout(500)
  expect(await notes()).toBe(0)
  const toasts = page
    .getByRole("region", { name: "Notifications" })
    .getByRole("listitem")
  await expect(toasts).toHaveCount(0)

  // One that ends with the window behind: no notice on the desktop.
  const draft = page.getByRole("region", { name: "New Task" })
  const again = draft.getByRole("textbox", { name: /^Message to/ })
  await again.fill("slow again")
  await again.press("Enter")
  await expect(draft).toBeHidden()
  await setInFront(page, false)
  await expect(
    sidebar
      .getByRole("option", { name: /slow again/ })
      .getByRole("img", { name: "Done" })
  ).toBeVisible()
  await page.waitForTimeout(500)
  expect((await desktopOf(app)).shown).toEqual([])
  expect(await notes()).toBe(0)
  await setInFront(page, true)

  // The foot and the logo while Quiet, the pointer off the sidebar.
  await page.mouse.move(900, 450)
  await shots(window, "s9d-quiet")

  // Turned off, both bells are whole again, and nothing is played back.
  await bell.click()
  await popover.getByRole("switch", { name: "Quiet" }).click()
  await page.keyboard.press("Escape")
  await expect(bell).toHaveAccessibleName("Notifications")
  await expect(bell).not.toHaveAttribute("data-quiet")
  await expect(html).not.toHaveAttribute("data-quiet")
  await expect(logo.locator("[data-quiet]")).toHaveCount(0)
  await expect(logo).not.toHaveAccessibleName(/Quiet/)
  await page.waitForTimeout(500)
  expect(await notes()).toBe(0)
  await expect(toasts).toHaveCount(0)
  expect((await desktopOf(app)).shown).toEqual([])
  // Off is a time long past.
  await expect.poll(() => quieted().quiet?.until).toBe(0)

  // Alt+Q turns it on until turned off, and off.
  await page.keyboard.press("Alt+KeyQ")
  await expect(bell).toHaveAccessibleName("Quiet on")
  await expect(logo.locator("svg[data-quiet]")).toBeVisible()
  await page.keyboard.press("Alt+KeyQ")
  await expect(bell).toHaveAccessibleName("Notifications")
})
