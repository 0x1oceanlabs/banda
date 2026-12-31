/**
 * The machines in the new window's sidebar (#4299; #2742, row 48): with
 * another machine, the foot has the old window's dot on its left, apart
 * from its buttons, and its popover lists the machines and opens their
 * settings. Its pictures are `next-machines-*.png`, in the dark and the
 * light.
 */
import { readFileSync, renameSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { expect, test } from "@playwright/test"
import { type Arc, newArc, put, withArc } from "./arc"
import {
  addWork,
  bandaMenu,
  draftTask,
  GLASS,
  git,
  leaveSidebar,
  lineOf,
  send,
  sidebarOf,
  sized,
  startsIn,
  wallpaper,
  type Window,
} from "./window"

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
    files: { "config/machine.toml": 'name = "mac"\nicon = "laptop"\n' },
  })
  const { page } = window
  const sidebar = sidebarOf(page)
  await expect(sidebar).toBeVisible()
  await sized(window, 1440)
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

test("a machine is looked into from the Banda menu: what is known of it, this one kept awake there, and its settings (ADR 0233)", async () => {
  test.setTimeout(240_000)
  arc = newArc()
  stopArc = await arc.start()
  window = await withArc(arc, {
    files: { "config/machine.toml": 'name = "mac"\nicon = "laptop"\n' },
  })
  const { page } = window
  await sized(window, 1440)
  await expect(
    sidebarOf(page).getByRole("button", { name: /^Machines: / })
  ).toHaveAccessibleName("Machines: mac, this; arc, live", { timeout: 60_000 })

  // A Task in front: over an unsent New, Settings shut at once (#4575).
  const work = join(arc.code.here, "Work")
  put(work, { "README.md": "sample" })
  window.banda("project", "add", work)
  await send(window, "hello")
  await lineOf(page, "hello").click()

  const menu = await bandaMenu(page)
  const options = menu.getByRole("option")
  const search = menu.getByRole("combobox", { name: "Search" })
  const atWork = menu.locator("dl > div", { hasText: "Tasks at work" })
  const into = async (name: string) => {
    await search.fill(name)
    await options.filter({ hasText: new RegExp(`^${name}.*Machine$`) }).click()
    await expect(options.last()).toHaveText(`Settings of ${name}`)
    await expect(atWork.locator("dd")).toHaveText("0")
  }

  // This machine has the switch; the other is kept awake on it alone.
  await into("mac")
  const awake = menu.getByRole("option", { name: "Keep mac awake" })
  await expect(awake).toBeVisible()
  await search.fill("settings")
  await expect(options).toHaveText(["Settings of mac"])
  await search.fill("")
  await shoot(window, "inside")
  await page.keyboard.press("Backspace")
  await into("arc")
  await expect(awake).toHaveCount(0)

  await options.last().click()
  await expect(menu).toHaveCount(0)
  await expect(
    page
      .getByRole("region", { name: "Settings", exact: true })
      .locator('[data-key="arc"]')
      .getByRole("button", { expanded: true })
  ).toBeVisible()
})

test("a shared Project follows a changed origin on another machine and its menu picks that machine's Task (#5022)", async () => {
  test.setTimeout(240_000)
  arc = newArc()
  stopArc = await arc.start()
  const remote = join(arc.code.arc, "BandaRemote")
  const disk = arc.disk(remote)
  put(disk, { "README.md": "sample" })
  git(disk, "init", "-q", "-b", "main")
  git(disk, "remote", "add", "origin", "git@github.com:Ocean/Banda.git")
  const project = JSON.parse(arc.banda("project", "add", remote)).ok.id
  arc.send(project, "Remote wait")
  window = await withArc(arc)
  const { page } = window
  await sized(window, 1440)
  await leaveSidebar(page)
  const local = join(arc.code.here, "Work")
  put(local, { "README.md": "sample" })
  git(local, "init", "-q", "-b", "main")
  git(local, "remote", "add", "origin", "https://github.com/ocean/banda.git")
  window.banda("project", "add", local)
  await send(window, "Local done")

  const sidebar = sidebarOf(page)
  const heads = sidebar.locator('[data-group^="source:"]')
  const task = lineOf(page, "Remote wait")
  await expect(task).toBeVisible({ timeout: 60_000 })
  await expect(lineOf(page, "Local done")).toBeVisible()
  await expect(heads).toHaveCount(1)
  await expect(heads).toHaveAttribute("title", /Work[\s\S]*BandaRemote/)
  await heads.click()
  await sidebar.getByRole("button", { name: "Work menu" }).click()
  await page.getByRole("menuitem", { name: /BandaRemote/ }).hover()
  await page.getByRole("menuitem", { name: "Show first Task" }).click()
  await expect(task).toHaveAttribute("aria-selected", "true")
  const list = sidebar.getByRole("listbox")
  await expect(list).toBeFocused()
  await expect(list).toHaveAttribute("data-keyed", "")

  // No rename or other change to either Project. The same open window
  // must see the split and the reunion, keeping the fold of the group.
  await heads.click()
  await leaveSidebar(page)
  const other = "git@github.com:Ocean/Other.git"
  if (process.platform === "linux") {
    // inotify follows the old directory across a rename. After a swap
    // the next set-url must reach the new directory's watcher too.
    const spare = join(disk, "spare")
    put(spare, { "README.md": "another" })
    git(spare, "init", "-q", "-b", "main")
    git(spare, "remote", "add", "origin", other)
    renameSync(join(disk, ".git"), join(disk, "old-metadata"))
    renameSync(join(spare, ".git"), join(disk, ".git"))
  } else git(disk, "remote", "set-url", "origin", other)
  await expect(heads).toHaveCount(2)
  git(disk, "remote", "set-url", "origin", "git@github.com:OCEAN/BANDA.git")
  await expect(heads).toHaveCount(1)
  await expect(heads).toHaveAttribute("aria-expanded", "false")
  await sidebar.locator('button[title="Working"]').click()
  await expect(task).toHaveAttribute("aria-selected", "true")
  await expect(list).toBeFocused()
  await expect(list).toHaveAttribute("data-keyed", "")
})

test("a mode picked in New goes along to a machine with another Agent, never to a freer one, and Send waits till its accounts are read (#5903)", async () => {
  test.setTimeout(240_000)
  arc = newArc()
  const harnesses = join(arc.dir, "config/harnesses.toml")
  const theirs = readFileSync(harnesses, "utf8")
  writeFileSync(
    harnesses,
    theirs.replace('"fake"', '"other"').replace('"Fake AI"', '"Other AI"')
  )
  stopArc = await arc.start()
  window = await withArc(arc)
  const { page } = window
  await sized(window, 1440)
  await addWork(window)
  // Each Agent says its modes with its first turn.
  await send(window, "hello")
  await draftTask(window)
  const draft = page.locator("[data-draft]")
  const mode = draft.getByRole("button", { name: /^Mode: / })
  await mode.click()
  await page.getByRole("menuitemradio", { name: /^Accept edits/ }).click()
  await expect(mode).toHaveAccessibleName("Mode: Accept edits")
  await startsIn(draft, { name: "No Project" })
  await startsIn(draft, { on: "arc" })
  // Sent at once, it starts there by Banda's word for that mode.
  const box = draft.getByRole("textbox", { name: /^Message to / })
  await box.fill("which settings")
  await box.press("Enter")
  await expect(
    page.locator("[data-next-card]").getByText(/^Mode acceptEdits, model /)
  ).toBeVisible()

  // Its Agent said its own modes by now: the one of that shield shows.
  await draftTask(window)
  await mode.click()
  await page.getByRole("menuitemradio", { name: /^Accept edits/ }).click()
  await startsIn(draft, { name: "No Project" })
  await startsIn(draft, { on: "arc" })
  await expect(
    draft.getByRole("textbox", { name: "Message to Other AI" })
  ).toBeVisible()
  await expect(mode).toHaveAccessibleName("Mode: Accept edits")
  await shoot(window, "mode")
})
