/**
 * The machines in the new window's sidebar (#4299; #2742, row 48): with
 * another machine, the foot has the old window's dot on its left, apart
 * from its buttons, and its popover lists the machines and opens their
 * settings. Its pictures are `next-machines-*.png`, in the dark and the
 * light.
 */
import { writeFileSync } from "node:fs"
import { join } from "node:path"
import { expect, test } from "@playwright/test"
import { type Arc, newArc, withArc } from "./arc"
import { GLASS, sidebarOf, wallpaper, type Window } from "./window"

let window: Window | undefined
let arc: Arc | undefined
let stopArc: (() => Promise<void>) | undefined

test.afterEach(async () => {
  await window?.close()
  await stopArc?.()
  arc?.close()
  window = arc = stopArc = undefined
})

/** The window's pictures, in the light and the dark. */
async function shoot({ page, dir }: Window, name: string) {
  wallpaper(dir)
  for (const mode of ["light", "dark"] as const) {
    writeFileSync(
      join(dir, "config/look.toml"),
      `mode = "${mode}"\n${GLASS}[motion]\noff = true\n`
    )
    const html = expect(page.locator("html"))
    await (mode === "dark" ? html : html.not).toHaveClass(/\bdark\b/)
    await page.waitForTimeout(250)
    await page.screenshot({
      path: `test-results/next-machines-${name}-${mode}.png`,
    })
  }
}

test("in the new window, with another machine, the sidebar's foot has the machines' dot on its left: it names both, lists them, and Machines… opens their settings (#4299)", async () => {
  test.setTimeout(240_000)
  arc = newArc()
  stopArc = await arc.start()
  window = await withArc(arc, {
    old: true,
    files: { "config/machine.toml": 'name = "mac"\nicon = "laptop"\n' },
  })
  const { app, page } = window
  const sidebar = sidebarOf(page)
  await expect(sidebar).toBeVisible()
  window.banda("act", "window.next")
  await app.evaluate(({ BrowserWindow }) =>
    BrowserWindow.getAllWindows()[0]?.setContentSize(1440, 900)
  )
  await page.setViewportSize({ width: 1440, height: 900 })
  const machines = sidebar.getByRole("button", { name: /^Machines: / })
  await expect(machines).toHaveAccessibleName(
    "Machines: mac, this; arc, live",
    { timeout: 60_000 }
  )
  // On the left of the foot; its buttons stay on the right.
  const settings = sidebar.getByRole("button", { name: "Settings" })
  const dot = (await machines.boundingBox())!
  const gear = (await settings.boundingBox())!
  const aside = (await sidebar.boundingBox())!
  expect(dot.x).toBeLessThan(aside.x + aside.width / 3)
  expect(gear.x).toBeGreaterThan(aside.x + aside.width / 2)
  expect(Math.abs(dot.y - gear.y)).toBeLessThan(gear.height)

  // A click lists them: mac, this machine; arc, live.
  await machines.click()
  const popover = page.getByRole("dialog", { name: "Machines" })
  await expect(popover.getByRole("group")).toHaveCount(2)
  // It opens from the dot, its left edge at the dot's, in the window.
  const list = (await popover.boundingBox())!
  expect(list.x).toBeGreaterThanOrEqual(0)
  expect(Math.abs(list.x - dot.x)).toBeLessThan(dot.width)
  await expect(
    popover
      .getByRole("group", { name: "arc", exact: true })
      .locator("[data-machine-words]")
  ).toHaveText("live")
  await shoot(window, "popover")

  // Machines… opens Settings at Machines, arc's row among them.
  await popover.getByRole("button", { name: "Machines…" }).click()
  await expect(popover).toHaveCount(0)
  await expect(
    page
      .getByRole("region", { name: "Settings", exact: true })
      .locator('[data-key="arc"]')
  ).toBeVisible()
})
