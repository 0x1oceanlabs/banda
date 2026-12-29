/**
 * A change of a Project is a fact the window follows (ADR 0127; track 3,
 * WS9): one added, renamed or removed from outside the window, as `banda
 * project add` does from a terminal, shows in the open window at once. The
 * page is not loaded again, and its window never comes to the front: a
 * headless window takes no focus, and the test gives it none.
 */
import { mkdirSync } from "node:fs"
import { join } from "node:path"
import { expect, test } from "@playwright/test"
import {
  cardTask,
  lineOf,
  nextCard,
  pictures,
  sized,
  startWindow,
  toSection,
  type Window,
} from "./window"

let window: Window

test.afterEach(async () => {
  await window?.close()
})

test("a Project added, renamed and removed from a terminal shows in the open window at once, with no reload and no focus (ADR 0127, WS9)", async () => {
  window = await startWindow()
  const { page, dir } = window
  await cardTask(window, "Stay here")
  // The page as it is now: one loaded again would forget the mark, and
  // one that came to the front would count it.
  await page.evaluate(() => {
    const own = globalThis as unknown as { marked: boolean; fronts: number }
    own.marked = true
    own.fronts = 0
    addEventListener("focus", () => own.fronts++)
  })
  // Its Task's line in the list, and the Project's name on its sign.
  const line = lineOf(page, "Facts first")
  const sign = (name: string) => line.getByRole("img", { name, exact: true })

  // Added from a terminal, with a Task started there too: its line shows,
  // with the Project's sign.
  const folder = join(dir, "work", "lab")
  mkdirSync(folder, { recursive: true })
  const project = JSON.parse(window.banda("project", "add", folder)).ok
    .id as string
  window.banda(
    "call",
    "agents.send",
    "--project",
    project,
    "--params",
    JSON.stringify({ harness: "fake", text: "Facts first", settings: null })
  )
  await expect(sign("lab")).toBeVisible()

  // Renamed from a terminal: its sign says so.
  window.banda(
    "call",
    "projects.update",
    "--params",
    JSON.stringify({ project, name: "Lab two" })
  )
  await expect(sign("Lab two")).toBeVisible()
  await expect(sign("lab")).toHaveCount(0)

  // Removed from a terminal: it goes, with its Task.
  window.banda(
    "call",
    "projects.remove",
    "--params",
    JSON.stringify({ project })
  )
  await expect(line).toHaveCount(0)

  expect(
    await page.evaluate(() => {
      const own = globalThis as unknown as { marked: boolean; fronts: number }
      return [own.marked, own.fronts]
    })
  ).toEqual([true, 0])
})

/** A window on one Task of Work, with a Project "lab" beside it of two
 * Tasks, the first in front in the new window, with a message written in
 * it and not sent; and what its Message box and the Project are. */
async function labInFront() {
  window = await startWindow()
  const { page, dir } = window
  await cardTask(window, "Stay here")
  const folder = join(dir, "work", "lab")
  mkdirSync(folder, { recursive: true })
  const project = JSON.parse(window.banda("project", "add", folder)).ok
    .id as string
  for (const text of ["Facts first", "Then words"])
    window.banda(
      "call",
      "agents.send",
      "--project",
      project,
      "--params",
      JSON.stringify({ harness: "fake", text, settings: null })
    )
  const card = nextCard(page)
  // Again, where the click came as the other Task's line did and only
  // picked this one, as in `cardTask`.
  await expect(async () => {
    await lineOf(page, "Facts first").click()
    await expect(card).toContainText("Facts first", { timeout: 3000 })
  }).toPass()
  const message = card.getByRole("textbox", { name: "Message to Fake AI" })
  await message.fill("and then the tests")
  return { page, folder, project, card, message }
}

/** The kinds of `project`'s Panes, and of every other's. */
async function panesOf(project: string) {
  const listed = (await window.asWindow("workspaces.list", {})) as {
    workspaces: { columns: { panes: { project: string; kind: string }[] }[] }[]
  }
  const all = listed.workspaces.flatMap((one) =>
    one.columns.flatMap((column) => column.panes)
  )
  const of = (its: boolean) =>
    all
      .filter((pane) => (pane.project === project) === its)
      .map((pane) => pane.kind)
      .sort()
  return { its: of(true), others: of(false) }
}

/** Removes `project` from a terminal, as another window or device does. */
const removeElsewhere = (project: string) =>
  window.banda(
    "call",
    "projects.remove",
    "--params",
    JSON.stringify({ project })
  )

test("a Project removed takes its Panes with it in the new window, whoever removed it, and no other Project's (#3970)", async () => {
  const { folder, project, card } = await labInFront()
  const panes = () => panesOf(project)
  await window.asWindow("workspaces.open", {
    project,
    kind: "files.tree",
    args: { dir: folder },
  })
  await expect
    .poll(panes)
    .toEqual({ its: ["agents.task", "files.tree"], others: ["agents.task"] })

  removeElsewhere(project)
  await expect.poll(panes).toEqual({ its: [], others: ["agents.task"] })
  await expect(card).not.toContainText("Facts first")
  await pictures(window, "project-removed")
})

test("a new Task with words not sent stays open as its Project is removed, for them to be taken out (#3970)", async () => {
  const { project, card, message } = await labInFront()
  await message.fill("")
  window.banda("act", "task.new", "--args", JSON.stringify({ project }))
  await expect(
    card.getByRole("region", { name: "New", exact: true })
  ).toBeVisible()
  const its = () => panesOf(project).then((panes) => panes.its)
  await expect.poll(its).toEqual(["agents.task", "agents.task"])
  const fresh = card.getByRole("textbox", { name: "Message to Fake AI" })
  await fresh.fill("a plan for the lab")
  // Its Pane keeps where its words are, once they are written.
  await expect
    .poll(async () =>
      JSON.stringify(await window.asWindow("workspaces.list", {}))
    )
    .toContain('"draft":')
  removeElsewhere(project)
  await expect.poll(its).toEqual(["agents.task"])
  await expect(fresh).toHaveText("a plan for the lab")
  await pictures(window, "project-removed-draft")
})

test("before a Project is removed, the window says a message in one of its Tasks was not sent (#3970)", async () => {
  const { page, project, message } = await labInFront()
  window.banda("act", "projects.remove", "--args", JSON.stringify({ project }))
  const asks = page.getByRole("dialog", {
    name: 'Remove Project "lab" and delete its 2 Tasks, one with an unsent message?',
  })
  await expect(asks).toBeVisible()
  await pictures(window, "project-removed-asks")
  // Cancelled, all of it stays.
  await asks.getByRole("button", { name: "Cancel" }).click()
  await expect(asks).toBeHidden()
  await expect(message).toHaveText("and then the tests")
})

test("a Project's sign is any icon of Lucide's, searched for or found in its group, and picked by hand or by the keys (#4878)", async () => {
  window = await startWindow()
  const { page } = window
  await cardTask(window, "Stay here")
  await page.keyboard.press("Alt+Comma")
  const settings = page.getByRole("region", { name: "Settings", exact: true })
  await expect(settings).toBeVisible()
  await toSection(settings, "Projects")
  const change = settings.getByRole("button", {
    name: "Change the Project's sign",
  })
  await change.click()
  await page.getByRole("tab", { name: "Icon", exact: true }).click()
  const search = page.getByRole("combobox", { name: "Search icons" })
  const icons = page.getByRole("listbox", { name: "Icons" })
  const icon = (name: string) =>
    icons.getByRole("option", { name, exact: true })
  const sign = () => {
    const [work] = JSON.parse(window.banda("call", "projects.list")).ok as {
      sign: { kind: string; text: string }
    }[]
    return `${work!.sign.kind} ${work!.sign.text}`
  }
  // projects.list can see the previous pick while the window still waits
  // for its reply. A click waits for an enabled option. Enter in the
  // search needs the same wait (#4946).
  const pickByKey = async (name: string) => {
    await expect(icon(name).first()).toBeEnabled()
    await search.press("Enter")
    await expect.poll(sign).toBe(`icon ${name}`)
  }
  // It has the keys as it opens, the 16 suggested first, and few of the
  // icons drawn.
  await expect(search).toBeFocused()
  await expect(icon("terminal").first()).toBeVisible()
  expect(await icons.getByRole("option").count()).toBeLessThan(200)
  await pictures(window, "icon-picker", [1440])

  // By a word, and the keys.
  await search.fill("sailboat")
  await pickByKey("sailboat")
  await expect(icon("sailboat")).toHaveAttribute("aria-selected", "true")
  await search.fill("no such icon")
  await expect(page.getByText("No icon for “no such icon”.")).toBeVisible()
  // Esc takes the words, and the next one the picker.
  await search.press("Escape")
  await expect(search).toHaveValue("")
  await search.press("ArrowDown")
  await search.press("ArrowDown")
  await search.press("ArrowRight")
  await pickByKey("camera")

  // By its group, and a click. Weather is the last, too short to come to
  // the top.
  const group = page.getByRole("combobox", { name: "Group" })
  await group.click()
  await page.getByRole("option", { name: "Weather", exact: true }).click()
  await expect(group).toContainText("Weather")
  await icon("cloud-rain").click()
  await expect.poll(sign).toBe("icon cloud-rain")
  // The keys go on in the search, from the icon clicked.
  await expect(group).toContainText("Weather")
  await expect(search).toBeFocused()
  await search.press("ArrowRight")
  await pickByKey("cloud-rain-wind")
  // Scrolled away, it is in hand no more, and Enter picks nothing.
  await icons.hover()
  await page.mouse.wheel(0, -3000)
  await expect(search).not.toHaveAttribute("aria-activedescendant", /./)
  await search.press("Enter")
  // The keys start at the group chosen, though it is not at the top.
  await group.click()
  await page.getByRole("option", { name: "Weather", exact: true }).click()
  await search.focus()
  await search.press("ArrowDown")
  await pickByKey("cloud")
  await search.fill("sail")
  await search.press("Escape")
  await expect(group).toContainText("Suggested")

  // In a low window the popover shows whole, and its icons scroll.
  await page.keyboard.press("Escape")
  await expect(icons).toBeHidden()
  await sized(window, 1280, 420)
  await change.click()
  await expect(page.getByRole("radiogroup", { name: "Colour" })).toBeInViewport(
    { ratio: 1 }
  )
  await expect(search).toBeInViewport({ ratio: 1 })
})
