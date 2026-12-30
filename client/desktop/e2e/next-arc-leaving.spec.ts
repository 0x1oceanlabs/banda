/**
 * What the Person is asked before an Arc is archived, turned back into a
 * Task or deleted (ADR 0227, decisions 2 and 8): what becomes of the Tasks
 * it leads and of being told of every Task, and the Arc they go to. Its
 * pictures are `next-arc-leaving-*.png`, `next-arc-leaving-to-*.png`,
 * `next-arc-leaving-back-*.png` and `next-arc-leaving-delete-*.png`, wide
 * and narrow, dark and light.
 */
import { expect, test } from "@playwright/test"
import {
  addWork,
  agentCalls,
  call,
  passOf,
  pictures,
  send,
  sidebarOf,
  startWindow,
  threadNamed,
  type Window,
} from "./window"

let window: Window | undefined
test.afterEach(async () => {
  await window?.close()
  window = undefined
})

/** What a Task's list says of it. */
type Said = {
  id: string
  parent?: string
  waits?: { source: string; subject: string }[]
}

test("an Arc that goes says what is lost and hands it to the Arc picked; Undo brings back the Arc alone; one with nothing to lose just goes (ADR 0227, decision 8)", async () => {
  window = await startWindow()
  const { page } = window
  await addWork(window)
  await send(window, "banda arc")
  const pass = { dir: await passOf(window) }
  for (const text of ["cloud arc", "quiet arc"]) await send(window, text)
  const named = (title: string) => threadNamed(window!, title) as Said
  const tasks = ["Fix the build, await CI", "Write the notes"]
  for (const text of tasks) {
    const sent = await agentCalls(pass, "send", { harness: "fake", text })
    expect(sent.isError).toBeFalsy()
    await expect.poll(() => named(text)?.parent).toBe(named("banda arc").id)
  }
  // The first is told of every Task, the others of none.
  for (const [i, title] of ["banda arc", "cloud arc", "quiet arc"].entries())
    call(window, "agents.make_arc", {
      task: named(title).id,
      arc: true,
      ...(i > 0 && { others: true }),
    })
  const every = (title: string) =>
    named(title).waits?.some((wait) => wait.subject === "person") ?? false
  await expect.poll(() => every("banda arc")).toBe(true)
  expect(every("cloud arc")).toBe(false)

  const sidebar = sidebarOf(page)
  const line = (name: string) =>
    sidebar.locator("[data-arc]").filter({ hasText: name })
  const menu = page.getByRole("menu", { name: "Arc menu" })
  const act = async (name: string, what: string) => {
    await line(name).click({ button: "right" })
    await menu.getByRole("menuitem", { name: what }).click()
  }
  const dialog = page.getByRole("alertdialog")
  const button = (name: string) =>
    dialog.getByRole("button", { name, exact: true })
  const picker = dialog.getByRole("combobox", { name: "Hand its work to" })
  const pick = async (name: string) => {
    await picker.click()
    await page.getByRole("option", { name, exact: true }).click()
    await expect(picker).toContainText(name)
  }

  // Nothing is lost with this one.
  await act("quiet arc", "Archive")
  await expect(line("quiet arc")).toHaveCount(0)
  await expect(dialog).toHaveCount(0)

  // Turned back: it opens on no one, and Cancel leaves all as it was.
  await act("banda arc", "Turn back into a Task")
  await expect(dialog).toContainText("Turn “banda arc” back into a Task?")
  await pictures(window, "next-arc-leaving-back", [1440, 390])
  await button("Cancel").click()
  await expect(dialog).toHaveCount(0)
  await expect(line("banda arc")).toBeVisible()

  await act("banda arc", "Archive")
  await expect(picker).toContainText("No one")
  await expect(button("Cancel")).toBeFocused()
  await expect(dialog).toContainText(
    "It leads 2 Tasks and hears of all the others. They go on, but no Arc hears of them all."
  )
  await pictures(window, "next-arc-leaving", [1440, 390])
  // It comes back from the phone's width in a transition.
  await dialog.evaluate((it) =>
    Promise.all(it.getAnimations().map((one) => one.finished))
  )
  const height = (await dialog.boundingBox())!.height
  await pick("cloud arc")
  await expect(
    dialog.getByText("They go on, and cloud arc hears of them.")
  ).toBeVisible()
  expect((await dialog.boundingBox())!.height).toBe(height)
  await pictures(window, "next-arc-leaving-to", [1440, 390])
  await button("Archive").click()
  await expect(dialog).toHaveCount(0)
  await expect(line("banda arc")).toHaveCount(0)
  for (const text of tasks)
    await expect.poll(() => named(text).parent).toBe(named("cloud arc").id)
  await expect.poll(() => every("cloud arc")).toBe(true)
  await expect(page.getByText("Its work went to cloud arc")).toBeVisible()

  // Undo brings the Arc back, and not what went.
  await page.getByRole("button", { name: "Undo" }).click()
  await expect(line("banda arc")).toBeVisible()
  expect(every("banda arc")).toBe(false)
  expect(named(tasks[0]).parent).toBe(named("cloud arc").id)

  // With no one picked its Tasks stay its own, and the delete says so.
  await act("cloud arc", "Archive")
  await button("Archive").click()
  await expect(line("cloud arc")).toHaveCount(0)
  await sidebar.locator('[data-group="section:archive"]').click()
  const filed = sidebar.getByRole("option", { name: /^cloud arc/ })
  await filed.click({ button: "right" })
  await page.getByRole("menuitem", { name: "Delete…" }).click()
  await expect(dialog).toContainText(
    "It leads 2 Tasks. They go on, but no Arc leads them."
  )
  await expect(dialog).toContainText("Its goals and Memory stay as files.")
  // Its pictures first: another width draws the list, and its dialog, anew.
  await pictures(window, "next-arc-leaving-delete", [1440, 390])
  await pick("banda arc")
  await button("Delete").click()
  await expect(filed).toHaveCount(0)
  for (const text of tasks)
    await expect.poll(() => named(text).parent).toBe(named("banda arc").id)
})
