/**
 * The new window's sidebar (ADR 0188, #2742): its list in sections, as the
 * Person uses it. Its pictures are `next-sidebar-*.png`, in the dark and
 * the light.
 */
import { expect, type Locator, type Page, test } from "@playwright/test"
import { writeFileSync } from "node:fs"
import { join } from "node:path"
import {
  call,
  firstThread,
  GLASS,
  leaveSidebar,
  placeOf,
  send,
  sidebarOf,
  startWindow,
  threadNamed,
  wallpaper,
  type Window,
} from "./window"

let window: Window
test.afterEach(async () => window?.close())

/** The card of the Task named `title` in `scope`. */
const cardOf = (scope: Page | Locator, title: string) =>
  scope.getByRole("option", { name: new RegExp(`^${title},`) })

/** The sidebar's picture, `next-sidebar-<name>-<mode>.png`. */
async function shoot(name: string) {
  const { page, dir } = window
  wallpaper(dir)
  for (const mode of ["light", "dark"] as const) {
    writeFileSync(
      join(dir, "config/look.toml"),
      `mode = "${mode}"\n${GLASS}[motion]\noff = true\n`
    )
    const dark = expect(page.locator("html"))
    await (mode === "dark" ? dark : dark.not).toHaveClass(/\bdark\b/)
    // The desk's picture paints a frame after the look comes.
    await page.waitForTimeout(250)
    await page.screenshot({
      path: `test-results/next-sidebar-${name}-${mode}.png`,
    })
  }
}

test("a Task pinned from its menu stands in Pinned, above Your turn and in no other section, even while it calls, until it is unpinned (#3773)", async () => {
  window = await startWindow()
  const { page } = window
  await firstThread(page)
  for (const text of ["read one", "read two", "wait one", "sleep one"])
    await send(window, text)
  const thread = (title: string) => threadNamed(window, title)!.id
  call(window, "agents.read", { thread: thread("read two") })
  call(window, "agents.later", { thread: thread("sleep one"), after: "2h" })
  window.banda("act", "window.next")
  const sidebar = sidebarOf(page)
  const pinned = placeOf(sidebar, "Pinned")
  const turn = placeOf(sidebar, "Your turn")
  await expect(cardOf(turn, "read one")).toBeVisible()
  await expect(pinned).toHaveCount(0)

  const choose = async (title: string, row: "Pin" | "Unpin") => {
    await cardOf(sidebar, title).click({ button: "right" })
    await page.getByRole("menuitem", { name: row, exact: true }).click()
    // The list holds still under the pointer: it leaves.
    await leaveSidebar(page)
  }
  await choose("wait one", "Pin")
  await expect(cardOf(pinned, "wait one")).toBeVisible()
  await choose("read one", "Pin")
  await expect(cardOf(pinned, "read one")).toBeVisible()
  // Each once, the first pinned first, and no number at the head.
  await expect(cardOf(sidebar, "read one")).toHaveCount(1)
  await expect(pinned.first()).toHaveText("Pinned")
  await expect
    .poll(async () => {
      const [first, second, head] = await Promise.all(
        [
          cardOf(sidebar, "wait one"),
          cardOf(sidebar, "read one"),
          placeOf(sidebar, "Open").first(),
        ].map((at) => at.boundingBox())
      )
      return first!.y < second!.y && second!.y < head!.y
    })
    .toBe(true)
  await shoot("pinned")

  await choose("read one", "Unpin")
  await expect(cardOf(turn, "read one")).toBeVisible()
  await expect(cardOf(pinned, "read one")).toHaveCount(0)
  await expect(cardOf(pinned, "wait one")).toBeVisible()
})
