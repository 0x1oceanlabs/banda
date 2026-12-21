/** The card is the only Window. Old device settings do not change the
 * arrangement the engine keeps (ADR 0188, decision 6). */
import { expect, test } from "@playwright/test"
import {
  cardTask,
  cardTab,
  nextCard,
  pictures,
  startWindow,
  type Window,
} from "./window"

let window: Window | undefined
test.afterEach(async () => {
  await window?.close()
  window = undefined
})

/** Closes the app alone: its folder stays, as the Person's does. Its start
 * went well, as the test says: closed within seconds of being drawn it
 * counts as one that broke, and after two Banda offers to open without the
 * workspaces in place of either window (ADR 0039). */
async function leave({ app, page }: Window): Promise<void> {
  await page.evaluate(() => localStorage.removeItem("banda.starts"))
  await app.close()
}

test("the card restores a Task with its tabs even when this device had chosen the old window (#5010)", async () => {
  window = await startWindow()
  const { page, dir } = window
  await expect(page.locator("[data-next-side]")).toBeVisible()
  const { card } = await cardTask(window)
  await page.keyboard.press("Alt+KeyE")
  await expect(cardTab(page, "Work")).toBeVisible()
  await expect(card.getByText("You said: hello")).toBeVisible()
  await pictures(window, "next-default")
  const panes = () =>
    JSON.parse(window!.banda("call", "workspaces.list")).ok.workspaces.flatMap(
      (w: { columns: { panes: { id: string }[] }[] }) =>
        w.columns.flatMap((c) => c.panes.map((p) => p.id))
    )
  await expect.poll(panes).toHaveLength(2)
  const kept = panes()
  await page.evaluate(() => localStorage.setItem("banda.window", "old"))
  await leave(window)
  window = await startWindow({ dir })
  await expect(nextCard(window.page).getByText("You said: hello")).toBeVisible()
  await expect(cardTab(window.page, "Work")).toBeVisible()
  expect(panes()).toEqual(kept)
  await window.page.keyboard.press("Alt+Comma")
  const settings = window.page.getByRole("region", {
    name: "Settings",
    exact: true,
  })
  await expect(settings).toBeVisible()
  await expect(
    settings.getByRole("switch", { name: "The new window" })
  ).toHaveCount(0)
  await pictures(window, "next-default-settings")
})
