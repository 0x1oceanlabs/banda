import { mkdirSync } from "node:fs"
import { join } from "node:path"
import { expect, test } from "@playwright/test"
import { firstThread, pictures, startWindow, type Window } from "./window"

let window: Window

test.afterEach(async () => {
  await window?.close()
})

test("the bar's Mark calls for a Project to trust in the new window, and no more once it is trusted (#3898)", async () => {
  window = await startWindow()
  const { page, dir } = window
  await firstThread(page)
  window.banda("act", "window.next")
  await expect(page.locator("[data-next-card]")).toBeVisible()
  const logo = page.getByRole("banner").locator("[data-logo]")
  await expect(logo).toHaveAccessibleName("Banda")

  const folder = join(dir, "work", "lab")
  mkdirSync(folder, { recursive: true })
  const project = JSON.parse(window.banda("project", "add", folder)).ok
    .id as string
  const trusts = (trusted: boolean) =>
    window.banda(
      "call",
      "projects.trust",
      "--params",
      JSON.stringify({ project, trusted })
    )
  trusts(false)
  await expect(logo).toHaveAccessibleName("Banda: Asks you")
  await pictures(window, "mark-project")
  trusts(true)
  await expect(logo).toHaveAccessibleName("Banda")
})
