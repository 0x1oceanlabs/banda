import { mkdirSync } from "node:fs"
import { join } from "node:path"
import { expect, test } from "@playwright/test"
import { firstThread, pictures, startWindow, type Window } from "./window"

let window: Window

test.afterEach(async () => {
  await window?.close()
})

/** A Project whose folder is gone, as its manifest says it. */
const MISSING = "01a192e5-5e2b-76a7-931a-79a494cb1801"
const manifest = {
  id: MISSING,
  name: "old",
  folder: "/nonexistent/banda-old",
  author: { kind: "person", id: "01a192e5-416d-7657-825a-a16f9f43fba6" },
  command: "01a192e5-5e28-794a-b76c-76ef600978a9",
  created_at: 1,
}

test("the bar's Mark calls for a Project whose folder is missing in the new window, and no more once it is removed; one not trusted calls no one, as its Tasks say it (#3898, #4008)", async () => {
  window = await startWindow({
    old: true,
    files: {
      [`data/projects/${MISSING}/project.json`]: JSON.stringify(manifest),
    },
  })
  const { page, dir } = window
  await firstThread(page)
  window.banda("act", "window.next")
  await expect(page.locator("[data-next-card]")).toBeVisible()
  const logo = page.getByRole("banner").locator("[data-logo]")
  await expect(logo).toHaveAccessibleName("Banda: Failed")
  await pictures(window, "mark-project")
  window.banda(
    "call",
    "projects.remove",
    "--params",
    JSON.stringify({ project: MISSING })
  )
  await expect(logo).toHaveAccessibleName("Banda")

  const folder = join(dir, "work", "lab")
  mkdirSync(folder, { recursive: true })
  const project = JSON.parse(window.banda("project", "add", folder)).ok
    .id as string
  window.banda(
    "call",
    "projects.trust",
    "--params",
    JSON.stringify({ project, trusted: false })
  )
  // Its own Tasks say it over their composer: the Mark stays at rest.
  await page.waitForTimeout(500)
  await expect(logo).toHaveAccessibleName("Banda")
})
