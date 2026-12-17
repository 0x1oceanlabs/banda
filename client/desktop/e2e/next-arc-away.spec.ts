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
  await expect
    .poll(() => arc!.states(banda).sort())
    .toEqual([
      ["steps lead", "done"],
      ["read one", "done"],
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
  const lead = call("agents.tasks", {}).tasks.find(
    ({ title }: { title: string }) => title === "steps lead"
  )
  call("agents.make_arc", { task: lead.id, arc: true, hears: [banda, site] })

  window = await withArc(arc)
  const { page } = window
  const sidebar = sidebarOf(page)
  const task = sidebar.getByRole("option", { name: /^read one,/ })
  await expect(task).toBeVisible()
  window.banda("act", "window.next")
  await page.setViewportSize({ width: 1440, height: 900 })
  const card = page.locator("[data-next-card]")
  const beside = card.getByRole("complementary", { name: "Task details" })
  const hears = beside.getByRole("button", { name: /^Hears/ })
  const spent = beside.getByRole("button", { name: /^Spent/ })

  // A Task's details have neither.
  await task.click()
  await expect(card.getByText("You said: read one")).toBeVisible()
  await expect(hears).toHaveCount(0)
  await expect(spent).toHaveCount(0)

  // An Arc's have both, first, and each folds to its sum.
  await sidebar.locator("[data-arc]").click()
  await expect(hears).toHaveText("Hears2 Projects")
  await expect(spent).toHaveText("Spent$0.25 this session")
  await expect(beside.getByRole("listitem").getByText("site")).toBeVisible()
  await expect(
    beside.getByText("26% of the context used: 52K of 200K tokens")
  ).toBeVisible()
  const heads = beside.locator("[data-section-head]")
  await expect(heads.first()).toContainText("Hears")
  await expect(heads.nth(1)).toContainText("Spent")
  await leaveSidebar(page)
  await pictures(window, "next-arc-details")

  // Its machine goes: one line under what it said last, and each message
  // written meanwhile counts in it.
  const line = card.locator("[data-arc-away]")
  await expect(line).toHaveCount(0)
  arc.blackhole(true)
  await expect(line).toHaveText(/^steps lead away since \d\d:\d\d$/, {
    timeout: 30_000,
  })
  const box = card.getByRole("textbox", { name: "Message to Fake AI" })
  await box.fill("back again")
  await box.press("Enter")
  await expect(line).toHaveText(/^steps lead away since \d\d:\d\d · 1 waiting$/)
  const said = card.getByText("back again")
  expect((await line.boundingBox())!.y).toBeLessThan(
    (await said.boundingBox())!.y
  )
  await leaveSidebar(page)
  await pictures(window, "next-arc-away")

  // Back, it is gone, and what waited went.
  arc.blackhole(false)
  await expect(card.getByText("You said: back again")).toBeVisible({
    timeout: 30_000,
  })
  await expect(line).toHaveCount(0)
})
