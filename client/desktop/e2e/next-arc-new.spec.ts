/**
 * A Person makes an Arc in the new window (#3842; #2742, rows 73 and 74):
 * a new one by "+" at the head of the section "Arcs", or of a Task by
 * "Make this Arc…" in its menu, and turns one back; a line's own menu
 * (#3924); and drags one to its place (ADR 0227). Its pictures are `next-arc-new-*.png`, `next-arc-ask-*.png`,
 * `next-arc-choose-*.png`, `next-arc-menu-*.png` and
 * `next-arc-name-*.png`, wide and narrow, in the dark and the light. A
 * first run is the first Arc's (#3892): `next-arc-first-*.png` and
 * `next-arc-first-sent-*.png`; with Tasks and no Arc, New
 * `next-arc-none-*.png` and with Arc on `next-arc-none-open-*.png`; folded,
 * `next-arcs-folded-*.png`, and one dragged, `next-arcs-drag-*.png`.
 */
import { expect, test } from "@playwright/test"
import {
  addWork,
  call,
  leaveSidebar,
  newProject,
  pictures,
  send,
  projectId,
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

test("an Arc made by '+' is named by the Project it hears, and has its line once its first message starts it; a Task becomes an Arc from its menu and goes back; a line has its own menu (#3842, #3924)", async () => {
  window = await startWindow()
  const { page } = window
  await addWork(window)
  await send(window, "chief")
  await send(window, "read one")
  const sidebar = sidebarOf(page)
  const card = page.locator("[data-next-card]")
  const task = sidebar.getByRole("option", { name: /^read one,/ })
  const menu = page.getByRole("menu", { name: "Task menu" })
  const make = menu.getByRole("menuitem", { name: "Make this Arc…" })

  // With no Arc there is no section, and the menu makes the first too.
  const head = sidebar.locator('[data-group="section:arcs"]')
  await expect(head).toHaveCount(0)
  await task.click({ button: "right" })
  await expect(make).toBeVisible()
  await page.keyboard.press("Escape")
  // Under the pointer the list takes no new line.
  await leaveSidebar(page)

  call(window, "agents.make_arc", {
    task: threadNamed(window, "chief")!.id,
    arc: true,
  })
  const add = sidebar.getByRole("option", { name: "New Arc", exact: true })
  const lines = sidebar.locator("[data-arc]")
  await expect(head).toBeVisible()
  await expect(lines).toHaveCount(1)

  // "+" opens New with Arc on; what it hears is in its box (ADR 0231).
  await add.click()
  const kind = (name: string) => card.getByRole("radio", { name })
  await expect(kind("Arc")).toBeChecked()
  await expect(card.getByRole("button", { name: "Hears: Work" })).toBeVisible()
  const box = card.getByRole("textbox", { name: "Message to Fake AI" })
  await expect(box).toHaveAttribute(
    "aria-placeholder",
    "What should it watch and lead?"
  )
  // Under the pointer the list takes no new line.
  await leaveSidebar(page)
  // With words its draft is an open Pane's row as a Task's is, and no Arc
  // yet; with none it has no line (#5896).
  const draft = sidebar.locator("[data-pane-row]").filter({ hasText: /^New/ })
  await expect(draft).toHaveCount(0)
  await expect(lines).toHaveCount(1)
  await pictures(window, "next-arc-new")

  // The row goes back to the draft, with its words.
  await box.fill("watch the")
  await expect(draft).toHaveCount(1)
  await task.click()
  await expect(card.getByText("You said: read one")).toBeVisible()
  await draft.click()
  await expect(kind("Arc")).toBeChecked()
  await expect(box).toHaveText("watch the")

  await box.fill("watch the pulls")
  await box.press("Enter")
  await leaveSidebar(page)
  await expect(lines).toHaveCount(2)
  await expect(lines.nth(1)).toContainText("Work arc")
  await expect(draft).toHaveCount(0)
  await expect(card.locator("header [data-slot=arc-orb]")).toBeVisible()
  const made = () => threadNamed(window!, "Work arc") as object | undefined
  expect(made()).toMatchObject({ kind: "arc" })

  // A Task, from its menu: what it will hear is asked in place.
  await task.click({ button: "right" })
  await make.click()
  await expect(
    menu.getByText("It moves into Arcs and keeps this chat.")
  ).toBeVisible()
  const go = menu.getByRole("menuitem", { name: "Make Arc" })
  await expect(go).toBeFocused()
  await page.waitForTimeout(300)
  await page.screenshot({ path: "test-results/next-arc-ask-1440-dark.png" })
  await menu.getByRole("menuitem", { name: "Hears: Work" }).click()
  const every = page.getByRole("menuitemradio", { name: "Every Project" })
  await expect(every).toBeVisible()
  await page.waitForTimeout(300)
  await page.screenshot({ path: "test-results/next-arc-choose-1440-dark.png" })
  await every.click()
  await expect(
    menu.getByRole("menuitem", { name: "Hears: Every Project" })
  ).toBeVisible()
  await go.click()
  await expect(menu).toBeHidden()
  await leaveSidebar(page)
  await expect(task).toHaveCount(0)
  await expect(lines).toHaveCount(3)

  // Its title's menu has the way back.
  const title = card.locator("header").getByRole("button", { name: "read one" })
  await lines.filter({ hasText: "read one" }).click()
  await expect(card.getByText("You said: read one")).toBeVisible()
  await leaveSidebar(page)
  await title.click()
  await menu.getByRole("menuitem", { name: "Turn back into a Task" }).click()
  await expect(lines).toHaveCount(2)
  await expect(task).toBeVisible()

  // A line has the cards' menu, with what fits an Arc (#3924), the first
  // one's as any other's (ADR 0227, decision 2).
  const own = page.getByRole("menu", { name: "Arc menu" })
  const row = (name: string) => own.getByRole("menuitem", { name })
  await lines.first().click({ button: "right" })
  await expect(row("Rename…")).toBeVisible()
  await expect(row("Archive")).toBeVisible()
  await expect(row("Turn back into a Task")).toBeVisible()
  await page.keyboard.press("Escape")
  await expect(own).toBeHidden()
  await lines.nth(1).click({ button: "right" })
  await expect(row("Turn back into a Task")).toBeVisible()
  await expect(row("Fork")).toHaveCount(0)
  await page.waitForTimeout(300)
  await page.screenshot({ path: "test-results/next-arc-menu-1440-dark.png" })
  await row("Rename…").click()
  // The field stands in the line.
  const field = sidebar.getByRole("textbox")
  await expect(field).toBeFocused()
  await page.screenshot({ path: "test-results/next-arc-name-1440-dark.png" })
  await field.fill("Pulls")
  await field.press("Enter")
  await expect(lines.nth(1)).toContainText("Pulls")
  await lines.nth(1).click({ button: "right" })
  await row("Archive").click()
  await leaveSidebar(page)
  await expect(lines).toHaveCount(1)
  // The last goes as any, and the section with it.
  await lines.first().click({ button: "right" })
  await row("Archive").click()
  // It alone was told of every Task, which it says (`next-arc-leaving`).
  await page
    .getByRole("alertdialog")
    .getByRole("button", { name: "Archive" })
    .click()
  await leaveSidebar(page)
  await expect(head).toHaveCount(0)
})

test("the Person drags an Arc's line to its place among the Arcs, which its engine keeps: past a reload, and while the pointer stays; Esc puts it back; folded, the head says what waits (ADR 0227, decision 6)", async () => {
  window = await startWindow()
  const { page } = window
  await addWork(window)
  const arcs = ["one arc", "two arc", "three arc", "four arc"]
  for (const text of [...arcs, "read one"]) await send(window, text)
  for (const title of arcs)
    call(window, "agents.make_arc", {
      task: threadNamed(window, title)!.id,
      arc: true,
    })
  const sidebar = sidebarOf(page)
  const lines = sidebar.locator("[data-arc]")
  const order = async () =>
    (await lines.allInnerTexts()).map((text) =>
      arcs.find((title) => text.includes(title))
    )
  await expect.poll(order).toEqual(arcs)
  const middle = async (title: string) => {
    const box = (await lines.filter({ hasText: title }).boundingBox())!
    return { x: box.x + 60, y: box.y + box.height / 2 }
  }
  /** Takes `title`'s line to where `over`'s stands, in the hand still. */
  const take = async (title: string, over: string) => {
    const [from, to] = [await middle(title), await middle(over)]
    await page.mouse.move(from.x, from.y)
    await page.mouse.down()
    await page.mouse.move(from.x, from.y + (to.y > from.y ? 8 : -8))
    await page.mouse.move(to.x, to.y + (to.y > from.y ? 4 : -4), { steps: 6 })
  }

  // Up, down, and beside: each lands where it was let go, its click opens
  // nothing, and the pointer over the list keeps no older order.
  await sidebar.getByRole("option", { name: /^read one,/ }).click()
  await take("four arc", "one arc")
  const held = page.locator("[data-carried]")
  await expect(held).toHaveCount(1)
  // A line in the hand is straight, and as wide as in the list.
  await expect(held).toHaveCSS("scale", /^(none|1)$/)
  await expect(held).toHaveCSS("rotate", /^(none|0deg)$/)
  const width = async (line: typeof held) => (await line.boundingBox())!.width
  expect(await width(held)).toBe(await width(lines.last()))
  await pictures(window, "next-arcs-drag", [1440])
  await page.mouse.up()
  const moved = ["four arc", "one arc", "two arc", "three arc"]
  await expect.poll(order).toEqual(moved)
  await expect(page.locator("[data-carried]")).toHaveCount(0)
  await expect(
    page.locator("[data-next-card]").getByText("You said: read one")
  ).toBeVisible()
  await take("one arc", "three arc")
  await page.mouse.up()
  const now = ["four arc", "two arc", "three arc", "one arc"]
  await expect.poll(order).toEqual(now)
  await take("one arc", "four arc")
  await page.keyboard.press("Escape")
  await page.mouse.up()
  await expect.poll(order).toEqual(now)

  await leaveSidebar(page)
  await page.reload()
  await expect.poll(order).toEqual(now)

  // One that goes while another is in the hand leaves it where it is let
  // go, by the lines that are there.
  await take("one arc", "three arc")
  call(window, "agents.archive", {
    task: threadNamed(window, "four arc")!.id,
  })
  await expect(lines).toHaveCount(3)
  const at = await middle("three arc")
  await page.mouse.move(at.x, at.y - 12, { steps: 3 })
  await page.mouse.up()
  await expect.poll(order).toEqual(["two arc", "one arc", "three arc"])

  // Folded, none stands under the head, which has "+" still.
  const head = sidebar.locator('[data-group="section:arcs"]')
  await head.click()
  await expect(lines).toHaveCount(0)
  await expect(
    sidebar.getByRole("option", { name: "New Arc", exact: true })
  ).toBeVisible()
  await leaveSidebar(page)
  await pictures(window, "next-arcs-folded")
})

test("a Project added from New's own box is put into that page: an Arc stays one, with its words and its picture (#5896)", async () => {
  window = await startWindow()
  const { page } = window
  const card = page.locator("[data-next-card]")
  const arc = card.getByRole("radio", { name: "Arc" })
  await expect(arc).toBeChecked()
  const box = card.getByRole("textbox", { name: /^Message to / })
  const words = "I build a landing page"
  await box.fill(words)
  const adds = async (name: string) => {
    const menu = page.getByRole("dialog", { name: "Banda menu" })
    await menu.getByRole("option", { name: /New Project/ }).click()
    await menu.getByRole("combobox").fill(name)
    await menu.getByRole("combobox").press("Enter")
    await expect(menu).toBeHidden()
  }
  const stays = async (name: string) => {
    await expect(
      card.getByRole("button", { name: `Hears: ${name}` })
    ).toBeVisible()
    await expect(arc).toBeChecked()
    await expect(box).toHaveText(words)
    await expect(page.locator("[data-draft]")).toHaveCount(1)
  }
  await card.getByRole("button", { name: "Add a Project" }).click()
  await adds("My shop")
  await stays("My shop")

  // The line of the box's own menu puts it there as well, and a picture
  // goes along.
  await card.locator('input[type="file"]').setInputFiles({
    name: "shot.png",
    mimeType: "image/png",
    buffer: await page.screenshot(),
  })
  const picture = card.getByRole("button", { name: "Quick Look shot.png" })
  await expect(picture).toBeVisible()
  await card.getByRole("button", { name: "Hears: My shop" }).click()
  await page.getByRole("menuitem", { name: "Add Project…" }).click()
  await adds("My blog")
  await stays("My blog")
  await expect(picture).toBeVisible()

  // The Banda menu's own starts a Task in it, and the Arc's page is kept.
  await newProject(page, "My book")
  await expect(
    card.getByRole("button", { name: "Project: My book" })
  ).toBeVisible()
  await expect(card.getByRole("radio", { name: "Task" })).toBeChecked()
  await expect(page.locator("[data-draft]")).toHaveCount(2)
})

test("a first run is the first Arc's: its draft in the card, and its first message makes the Project Arc it lives in, and its line (#3892)", async () => {
  window = await startWindow()
  const { page } = window
  const sidebar = sidebarOf(page)
  // A first run is New with Arc on (#4031; ADR 0231), in the card at once.
  const card = page.locator("[data-next-card]")
  await expect(card.getByRole("radio", { name: "Arc" })).toBeChecked()
  await expect(sidebar.getByText("Add a project to start")).toHaveCount(0)
  await expect(page.locator("[data-draft]")).toHaveCount(1)
  const box = card.getByRole("textbox", { name: /^Message to / })
  await expect(box).toHaveAttribute(
    "aria-placeholder",
    "What should it watch and lead?"
  )
  // With no Project anywhere there is none to choose, but to add (#5896).
  await expect(card.getByRole("button", { name: /^Hears: / })).toHaveCount(0)
  const add = card.getByRole("button", { name: "Add a Project" })
  await expect(add).toBeVisible()
  // Empty, it has no line: "New" above the list is it.
  await expect(sidebar.locator("[data-pane-row]")).toHaveCount(0)
  const top = sidebar.getByRole("button", { name: /^New/ })
  await expect(top).toHaveAttribute("data-current", "true")
  // It says what an Arc and a Task are, and what one may ask of each.
  const arcs = card.getByText(/^Tell it what you work on\./)
  await expect(arcs).toBeVisible()
  await leaveSidebar(page)
  await pictures(window, "next-arc-first")
  await card.getByRole("radio", { name: "Task" }).click()
  await expect(arcs).toHaveCount(0)
  const tasks = card.getByText("One piece of work. It is done when you say so.")
  await expect(tasks).toBeVisible()
  await expect(
    card.getByRole("button", { name: "Find a bug and fix it" })
  ).toBeVisible()
  await expect(add).toBeVisible()
  await leaveSidebar(page)
  await pictures(window, "next-task-first")
  // Back to an Arc, it is the Person's first still.
  await card.getByRole("radio", { name: "Arc" }).click()
  await expect(
    card.getByRole("button", { name: "Lead the launch of my site" })
  ).toBeVisible()
  // It opens what the menu's line does.
  await add.click()
  await expect(
    page.getByRole("dialog").filter({ visible: true }).getByText("Local folder")
  ).toBeVisible()
  await page.keyboard.press("Escape")
  await page.keyboard.press("Escape")
  await expect(page.getByText("Local folder")).toHaveCount(0)

  // An example is the box's words, to send or to change (#5597).
  // Another takes the place of one left as it was.
  const words = "Lead the launch of my site"
  await card.getByRole("button", { name: /^Watch my pull requests/ }).click()
  await card.getByRole("button", { name: words }).click()
  await expect(box).toHaveText(words)
  await expect(box).toBeFocused()
  await expect(sidebar.locator("[data-arc]")).toHaveCount(0)
  await box.fill("I build a landing page")
  await box.press("Enter")
  await expect(card.getByText("You said: I build a landing page")).toBeVisible()
  // One piece of work is done: a New says it no more.
  await page.keyboard.press("Alt+KeyN")
  await expect(card.getByRole("radio", { name: "Task" })).toBeChecked()
  await expect(tasks).toHaveCount(0)
  await expect(
    card.getByRole("button", { name: "Find a bug and fix it" })
  ).toHaveCount(0)
  // Made, it has its line.
  const lines = sidebar.locator("[data-arc]")
  await expect(lines).toHaveCount(1)
  await expect(lines.first()).toContainText("Arc")
  // It is told of every Task from its start (ADR 0227, decision 4).
  const waits = JSON.parse(
    window.banda("call", "agents.tasks", "--project", projectId(window, "Arc"))
  ).ok.tasks[0].waits
  expect(waits).toEqual([
    expect.objectContaining({ source: "agents.tasks", subject: "person" }),
  ])
  // It lives in the Project "Arc", trusted.
  const { ok: projects } = JSON.parse(window.banda("call", "projects.list"))
  expect(projects).toContainEqual(
    expect.objectContaining({ name: "Arc", trusted: true })
  )
  const { ok } = JSON.parse(
    window.banda("call", "agents.tasks", "--project", projectId(window, "Arc"))
  )
  expect(ok.tasks).toEqual([
    expect.objectContaining({ title: "Arc", kind: "arc" }),
  ])
  await leaveSidebar(page)
  await pictures(window, "next-arc-first-sent")
})

test("with Tasks and no Arc there is no section, and New's switch makes the first (#3892; ADR 0227, decision 6)", async () => {
  window = await startWindow()
  const { page } = window
  await addWork(window)
  await send(window, "read one")
  const sidebar = sidebarOf(page)
  const card = page.locator("[data-next-card]")
  await expect(
    sidebar.getByRole("option", { name: /^read one,/ })
  ).toBeVisible()
  await expect(sidebar.locator('[data-group="section:arcs"]')).toHaveCount(0)
  await sidebar.getByRole("button", { name: /^New/ }).click()
  await expect(card.getByRole("radio", { name: "Task" })).toBeChecked()
  await leaveSidebar(page)
  await pictures(window, "next-arc-none")

  await card.getByRole("radio", { name: "Arc" }).click()
  await pictures(window, "next-arc-none-open")
  const box = card.getByRole("textbox", { name: /^Message to / })
  await box.fill("lead the launch")
  await box.press("Enter")
  await expect(card.getByText("You said: lead the launch")).toBeVisible()
  await leaveSidebar(page)
  await expect(sidebar.locator("[data-arc]")).toHaveCount(1)
})
