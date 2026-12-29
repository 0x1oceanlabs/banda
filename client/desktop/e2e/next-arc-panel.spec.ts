/**
 * The details of an Arc and of a Task, which are one card (#5769): the
 * same heads at the same places, in one order; what an Arc says from its
 * start and with much on it; what it hears, changed where it is said; and
 * the context, in the message box alone. Its pictures are
 * `next-arc-panel-*.png` and `next-context-*.png`.
 */
import { mkdirSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { expect, type Locator, type Page, test } from "@playwright/test"
import {
  addWork,
  agentCalls,
  call,
  cardTask,
  detailsOf,
  leaveSidebar,
  nextCard,
  passOf,
  pictures,
  projectId,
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

/** An Arc of Work's, which hears Work alone, on screen, and its own calls. */
async function arcHere(window: Window) {
  await addWork(window)
  await send(window, "banda arc")
  const agent = { dir: await passOf(window) }
  const { id } = threadNamed(window, "banda arc")!
  const project = projectId(window, "Work")
  call(window, "agents.make_arc", { task: id, arc: true, hears: [project] })
  await sidebarOf(window.page).locator("[data-arc]").click()
  return { agent, id, project }
}

const beside = (page: Page) =>
  nextCard(page).getByRole("complementary", { name: "Details" })

/** The heads of the sections drawn, in order, by their names. */
const headsOf = (card: Locator) =>
  card
    .locator("[data-section-head]:visible")
    .evaluateAll((heads) =>
      heads.map((head) => head.querySelector("span")!.textContent)
    )

/** Wide enough for the details beside the messages, and shown there. */
async function shown(page: Page) {
  await page.setViewportSize({ width: 1500, height: 900 })
  const card = beside(page)
  // The Thread hears its width a moment after.
  await page.waitForTimeout(300)
  if (!(await card.isVisible()))
    await nextCard(page)
      .getByRole("button", { name: "Details", exact: true })
      .click()
  await expect(card).toBeVisible()
  return card
}

/** Its pictures beside the messages, and where there is no room beside
 * them, as the head's button opens it: in the card's place, or over the
 * talk in the narrowest. */
async function everyWidth(window: Window, name: string) {
  const { page } = window
  await pictures(window, name, [1440])
  for (const width of [728, 390]) {
    await page.setViewportSize({ width, height: 900 })
    const over = detailsOf(page)
    // The Thread hears its width a moment after.
    await page.waitForTimeout(300)
    await nextCard(page)
      .getByRole("button", { name: "Details", exact: true })
      .click()
    await expect(over).toBeVisible()
    await pictures(window, name, [width])
    const close = page.getByRole("button", { name: "Close Details" })
    if (await close.isVisible()) await close.click()
    else await page.keyboard.press("Escape")
    await expect(over).toHaveCount(0)
  }
}

test("a new Arc says that nothing is needed and what it hears, which a menu changes there: several Projects, never none, and every one (#5769)", async () => {
  window = await startWindow()
  const { page, dir } = window
  const { id } = await arcHere(window)
  const folder = join(dir, "root", "Notes")
  mkdirSync(folder, { recursive: true })
  window.banda("project", "add", folder)
  const card = await shown(page)
  await expect(card.locator("[data-section-head]")).toHaveText([
    /^For you\s*Nothing needed$/,
  ])
  const hears = card.getByRole("button", { name: /^Hears/ })
  await expect(hears).toHaveText(/Work$/)
  await leaveSidebar(page)
  await everyWidth(window, "next-arc-panel-new")
  await shown(page)

  // What the engine has, not only what the menu shows.
  const kept = () =>
    (
      call(window!, "agents.tasks", { task: id }) as {
        tasks: { hears?: "every" | { projects: string[] } }[]
      }
    ).tasks[0]!.hears
  const count = () => {
    const now = kept()
    return typeof now === "object" ? now.projects.length : now
  }
  await hears.click()
  const row = (name: string) =>
    page.getByRole("menuitemcheckbox", { name, exact: true })
  await expect(row("Work")).toHaveAttribute("aria-checked", "true")
  await row("Notes").click()
  await expect(row("Notes")).toHaveAttribute("aria-checked", "true")
  await expect.poll(count).toBe(2)
  await row("Work").click()
  await expect(row("Work")).toHaveAttribute("aria-checked", "false")
  await expect.poll(count).toBe(1)
  // The last one stays: with none named the Arc would hear every one.
  await row("Notes").click()
  await expect(row("Notes")).toHaveAttribute("aria-checked", "true")
  await page.waitForTimeout(500)
  expect(count()).toBe(1)
  await page.screenshot({ path: "test-results/next-arc-panel-hears.png" })
  await row("Every Project").click()
  await expect.poll(count).toBe("every")
  await expect(row("Notes")).toHaveAttribute("aria-checked", "false")
  await page.keyboard.press("Escape")
  await expect(hears).toHaveText(/Every Project$/)
  // Nor does a toast say that it became an Arc.
  await expect(page.getByText(/is an Arc now/)).toHaveCount(0)
})

test("a Question an Arc asks is a row of For you, with the one sign of what asks, and its head counts it (#5769)", async () => {
  window = await startWindow()
  const { page } = window
  const { id } = await arcHere(window)
  const title = "Short headline, or the long one?"
  call(window, "agents.ask", {
    task: id,
    title,
    about: "The hero of the page.",
    choices: [{ name: "Short", pick: true }, { name: "Long" }],
  })
  const forYou = (await shown(page)).locator(
    '[data-section="agents.desk.for-you"]'
  )
  await expect(forYou.getByRole("button", { name: /^For you/ })).toHaveText(
    /1$/
  )
  const row = forYou.getByRole("listitem")
  await expect(row).toHaveCount(1)
  await expect(row).toContainText(title)
  await expect(row.locator("[data-look=asking]")).toBeVisible()
  await leaveSidebar(page)
  await everyWidth(window, "next-arc-panel-asks")
})

test("an Arc's details and a Task's have one name, their first heads at one place and what both have in one order; an Arc's Plan says the step now, On it three Tasks (#5769)", async () => {
  test.setTimeout(120_000)
  window = await startWindow()
  const { page, dir } = window
  const { agent, id, project } = await arcHere(window)
  // A goal is a page of its Memory, in its Project's folder of the data.
  const goals = join(dir, "data/projects", project, "memory/arcs", id, "goals")
  mkdirSync(goals, { recursive: true })
  writeFileSync(join(goals, "servers.md"), "# Servers under 50 a month\n")
  const steps = [
    { text: "Read the notes", state: "done" },
    { text: "Send it to Acme", state: "in_progress" },
    { text: "Write it down", state: "pending" },
  ]
  const tell = async (name: string, args: object) => {
    const said = await agentCalls(agent, name, args)
    expect(said.isError, said.content[0].text).toBeFalsy()
  }
  await tell("plan", { steps })
  await tell("wait", { every: "1d", at: "09:00", to: "Say what the day holds" })
  for (const text of ["await one", "await two", "await three", "await four"])
    await tell("send", { harness: "fake", text })
  // The Tasks' tab opened by itself; its panel goes, for the room.
  await nextCard(page).getByRole("button", { name: "Close Tasks" }).click()
  let card = await shown(page)
  const plan = card.locator('[data-section="agents.plan"]')
  await expect(plan.getByRole("button", { name: /^Plan/ })).toContainText(
    "1 of 3"
  )
  await expect(plan.getByRole("listitem")).toHaveText([/Send it to Acme/])
  const onIt = card.locator('[data-section="agents.desk.on-it"]')
  await expect(onIt.getByRole("listitem")).toHaveCount(3)
  await expect(onIt.getByRole("button", { name: /^All/ })).toHaveText("All 4")
  await expect
    .poll(() => headsOf(card))
    .toEqual(["For you", "Plan", "On it", "Goals", "Keeping an eye on"])
  await leaveSidebar(page)
  const first = async (of: Locator) =>
    (await of.locator("[data-section-head]").first().boundingBox())!
  const arcs1 = await first(card)
  await everyWidth(window, "next-arc-panel")
  await shown(page)

  // Opened, it is every step, and stays so.
  await plan.getByRole("button", { name: /^Plan/ }).click()
  await expect(plan.getByRole("listitem")).toHaveCount(3)

  // A Task, with a Plan of its own: whole from its start, whatever was
  // done to an Arc's.
  const { card: chat } = await cardTask(window, "hello")
  const task = threadNamed(window, "hello")!
  expect(task.id).not.toBe(id)
  const its = { dir: await passOf(window) }
  const set = await agentCalls(its, "plan", { steps })
  expect(set.isError, set.content[0].text).toBeFalsy()
  card = await shown(page)
  await expect(chat).toBeVisible()
  await expect(
    card.locator('[data-section="agents.plan"]').getByRole("listitem")
  ).toHaveCount(3)
  expect(await first(card)).toEqual(arcs1)
  const heads = await headsOf(card)
  expect(heads[0]).toBe("Plan")
  await expect(card.getByText("Hears")).toHaveCount(0)
  await leaveSidebar(page)
  await everyWidth(window, "next-task-panel")
})

test("the ring in the message box says the context whole and does what can be done about it; what is written stays (#5769)", async () => {
  window = await startWindow()
  const { page } = window
  const { card, composer } = await cardTask(window)
  await composer.fill("later")
  await composer.press("Enter")
  const ring = card.getByRole("button", { name: /^75% of the context used/ })
  await expect(ring).toBeVisible()
  await composer.fill("not yet")
  await ring.click()
  const menu = page.getByRole("menu")
  await expect(menu).toContainText(/Used\s*75% · /)
  await expect(menu.getByRole("menuitem")).toHaveText([
    /^Compact now\s*\/compact$/,
    /^Clear\s*Forget what was said\s*\/clear$/,
  ])
  await page.screenshot({ path: "test-results/next-context-menu.png" })
  await menu.getByRole("menuitem", { name: /^Compact now/ }).click()
  await expect(card.getByText("You said: /compact")).toBeVisible()
  await expect(composer).toHaveText("not yet")
})
