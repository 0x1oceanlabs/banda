/**
 * What an Arc's chat and details say of it in the new window (#3889): the
 * Projects it hears and what it spent, first in its details, and, while
 * its machine is away, one quiet line under what it said last. Its
 * pictures are `next-arc-details-*.png` and `next-arc-away-*.png`, wide
 * and narrow, in the dark and the light.
 */
import { join } from "node:path"
import { expect, test } from "@playwright/test"
import { type Arc, newArc, put, withArc } from "./arc"
import { leaveSidebar, pictures, sidebarOf, type Window } from "./window"

let window: Window | undefined
let arc: Arc | undefined
let stopArc: (() => Promise<void>) | undefined

test.afterEach(async () => {
  await window?.close()
  await stopArc?.()
  arc?.close()
  window = arc = stopArc = undefined
})

test("an Arc's details say what it hears and what it spent, a Task's do not; while its machine is away one line under its chat says since when and how many messages wait (#3889)", async () => {
  test.setTimeout(180_000)
  arc = newArc()
  stopArc = await arc.start()
  const add = (name: string) => {
    const there = join(arc!.code.arc, name)
    put(arc!.disk(there), { "README.md": `${name}\n` })
    return JSON.parse(arc!.banda("project", "add", there)).ok.id as string
  }
  const banda = add("banda")
  const site = add("site")
  // The word "steps" has the fake agent say what it used, and its cost.
  arc.send(banda, "steps lead")
  arc.send(banda, "read one")
  arc.send(banda, "chief")
  await expect
    .poll(() => arc!.states(banda).sort())
    .toEqual([
      ["chief", "done"],
      ["read one", "done"],
      ["steps lead", "done"],
    ])
  const call = (method: string, params: object) =>
    JSON.parse(
      arc!.banda(
        "call",
        method,
        "--project",
        banda,
        "--params",
        JSON.stringify(params)
      )
    ).ok
  const { tasks } = call("agents.tasks", {}) as {
    tasks: { id: string; title: string }[]
  }
  const named = (title: string) => tasks.find((one) => one.title === title)!.id
  const [chief, lead] = [named("chief"), named("steps lead")]
  // The first Arc becomes the main one, which hears every Project.
  call("agents.make_arc", { task: chief, arc: true })
  await expect
    .poll(() => call("agents.arcs", {}))
    .toEqual([expect.objectContaining({ task: chief, main: true })])
  call("agents.make_arc", { task: lead, arc: true, hears: [banda, site] })

  window = await withArc(arc)
  const { page } = window
  const sidebar = sidebarOf(page)
  const task = sidebar.getByRole("option", { name: /^read one,/ })
  await expect(task).toBeVisible()
  await page.setViewportSize({ width: 1440, height: 900 })
  const card = page.locator("[data-next-card]")
  const beside = card.getByRole("complementary", { name: "Task details" })
  const hears = beside.getByRole("button", { name: /^Hears/ })
  const spent = beside.getByRole("button", { name: /^Spent/ })

  // A Task's details have neither.
  await task.click()
  await expect(card.getByText("You said: read one")).toBeVisible()
  await expect(beside).toBeVisible()
  await expect(beside.getByText("Hears")).toHaveCount(0)
  await expect(beside.getByText("Spent")).toHaveCount(0)

  // The main Arc's say it hears every Project, which is all there is.
  await sidebar.locator(`[data-arc="${chief}"]`).click()
  await expect(beside.getByRole("region", { name: "Hears" })).toContainText(
    "Every Project"
  )
  await expect(hears).toHaveCount(0)

  // A narrower one's name them, and what it spent, first.
  await sidebar.locator("[data-arc-fold]").click()
  await sidebar.locator(`[data-arc="${lead}"]`).click()
  await expect(hears).toHaveText("Hears2 Projects")
  await expect(spent).toHaveText("Spent$0.25 this session")
  await expect(beside.getByRole("listitem").getByText("site")).toBeVisible()
  await expect(
    beside.getByText("26% of the context used: 52K of 200K tokens")
  ).toBeVisible()
  // Told to hear one alone, it says so at once, and both again.
  call("agents.make_arc", { task: lead, arc: true, hears: [site] })
  await expect(beside.getByRole("region", { name: "Hears" })).toHaveText(
    /^Hears\w?site$/
  )
  call("agents.make_arc", { task: lead, arc: true, hears: [banda, site] })
  await expect(hears).toHaveText("Hears2 Projects")
  const heads = beside.locator("[data-section-head]")
  await expect(heads.first()).toContainText("Hears")
  await expect(heads.nth(1)).toContainText("Spent")
  await leaveSidebar(page)
  await pictures(window, "next-arc-details")

  // Its machine goes: one line under what it said last, and each message
  // written meanwhile counts in it.
  // The other Arc's card, hidden, has a line of its own.
  const line = card.locator("[data-arc-away]:visible")
  await expect(line).toHaveCount(0)
  arc.blackhole(true)
  // Two of the page's pings unanswered, each 15 s apart (`PING`), at a
  // door, where no ssh ends the link sooner.
  await expect(line).toHaveText(/^steps lead away since \d\d:\d\d$/, {
    timeout: 60_000,
  })
  const box = card.getByRole("textbox", { name: "Message to Fake AI" })
  await box.fill("back again")
  await box.press("Enter")
  await expect(line).toHaveText(/^steps lead away since \d\d:\d\d · 1 waiting$/)
  // The line names the machine, so the composer says only what becomes
  // of the words (#3911).
  await expect(box).toHaveAttribute(
    "aria-placeholder",
    "Yours goes when it is back."
  )
  // Said once (#3911): the pill keeps the machine, and leaves the count,
  // all the Arc's, to the line.
  const pill = card.locator("[data-machine-pill]:visible")
  await expect(pill).toContainText("away")
  await expect(pill).not.toContainText("waiting")
  const said = card.getByText("back again")
  expect((await line.boundingBox())!.y).toBeLessThan(
    (await said.boundingBox())!.y
  )
  await leaveSidebar(page)
  await pictures(window, "next-arc-away")

  // Its details, shown anew meanwhile, say what it hears all the same:
  // the list says it, which the window keeps (#3912).
  const button = card.getByRole("button", { name: "Task details" })
  await button.click()
  await expect(beside).toHaveCount(0)
  await button.click()
  await expect(hears).toHaveText("Hears2 Projects")

  // Back, it is gone, and what waited went: the fake agent answers with
  // all it was sent, the note that it is an Arc first.
  arc.blackhole(false)
  await expect(line).toHaveCount(0, { timeout: 90_000 })
  await expect(card.getByText(/^You said: Since your last turn/)).toBeVisible()
  await expect(card.getByRole("list", { name: "Waiting for arc" })).toHaveCount(
    0
  )
})
