import { expect, test } from "@playwright/test"
import {
  scratchTask,
  draftTask,
  leaveSidebar,
  startWindow,
  type Window,
} from "./window"

let window: Window

test.afterEach(async () => {
  await window?.close()
})

test("a narrow window hides the sidebar, and Alt+A shows it in the card's place", async () => {
  window = await startWindow()
  const { app, page } = window
  const { thread, composer } = await draftTask(window)
  await composer.fill("hello")
  await composer.press("Enter")
  await expect(thread.getByText("You said: hello")).toBeVisible()
  const sidebar = page.getByRole("complementary", { name: "Sidebar" })
  await expect(sidebar).toBeVisible()

  const resize = async (width: number) => {
    await app.evaluate(
      ({ BrowserWindow }, width) =>
        BrowserWindow.getAllWindows()[0]?.setContentSize(width, 800),
      width
    )
    await page.setViewportSize({ width, height: 800 })
  }
  // Narrower than the sidebar and a card's least width.
  await page.screenshot({ path: "test-results/8a-wide.png" })
  await resize(700)
  await expect(sidebar).toBeHidden()
  const left = async () => (await thread.boundingBox())?.x ?? 0
  await expect.poll(left).toBeLessThan(40)
  await page.screenshot({ path: "test-results/8a-narrow-hidden.png" })

  // Alt+A shows it in the card's place, which stays where it was.
  await page.keyboard.press("Alt+A")
  await expect(sidebar).toBeVisible()
  await expect.poll(left).toBeLessThan(40)
  await page.screenshot({ path: "test-results/8a-narrow.png" })
  // It fills that place, so nothing is beside it to click: Alt+A again, Esc
  // in it, or a Pane opened from it hides it.
  await page.keyboard.press("Alt+A")
  await expect(sidebar).toBeHidden()
  await page.keyboard.press("Alt+A")
  await sidebar.getByRole("listbox").focus()
  await page.keyboard.press("Escape")
  await expect(sidebar).toBeHidden()
  await page.keyboard.press("Alt+A")
  await sidebar.getByRole("option", { name: /hello/ }).click()
  await expect(sidebar).toBeHidden()
  await expect(thread).toHaveAttribute("data-focused", "true")

  // Wide again, the sidebar is as the Person left it.
  await resize(1280)
  await expect(sidebar).toBeVisible()
  await expect.poll(left).toBeGreaterThan(200)
})

test("the sidebar over the card goes once it opened a menu, a Task or the settings", async () => {
  window = await startWindow()
  const { app, page } = window
  const { thread, composer } = await draftTask(window)
  await composer.fill("hello")
  await composer.press("Enter")
  await expect(thread.getByText("You said: hello")).toBeVisible()
  await app.evaluate(({ BrowserWindow }) =>
    BrowserWindow.getAllWindows()[0]?.setContentSize(700, 800)
  )
  await page.setViewportSize({ width: 700, height: 800 })
  const sidebar = page.getByRole("complementary", { name: "Sidebar" })
  await expect(sidebar).toBeHidden()
  const over = async () => {
    await page.keyboard.press("Alt+A")
    await expect(sidebar).toBeVisible()
  }
  const menu = page.getByRole("dialog", { name: "Banda menu" })
  // Esc closes the menu, whose opener went with the sidebar: the Thread's
  // message has the keys at once, as it took them when the sidebar went
  // (#4823), and Alt+A works as the menu fades, with no click first (#946).
  const shut = async () => {
    await page.keyboard.press("Escape")
    await expect(composer).toBeFocused()
    await over()
    await expect(menu).toBeHidden()
  }

  // Its list's / opens the Banda menu, the one search (ADR 0098, decision
  // 17, as Roma amended it on 2026-11-12).
  await over()
  await sidebar.getByRole("listbox").focus()
  await page.keyboard.press("/")
  await expect(menu).toBeVisible()
  await expect(sidebar).toBeHidden()
  await shut()

  // A card: its Thread, in focus.
  await sidebar.getByRole("option", { name: /hello/ }).click()
  await expect(sidebar).toBeHidden()
  await expect(thread).toHaveAttribute("data-focused", "true")

  // The gear: the settings.
  await over()
  await sidebar.getByRole("button", { name: "Settings" }).click()
  await expect(sidebar).toBeHidden()
  await expect(
    page.getByRole("region", { name: "Settings", exact: true })
  ).toBeVisible()
})

test("the sidebar marks the row in focus, and after a row's click Alt+Enter starts where it stands", async () => {
  window = await startWindow()
  const { page } = window
  const sidebar = page.getByRole("complementary", { name: "Sidebar" })
  const focused = page
    .getByRole("region", { name: "New Task" })
    .and(page.locator('[data-focused="true"]'))
  // A new Thread in its Project, in focus; then the pointer
  // leaves the sidebar, whose rows held still under it (ADR 0065,
  // decision 8), and what came meanwhile moves in.
  const startsIn = async (project: string) => {
    await expect(
      focused.getByRole("button", { name: `Project: ${project}` })
    ).toBeVisible()
    await leaveSidebar(page)
  }
  // A Task in Work, then one in No Project.
  const { composer: work } = await draftTask(window)
  await work.fill("hello")
  await work.press("Enter")
  await expect(page.getByText("You said: hello")).toBeVisible()
  const { composer: box } = await scratchTask(window)
  await box.fill("scratch hello")
  await box.press("Enter")
  await expect(page.getByText("You said: scratch hello")).toBeVisible()
  await leaveSidebar(page)

  // The row of the Thread in focus is marked, and only while it is.
  const scratch = sidebar.getByRole("option", { name: /scratch hello/ })
  const hello = sidebar
    .getByRole("option", { name: /hello/ })
    .filter({ hasNotText: "scratch" })
  await expect(scratch).toHaveAttribute("aria-current", "true")
  await expect(hello).not.toHaveAttribute("aria-current")
  await hello.click()
  await expect(hello).toHaveAttribute("aria-current", "true")
  await expect(scratch).not.toHaveAttribute("aria-current")
  await scratch.click()
  await expect(scratch).toHaveAttribute("aria-current", "true")
  await expect(hello).not.toHaveAttribute("aria-current")

  // Alt+Enter starts where the Person is (ADR 0102): after the Task of
  // no Project, in No Project; after the Task of Work, in Work. The sidebar starts none itself (ADR 0098, decision
  // 19, as Roma amended it on 2026-11-12).
  await page.keyboard.press("Alt+Enter")
  await startsIn("No Project")
  await expect(scratch).not.toHaveAttribute("aria-current")
  await hello.click()
  await page.keyboard.press("Alt+Enter")
  await startsIn("Work")
  await expect(sidebar.getByRole("button", { name: /^New Task/ })).toHaveCount(
    0
  )
})

test("the sidebar's edge drags its width, which the card follows and the window keeps", async () => {
  window = await startWindow()
  const { page } = window
  const { thread, composer } = await draftTask(window)
  await composer.fill("hello")
  await composer.press("Enter")
  await expect(thread.getByText("You said: hello")).toBeVisible()
  const sidebar = page.getByRole("complementary", { name: "Sidebar" })
  const edge = page.getByRole("separator", { name: "Sidebar width" })
  const width = async () => (await sidebar.boundingBox())?.width ?? 0
  const left = async () => (await thread.boundingBox())?.x ?? 0
  const drag = async (by: number, keep = true) => {
    const box = await edge.boundingBox()
    if (!box) throw new Error("no edge")
    const x = box.x + box.width / 2
    const y = box.y + box.height / 2
    await page.mouse.move(x, y)
    await page.mouse.down()
    await page.mouse.move(x + by, y, { steps: 8 })
    if (!keep) await page.keyboard.press("Escape")
    await page.mouse.up()
  }
  await expect.poll(width).toBe(256)
  const before = await left()

  // 100 pixels wider: the sidebar is, and the card starts past it.
  await drag(100)
  await expect.poll(width).toBe(356)
  await expect.poll(left).toBe(before + 100)
  await page.screenshot({ path: "test-results/8a-sidebar-wider.png" })
  // Esc while dragging puts it back as it was.
  await drag(-60, false)
  await expect.poll(width).toBe(356)
  // The window keeps it.
  await page.reload()
  await expect.poll(width).toBe(356)

  // Dragged past the narrowest, letting go hides it; Alt+A brings it
  // back as wide as it was.
  await drag(-300)
  await expect(sidebar).toBeHidden()
  await page.keyboard.press("Alt+A")
  await expect.poll(width).toBe(356)

  // A double-click puts 16rem back, and the keys size it a rem a time.
  await edge.dblclick()
  await expect.poll(width).toBe(256)
  await edge.focus()
  // A press without a drag must not undo the width kept by a key (#5054).
  await edge.hover()
  await page.mouse.down()
  await page.keyboard.press("ArrowRight")
  await expect.poll(width).toBe(272)
  await page.mouse.up()
  await expect.poll(width).toBe(272)

  // Its foot, icons with no words beside them: the gear and the view
  // (ADR 0098, decision 21). The key sheet, the theme and Add Project
  // are the Banda menu's (sidebar-foot.spec.ts).
  await expect(sidebar.getByRole("button", { name: "Settings" })).toBeVisible()
  await expect(
    sidebar.getByRole("button", { name: "View", exact: true })
  ).toBeVisible()
  for (const gone of ["Every action and its key", /^Theme/, "Add Project"])
    await expect(sidebar.getByRole("button", { name: gone })).toHaveCount(0)
  await page.screenshot({ path: "test-results/8a-sidebar-foot.png" })
})
