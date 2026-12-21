import { expect, type Locator, type Page, test } from "@playwright/test"
import { atDoor, cardTask, send, startWindow, type Window } from "./window"

// A Pane in a window of its own, in the window and in a browser at a
// door, where that window is a tab the page opens (#4610): the same
// header button and the same Alt+W back.

let window: Window
test.afterEach(async () => window?.close())

/** A terminal beside the Agent in its Task's `card`, by its menu. */
async function besideTerminal(page: Page, card: Locator) {
  const item = page.getByRole("menuitem", { name: "Terminal", exact: true })
  await expect(async () => {
    if (!(await item.isVisible()))
      await card
        .getByRole("button", { name: "Open beside the Agent" })
        .click({ timeout: 2000 })
    await item.click({ timeout: 2000 })
  }).toPass()
}

test("a Pane goes to a window of its own, a browser's tab, comes back by the card's Back here, and Alt+W there closes it", async () => {
  window = await startWindow()
  const { page } = window
  const door = test.info().project.metadata.door === true
  const own = door ? "tab" : "window"
  const { card } = await cardTask(window)
  await besideTerminal(page, card)
  const sh = card.getByRole("tab", { name: "sh" })
  await expect(sh).toBeVisible()
  const away = card.getByText(`In its own ${own}`)

  /** The terminal in a window of its own, by its header's button, on the
   * Person's click; that window. */
  const popOut = async () => {
    const opening: Promise<Page> = door
      ? page.context().waitForEvent("page")
      : window.app.waitForEvent("window")
    await sh.click()
    await card.getByRole("button", { name: `In a ${own} of its own` }).click()
    const popped = await opening
    await popped.waitForLoadState()
    const there = popped.getByRole("region", { name: "Terminal screen" })
    await expect(there).toHaveAttribute("data-state", "running")
    await expect(away.first()).toBeVisible()
    return { popped, there }
  }

  // Out, with no sidebar there, and back by the card's way back: its
  // window closes.
  const first = await popOut()
  // Its pictures, the window's card and the Pane's own, as they read.
  await page.screenshot({ path: `test-results/pane-tab-${own}.png` })
  await first.popped.screenshot({
    path: `test-results/pane-tab-${own}-own.png`,
  })
  await expect(
    first.popped.getByRole("complementary", { name: "Sidebar" })
  ).toHaveCount(0)
  const gone = first.popped.waitForEvent("close")
  await card.getByRole("button", { name: "Back here" }).click()
  await gone
  await expect(away).toHaveCount(0)
  await expect(
    card.getByRole("region", { name: "Terminal screen" })
  ).toBeVisible()

  // Out again, Alt+W there closes the Pane, and its window with it.
  const second = await popOut()
  const closed = second.popped.waitForEvent("close")
  await second.there.click()
  await second.popped.keyboard.press("Alt+KeyW").catch(() => undefined)
  await closed
  await expect(sh).toHaveCount(0)
})

test("at a door a Task's menu opens it in a new tab, readied on the click before it stands, and a tab the browser blocks leaves it here and says so", async () => {
  test.skip(
    test.info().project.metadata.door !== true,
    "a browser's tabs: the desktop opens windows, as above"
  )
  window = await startWindow()
  const { page } = window
  await cardTask(window)
  await send(window, "Write the docs")
  await page.setViewportSize({ width: 1440, height: 900 })
  const sidebar = page.getByRole("complementary", { name: "Sidebar" })
  const row = (name: RegExp) => sidebar.getByRole("option", { name })
  const menu = page.getByRole("menu", { name: "Task menu" })

  // The Task the card does not show yet: its tab opens on the click, and
  // takes its Pane once the pick has drawn it.
  await row(/^hello,/).click({ button: "right" })
  await expect(menu.getByRole("menuitem", { name: "Open beside" })).toHaveCount(
    0
  )
  await page.screenshot({ path: "test-results/pane-tab-menu.png" })
  const opening = page.context().waitForEvent("page")
  await menu.getByRole("menuitem", { name: "Open in a new tab" }).click()
  const hello = await opening
  await expect(hello.getByText("You said: hello")).toBeVisible()

  // Blocked, the Task stays in the card and a toast says why.
  await page.evaluate(() => {
    globalThis.open = () => null
  })
  await row(/^Write the docs,/).click({ button: "right" })
  await menu.getByRole("menuitem", { name: "Open in a new tab" }).click()
  await expect(page.getByText("Your browser blocked the new tab")).toBeVisible()
  const card = page.locator("[data-next-card]")
  await expect(card.getByText("You said: Write the docs")).toBeVisible()
  // No tab more than the main one and hello's.
  expect(page.context().pages()).toHaveLength(2)
  await page.screenshot({ path: "test-results/pane-tab-blocked.png" })
})

test("at a door a Pane's tab whose window closed asks it nothing, says so, and becomes a window of its own (#4624)", async () => {
  test.skip(!atDoor(), "a browser's tabs: the desktop's main keeps its windows")
  window = await startWindow()
  const { page } = window
  const { card } = await cardTask(window)
  await besideTerminal(page, card)
  await card.getByRole("tab", { name: "sh" }).click()
  const opening = page.context().waitForEvent("page")
  await card.getByRole("button", { name: "In a tab of its own" }).click()
  const popped = await opening
  const screen = popped.getByRole("region", { name: "Terminal screen" })
  await expect(screen).toHaveAttribute("data-state", "running")
  await screen.click()
  // The path on the first row, then the prompt.
  await popped.keyboard.type(
    "printf 'Notes\\n' > notes.txt; clear; printf './notes.txt\\n'"
  )
  await popped.keyboard.press("Enter")

  await page.close()
  // Until the path is on the screen there is no link under the click, and
  // the menu offers copy and paste alone (#4732): it closes, and is asked
  // again.
  const canvas = screen.locator("canvas").first()
  const menu = popped.getByRole("menu", { name: "Terminal" })
  const open = menu.getByRole("menuitem", { name: "Open in Banda" })
  await expect(async () => {
    if (await menu.isVisible()) await popped.keyboard.press("Escape")
    await canvas.click({ button: "right", position: { x: 24, y: 8 } })
    await expect(open).toBeVisible({ timeout: 1000 })
  }).toPass()
  await open.click()
  await expect(popped.getByText("Banda's window has closed")).toBeVisible()
  await popped.screenshot({ path: "test-results/pane-tab-left.png" })
  await popped.getByRole("button", { name: "Open Banda here" }).click()
  await expect(
    popped.getByRole("complementary", { name: "Sidebar" })
  ).toBeVisible()
})
