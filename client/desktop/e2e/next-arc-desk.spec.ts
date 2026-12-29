/**
 * An Arc's desk in the new window (#5598): what waits for its Person is
 * counted once. A Task it leads asks, and the one number is over "For
 * you" on its desk and on the desk's button at its head; answered in the
 * Task, it leaves them both at once. The Arc's line in the sidebar has no
 * number, and doesn't call for it: the Task's own row does.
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

test("an Arc's desk counts once what waits for its Person, over For you and at its head, and an answer in the led Task takes it from both (#5598)", async () => {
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
  const details = page.getByRole("button", { name: "Desk" })
  const forYou = page.locator('[data-section="agents.desk.for-you"]')

  // With nothing on it, the Arc has no desk.
  await line.click()
  await expect(forYou).toHaveCount(0)

  // How many rows "For you" has. The fake Arc may ask a Question of its
  // own as the news of its Task wakes it, so the test holds that the
  // numbers agree, not what they are.
  const rows = forYou.getByRole("listitem")
  const led = forYou.getByText("ask", { exact: true })
  const over = forYou.getByRole("button", { name: /^For you/ })

  // A Task it leads asks: it waits, said by one number in two places.
  const sent = await agentCalls(arc, "send", { harness: "fake", text: "ask" })
  expect(sent.isError).toBeFalsy()
  await expect(
    sidebar
      .getByRole("option", { name: /^ask/ })
      .getByRole("img", { name: "Asks you" })
  ).toBeVisible()
  // At its head while the side panel is hidden: shown, it has the desk.
  // By its key: a toast may lie over it.
  await page.getByRole("button", { name: "Hide the side panel" }).press("Enter")
  const count = details.locator("[data-for-you]")
  await expect(count).toBeVisible()
  const atHead = await count.innerText()
  await page.getByRole("button", { name: "Show the side panel" }).press("Enter")
  await page.getByRole("tab", { name: "Task details" }).click()
  await expect(led).toHaveCount(1)
  await expect(over).toContainText(atHead)
  await expect(rows).toHaveCount(Number(atHead))

  // Its row leads to the Task, where the Question is answered: it
  // leaves the desk at once.
  await led.click()
  const task = page.getByRole("region", { name: "ask", exact: true })
  await task.getByRole("button", { name: "Allow", exact: true }).click()
  await page.getByRole("tab", { name: "Task details" }).click()
  await expect(led).toHaveCount(0)
})
