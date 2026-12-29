/**
 * What an Arc's chat says of it in the new window (#3889, #5597): the
 * Projects it hears and what it spent, under its message box's ⋯, and,
 * while its machine is away, its head and one quiet line under what it
 * said last. Its pictures are `next-arc-away-*.png`, wide and narrow, in
 * the dark and the light.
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

test("an Arc's message box says under its ⋯ what it hears and what it spent, a Task's does not; while its machine is away its head says since when, and one line under its chat how many messages wait (#3889, #5597)", async () => {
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
  // What it hears and what it spent are under its message box's ⋯ (#5597).
  const more = card.getByRole("button", { name: "Mode, account and model" })
  // The other Arc's, shut, is kept there too.
  const about = page.locator('[aria-label="About this Arc"]:visible')
  const says = card.locator("header [data-head-mark=arc]:visible")
  const closed = async () => {
    await page.keyboard.press("Escape")
    await expect(about).toBeHidden()
  }

  // A Task's foot has no ⋯, and none of it.
  await task.click()
  await expect(card.getByText("You said: read one")).toBeVisible()
  await expect(more).toHaveCount(0)

  // The main Arc hears every Project.
  await sidebar.locator(`[data-arc="${chief}"]`).click()
  await more.click()
  await expect(about).toContainText("HearsEvery Project")
  await closed()

  // A narrower one's are named, with what it spent.
  await sidebar.locator("[data-arc-fold]").click()
  await sidebar.locator(`[data-arc="${lead}"]`).click()
  await expect(says).toHaveAttribute("title", "Here")
  await more.click()
  await expect(about).toContainText("Hearsbanda, site")
  await expect(about).toContainText("Spent$0.25 this session")
  await expect(about).toContainText("Context26% used")
  // Told to hear one alone, it says so at once, and both again.
  call("agents.make_arc", { task: lead, arc: true, hears: [site] })
  await expect(about).toContainText("Hearssite")
  call("agents.make_arc", { task: lead, arc: true, hears: [banda, site] })
  await expect(about).toContainText("Hearsbanda, site")
  await closed()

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
  // So does its head, in place of how it stood.
  await expect(says).toHaveAttribute("title", /^Away since \d\d:\d\d$/)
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

  // What it hears is known all the same: the list says it, which the
  // window keeps (#3912).
  await more.click()
  await expect(about).toContainText("Hearsbanda, site")
  await closed()

  // Back, it is gone, and what waited went: the fake agent answers with
  // all it was sent, the note that it is an Arc first.
  arc.blackhole(false)
  await expect(line).toHaveCount(0, { timeout: 90_000 })
  await expect(says).not.toHaveAttribute("title", /Away/)
  await expect(card.getByText(/^You said: Since your last turn/)).toBeVisible()
  await expect(card.getByRole("list", { name: "Waiting for arc" })).toHaveCount(
    0
  )
})
