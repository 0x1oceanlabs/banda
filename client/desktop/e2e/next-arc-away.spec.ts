/**
 * What an Arc's chat says of it in the new window while its machine is
 * away (#3889, #5597): its head, and one quiet line under what it said
 * last. Its pictures are `next-arc-away-*.png`, wide and narrow, in the
 * dark and the light.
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

test("while an Arc's machine is away its head says since when, and one line under its chat how many messages wait (#3889, #5597)", async () => {
  test.setTimeout(180_000)
  arc = newArc()
  stopArc = await arc.start()
  const there = join(arc.code.arc, "banda")
  put(arc.disk(there), { "README.md": "banda\n" })
  const banda = JSON.parse(arc.banda("project", "add", there)).ok.id as string
  arc.send(banda, "steps lead")
  arc.send(banda, "chief")
  await expect
    .poll(() => arc!.states(banda).sort())
    .toEqual([
      ["chief", "done"],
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
  call("agents.make_arc", { task: chief, arc: true })
  await expect
    .poll(() => call("agents.arcs", {}))
    .toEqual([expect.objectContaining({ task: chief })])
  call("agents.make_arc", { task: lead, arc: true })

  window = await withArc(arc)
  const { page } = window
  const sidebar = sidebarOf(page)
  await page.setViewportSize({ width: 1440, height: 900 })
  const card = page.locator("[data-next-card]")
  const says = card.locator("header [data-head-mark=arc]:visible")
  await sidebar.locator(`[data-arc="${lead}"]`).click()
  await expect(says).toHaveAttribute("title", "Here")

  // Its machine goes: one line under what it said last, and each message
  // written meanwhile counts in it.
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
  // Its details say as of when they are, and what it hears is only said
  // (#5769).
  const details = card.getByRole("complementary", { name: "Details" })
  await expect(details).toContainText(/^As it was at \d\d:\d\d/)
  await expect(details.getByText("Hears")).toBeVisible()
  await expect(details.getByRole("button", { name: /^Hears/ })).toHaveCount(0)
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

  // Back, it is gone, and what waited went: the fake agent answers with
  // all it was sent, the note that it is an Arc first.
  arc.blackhole(false)
  await expect(line).toHaveCount(0, { timeout: 90_000 })
  await expect(says).not.toHaveAttribute("title", /Away/)
  await expect(details.getByText(/^As it was/)).toHaveCount(0)
  await expect(card.getByText(/^You said: Since your last turn/)).toBeVisible()
  await expect(card.getByRole("list", { name: "Waiting for arc" })).toHaveCount(
    0
  )
})
