import { mkdirSync } from "node:fs"
import { join } from "node:path"
import { expect, type Page, test } from "@playwright/test"
import { doorOf, firstThread, startWindow, type Window } from "./window"

let window: Window

test.afterEach(async () => {
  await window?.close()
})

/** A phone: a browser 390 wide at the window's machine's door, with no
 * desktop behind it, paired as the Person allows it. */
async function phoneAt({ app, page, banda }: Window): Promise<Page> {
  const { url } = await page.evaluate(() =>
    (
      globalThis as unknown as {
        banda: { engine: () => Promise<{ url: string }> }
      }
    ).banda.engine()
  )
  const door = doorOf(url, { old: true })
  const [tab] = await Promise.all([
    app.waitForEvent("window"),
    app.evaluate(({ BrowserWindow }, door) => {
      const phone = new BrowserWindow({
        show: false,
        width: 390,
        height: 844,
        useContentSize: true,
      })
      void phone.loadURL(door)
    }, door),
  ])
  const card = tab.locator('[data-pairing="asked"]')
  await expect(card).toBeAttached()
  const code = (await card.getByLabel("Code").textContent())!
  banda("call", "network.allow", "--params", JSON.stringify({ code }))
  await expect(
    tab.getByRole("complementary", { name: "Sidebar" })
  ).toBeAttached({ timeout: 30_000 })
  return tab
}

test("a browser as narrow as a phone has the phone's form: the list is its home, a Thread is the whole screen, and its header leads back (ADR 0124, SE6)", async () => {
  test.setTimeout(120_000)
  window = await startWindow({ old: true })
  const { page } = window
  const { composer } = await firstThread(page)
  await expect(composer).toBeVisible()
  // The desktop's window, however narrow, keeps the desktop's form.
  await expect(page.locator("html")).not.toHaveAttribute("data-phone")
  const tab = await phoneAt(window)

  // Its home is the list, the whole screen wide, with no bar; the way to
  // a new Thread is over it.
  const list = tab.getByRole("complementary", { name: "Sidebar" })
  await expect(tab.locator("html")).toHaveAttribute("data-phone", "")
  await expect(tab.locator("[data-bar]")).toBeHidden()
  const wide = await list.evaluate(
    (aside) => aside.getBoundingClientRect().width / innerWidth
  )
  expect(wide).toBeGreaterThan(0.9)

  // A new Thread is the whole screen, the list gone; its header leads
  // back to the list. The window is never shown, so each click is said.
  await tab.locator("[data-phone-new]").dispatchEvent("click")
  await expect(list).toHaveCount(0)
  // The one Thread of its arrangement, which is the phone's own: the
  // desktop window's first Thread is none of it (ADR 0127, decision 3).
  const boxes = tab.getByRole("textbox", { name: "Message to Fake AI" })
  await expect(boxes).toHaveCount(1)
  const back = tab.getByRole("button", { name: "Back to the list" })
  await back.last().dispatchEvent("click")
  await expect(list).toBeAttached()
})

test("the new window on a phone: a row's acts stand beside its Project's sign, and the bell, which has no Bar there, is in the list's foot (#3968)", async () => {
  test.setTimeout(120_000)
  window = await startWindow({ old: true })
  const { page } = window
  const { composer } = await firstThread(page)
  await composer.fill("read one")
  await composer.press("Enter")
  await expect(page.getByText("You said: read one")).toBeVisible()
  const tab = await phoneAt(window)
  // A window never shown may be laid out a pixel wide: a phone's, before
  // its menu, whose card is as wide as the window lets it (#4458).
  await tab.setViewportSize({ width: 390, height: 844 })
  await tab.keyboard.press("Alt+Space")
  const menu = tab.getByRole("dialog", { name: "Banda menu" })
  await menu.getByRole("combobox").fill("new window")
  await tab.keyboard.press("Enter")
  const list = tab.locator("[data-next-side]")
  await expect(list).toBeAttached()
  await expect(list.getByRole("button", { name: "Settings" })).toBeAttached()
  // Quiet is the Bar's bell's (#4436), on a phone too.
  await expect(
    tab
      .getByRole("banner")
      .getByRole("button", { name: /^(Notifications|Quiet)/ })
  ).toBeAttached()

  // Each act is a thumb wide, at its row's end: no sign is under one, and
  // no row's × reaches into the row beside it.
  for (const [rows, name, wide] of [
    ["[data-row]", "read one", 70],
    ["[data-pane-row]", "New Task", 35],
  ] as const) {
    const row = list.locator(rows).filter({ hasText: name })
    const stands = await row.evaluate((row) => {
      const acts = row.querySelector("[data-acts]")!.getBoundingClientRect()
      const own = row.getBoundingClientRect()
      const signs = [...row.querySelectorAll("[data-sign]")].map(
        (sign) => sign.getBoundingClientRect().right
      )
      return {
        signs: signs.length,
        wide: acts.width,
        clear: acts.left - Math.max(...signs),
        within: acts.top >= own.top && acts.bottom <= own.bottom,
      }
    })
    expect(stands, name).toMatchObject({ signs: 1, within: true })
    expect(stands.wide, name).toBeGreaterThan(wide)
    expect(stands.clear, name).toBeGreaterThanOrEqual(0)
  }
})

test("from a phone, a Task at work is asked to move: its menu opens Move Task, its line says it waits, and Move now moves it (ADR 0125, SE12)", async () => {
  test.setTimeout(120_000)
  window = await startWindow({ old: true })
  const { banda } = window
  // The window's first Task makes the first Project.
  await firstThread(window.page)
  const tasksOf = (project: string) =>
    (
      JSON.parse(banda("call", "agents.tasks", "--project", project)) as {
        ok: { tasks: { title: string }[] }
      }
    ).ok.tasks.map(({ title }) => title)
  const [work] = (
    JSON.parse(banda("call", "projects.list")) as { ok: { id: string }[] }
  ).ok
  const folder = join(window.dir, "notes")
  mkdirSync(folder, { recursive: true })
  const notes = (
    JSON.parse(banda("project", "add", folder)) as { ok: { id: string } }
  ).ok.id
  // Its Agent works on until it is stopped.
  banda(
    "call",
    "agents.send",
    "--project",
    work!.id,
    "--params",
    JSON.stringify({ harness: "fake", text: "wait", settings: null })
  )
  const tab = await phoneAt(window)
  // The window is never shown, so each press is said.
  const press = async (button: ReturnType<Page["locator"]>) => {
    await button.dispatchEvent("pointerdown", { button: 0 })
    await button.dispatchEvent("click")
  }
  await press(
    tab
      .getByRole("complementary", { name: "Sidebar" })
      .getByRole("option", { name: /^wait/ })
  )
  const task = tab.getByRole("region", { name: "wait", exact: true })
  // Its title is the way to its menu, as on a desktop.
  await press(task.getByRole("heading").getByRole("button", { name: "wait" }))
  await press(tab.getByRole("menuitem", { name: /Move to Project/ }))
  const dialog = tab.getByRole("dialog", { name: "Move Task" })
  await press(dialog.getByRole("option", { name: "notes" }))
  await expect(dialog).toContainText(
    "It is at work. It moves when its turn ends, and you can close Banda meanwhile."
  )
  await press(dialog.getByRole("button", { name: "Move", exact: true }))

  // The Task says so over its message box, where its engine has it.
  const line = task.getByRole("group", { name: "Move", exact: true })
  await expect(line).toContainText("Moves to notes when its turn ends")
  expect(tasksOf(work!.id)).toEqual(["wait"])
  await press(line.getByRole("button", { name: "Move now" }))
  await expect.poll(() => tasksOf(notes)).toEqual(["wait"])
  expect(tasksOf(work!.id)).toEqual([])
})
