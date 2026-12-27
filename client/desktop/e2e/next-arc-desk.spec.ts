/**
 * An Arc's desk in the new window (#5598): what waits for its Person is
 * counted once. A Task it leads asks, and the one number is on the Arc's
 * line in the sidebar, over "For you" on its desk and on the desk's
 * button at its head; answered in the Task, it leaves them all at once.
 * An Arc nobody gave anything has no desk.
 */
import { expect, test } from "@playwright/test"
import {
  addWork,
  agentCalls,
  call,
  passOf,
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

test("an Arc's desk counts once what waits for its Person, in its line, over For you and at its head, and an answer in the led Task takes it from all three (#5598)", async () => {
  window = await startWindow()
  await addWork(window)
  await send(window, "banda arc")
  const arc = { dir: await passOf(window) }
  call(window, "agents.make_arc", {
    task: threadNamed(window, "banda arc")!.id,
    arc: true,
  })
  const { page } = window
  const sidebar = sidebarOf(page)
  const line = sidebar.locator("[data-arc]")
  const details = page.getByRole("button", { name: "Task details" })
  const forYou = page.locator('[data-section="agents.desk.for-you"]')

  // With nothing on it, the Arc has no desk and its line no number.
  await line.click()
  await expect(line.locator("[data-arc-count]")).toHaveCount(0)
  await expect(forYou).toHaveCount(0)

  // A Task it leads asks: one thing waits, said by one number.
  const sent = await agentCalls(arc, "send", { harness: "fake", text: "ask" })
  expect(sent.isError).toBeFalsy()
  await expect(line.locator("[data-arc-count]")).toHaveText("1")
  await expect(line.locator("[data-arc-calls]")).toHaveCount(0)
  await expect(details.locator("[data-for-you]")).toHaveText("1")
  await page.getByRole("tab", { name: "Task details" }).click()
  await expect(forYou.getByRole("listitem")).toHaveCount(1)
  await expect(forYou.getByRole("button", { name: /^For you/ })).toContainText(
    "1"
  )
  await expect(page.locator('[data-section="agents.desk.on-it"]')).toHaveCount(
    0
  )

  // Its row leads to the Task, where the Question is answered; the desk
  // stays, and says that nothing is needed.
  await forYou.getByRole("listitem").getByRole("button").click()
  await page.getByRole("button", { name: "Allow", exact: true }).first().click()
  await expect(line.locator("[data-arc-count]")).toHaveCount(0)
  await expect(details.locator("[data-for-you]")).toHaveCount(0)
  await page.getByRole("tab", { name: "Task details" }).click()
  await expect(forYou).toContainText("Nothing needed.")
  await expect(forYou.getByRole("listitem")).toHaveCount(0)
})
