/**
 * A new Task in No Project and the Panes opened with it before its first
 * message: a terminal, Files and the Diff open in the Task's own folder,
 * which the first of them makes (ADR 0046, decision 2; #3497, #1664).
 */
import { mkdirSync, readdirSync, writeFileSync } from "node:fs"
import { basename, join } from "node:path"
import { expect, type Page, test } from "@playwright/test"
import {
  addWork,
  besideTab,
  leaveSidebar,
  nextCard,
  offered,
  openBeside,
  pictures,
  sidebarOf,
  startsIn,
  startWindow,
  type Window,
} from "./window"

let window: Window

test.afterEach(async () => {
  await window?.close()
})

type Pane = { id: string; kind: string }
type Project = { id: string; name: string; folder: string; scratch?: boolean }

/** The Projects this machine has, but Work. */
const made = (): Project[] =>
  JSON.parse(window.banda("call", "projects.list")).ok.filter(
    ({ name }: Project) => name !== "Work"
  )

/** A New Task of No Project in the card. */
async function draftOfNone(page: Page) {
  await page.keyboard.press("Alt+Enter")
  const draft = nextCard(page).getByRole("region", { name: "New", exact: true })
  await expect(draft.getByRole("textbox")).toBeFocused()
  await startsIn(draft, { name: "No Project" })
  await expect(
    draft.getByRole("button", { name: "Project: No Project" })
  ).toBeVisible()
  return draft
}

/** No Pane of the card says that its Project is not there. */
const nothingMissing = (page: Page) =>
  expect(nextCard(page).getByText("There is no such Project")).toHaveCount(0)

test("beside a new Task in No Project a terminal, Files and the Diff open in its own folder, a browser makes none, and its first message works there", async () => {
  window = await startWindow()
  const { page } = window
  await addWork(window)
  const draft = await draftOfNone(page)
  await draft.getByRole("textbox").fill("Look around")
  await openBeside(page, "Browser")
  await expect(
    nextCard(page).getByRole("textbox", { name: "Address" })
  ).toBeVisible()
  expect(made()).toEqual([])

  await openBeside(page, "Terminal")
  const screen = nextCard(page).getByRole("region", { name: "Terminal screen" })
  await expect(screen).toHaveAttribute("data-state", "running")
  const [own, ...more] = made()
  expect(more).toEqual([])
  expect(own).toMatchObject({ scratch: true })
  await screen.click()
  await page.keyboard.type("echo hi > here.txt")
  await page.keyboard.press("Enter")
  await expect.poll(() => readdirSync(own!.folder)).toContain("here.txt")
  await leaveSidebar(page)
  await pictures(window, "draft-folder-terminal", [1440])

  await openBeside(page, "Files")
  const file = nextCard(page).getByRole("treeitem", { name: "here.txt" })
  await expect(file).toBeVisible()
  await pictures(window, "draft-folder-files", [1440])
  await openBeside(page, "Diff")
  await besideTab(page, "Diff")
  await nothingMissing(page)
  await pictures(window, "draft-folder-diff", [1440])
  expect(made()).toHaveLength(1)

  // The words written before are there, and go to that folder's Task,
  // which the Panes stand beside.
  const box = nextCard(page).getByRole("textbox", { name: /^Message to / })
  await expect(box).toHaveText("Look around")
  await box.press("Enter")
  await expect(nextCard(page).getByText("You said: Look around")).toBeVisible()
  expect(made()).toHaveLength(1)
  const { ok } = JSON.parse(
    window.banda("call", "agents.tasks", "--project", own!.id)
  )
  expect(ok.tasks).toHaveLength(1)
  // Files is beside it still, in that folder.
  await besideTab(page, basename(own!.folder))
  await expect(file).toBeVisible()
  await pictures(window, "draft-folder-sent", [1440])
})

for (const name of ["Terminal", "Files", "Diff"])
  test(`${name} picked under a new Task in No Project opens in a folder of its own`, async () => {
    window = await startWindow()
    const { page } = window
    await addWork(window)
    await offered(await draftOfNone(page), name).click()
    await expect(
      nextCard(page).getByRole("region", { name: "New", exact: true })
    ).toHaveCount(0)
    await expect.poll(made).toHaveLength(1)
    if (name === "Terminal")
      await expect(
        nextCard(page).getByRole("region", { name: "Terminal screen" })
      ).toHaveAttribute("data-state", "running")
    // A refusal would have come by now.
    await page.waitForTimeout(1000)
    await nothingMissing(page)
    await leaveSidebar(page)
    await pictures(window, `draft-folder-picked-${name.toLowerCase()}`, [1440])
  })

test("a new Task whose folder was removed makes another, for a Pane and for its message", async () => {
  window = await startWindow()
  const { page } = window
  await addWork(window)
  const draft = await draftOfNone(page)
  const running = nextCard(page).getByRole("region", {
    name: "Terminal screen",
  })
  const remove = async () => {
    const [own] = made()
    const params = JSON.stringify({ project: own!.id })
    window.banda("call", "projects.remove", "--params", params)
    await expect(running).toHaveCount(0)
    expect(made()).toEqual([])
  }
  await openBeside(page, "Terminal")
  await expect(running).toHaveAttribute("data-state", "running")
  await remove()
  await openBeside(page, "Terminal")
  await expect(running).toHaveAttribute("data-state", "running")
  await remove()
  await draft.getByRole("textbox").fill("Look around")
  await draft.getByRole("textbox").press("Enter")
  await expect(nextCard(page).getByText("You said: Look around")).toBeVisible()
  expect(made()).toHaveLength(1)
})

test("on a first run Files beside the first Arc's draft opens the Project Arc, and its first message lives there", async () => {
  window = await startWindow()
  const { page } = window
  const box = nextCard(page).getByRole("textbox", { name: /^Message to / })
  await expect(box).toBeVisible()
  await openBeside(page, "Files")
  await expect.poll(() => made().map(({ name }) => name)).toEqual(["Arc"])
  const [arc] = made()
  mkdirSync(join(arc!.folder, "notes"))
  writeFileSync(join(arc!.folder, "plan.md"), "# Plan\n")
  await expect(
    nextCard(page).getByRole("treeitem", { name: "plan.md" })
  ).toBeVisible()
  await nothingMissing(page)
  await leaveSidebar(page)
  await pictures(window, "draft-folder-first-run", [1440])
  // A file of that folder goes into the draft's message.
  await nextCard(page)
    .getByRole("treeitem", { name: "plan.md" })
    .click({ button: "right" })
  await page.getByRole("menuitem", { name: "Add to chat" }).click()
  await expect(box.locator("[data-value='plan.md']")).toBeVisible()
  // Closed with nothing sent, the next first draft is of that Project too,
  // from a page that keeps nothing of it, as another device's (#5495).
  const [draft] = JSON.parse(window.banda("call", "workspaces.list"))
    .ok.workspaces.flatMap((one: { columns: { panes: Pane[] }[] }) =>
      one.columns.flatMap(({ panes }) => panes)
    )
    .filter(({ kind }: Pane) => kind === "agents.task")
  await window.asWindow("workspaces.close", { pane: draft.id })
  await expect(box).toHaveCount(0)
  await page.evaluate(() => localStorage.clear())
  await sidebarOf(page).getByRole("button", { name: /^New/ }).click()
  await nextCard(page).getByRole("radio", { name: "Arc" }).click()
  await expect(box).toBeVisible()
  await box.fill("I build a landing page")
  await box.press("Enter")
  await expect(
    nextCard(page).getByText("You said: I build a landing page")
  ).toBeVisible()
  expect(made().map(({ name }) => name)).toEqual(["Arc"])
  const { ok } = JSON.parse(
    window.banda("call", "agents.tasks", "--project", arc!.id)
  )
  expect(ok.tasks).toEqual([expect.objectContaining({ kind: "arc" })])
})

test("the first Arc's draft made a Task again works in a folder of its own, not in the Arc's Project, with its file", async () => {
  window = await startWindow()
  const { page } = window
  const card = nextCard(page)
  await expect(card.getByRole("radio", { name: "Arc" })).toBeChecked()
  await card.locator('input[type="file"]').setInputFiles({
    name: "notes.md",
    mimeType: "text/markdown",
    buffer: Buffer.from("# notes"),
  })
  const chip = card.locator("[data-chip=file]")
  await expect(chip).toHaveText(["notes.md"])
  await expect.poll(() => made().map(({ name }) => name)).toEqual(["Arc"])
  const arc = made()[0]!.id
  await expect(chip).toHaveAttribute("title", new RegExp(`/${arc}/files/`))
  await card.getByRole("radio", { name: "Task" }).click()
  await expect(card.getByRole("radio", { name: "Task" })).toBeChecked()
  await expect(chip).toHaveText(["notes.md"])
  await expect(chip).not.toHaveAttribute("title", new RegExp(`/${arc}/`))
  await card.getByRole("textbox").press("Enter")
  await expect(card.getByRole("log").getByText("You said")).toBeVisible()
  const { ok } = JSON.parse(
    window.banda("call", "agents.tasks", "--project", arc)
  )
  expect(ok.tasks).toEqual([])
})
