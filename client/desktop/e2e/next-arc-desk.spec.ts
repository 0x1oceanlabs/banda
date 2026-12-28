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
  const details = page.getByRole("button", { name: "Desk" })
  const forYou = page.locator('[data-section="agents.desk.for-you"]')

  // With nothing on it, the Arc has no desk and its line no number.
  await line.click()
  await expect(line.locator("[data-arc-count]")).toHaveCount(0)
  await expect(forYou).toHaveCount(0)

  // What the line's number says, 0 with none, and how many rows "For
  // you" has. The fake Arc may ask a Question of its own as the news of
  // its Task wakes it, so the test holds that the numbers agree, not
  // what they are.
  const count = line.locator("[data-arc-count]")
  const onLine = async () =>
    (await count.count()) ? Number(await count.innerText()) : 0
  const rows = forYou.getByRole("listitem")
  const led = forYou.getByText("ask", { exact: true })

  // A Task it leads asks: it waits, said by one number in three places.
  const sent = await agentCalls(arc, "send", { harness: "fake", text: "ask" })
  expect(sent.isError).toBeFalsy()
  await expect(count).toBeVisible()
  await expect(line.locator("[data-arc-calls]")).toHaveCount(0)
  // At its head while the side panel is hidden: shown, it has the desk.
  // By its key: a toast may lie over it.
  await page.getByRole("button", { name: "Hide the side panel" }).press("Enter")
  await expect
    .poll(
      async () =>
        Number(await details.locator("[data-for-you]").innerText()) -
        (await onLine())
    )
    .toBe(0)
  await page.getByRole("button", { name: "Show the side panel" }).press("Enter")
  await page.getByRole("tab", { name: "Task details" }).click()
  await expect(led).toHaveCount(1)
  await expect.poll(async () => (await rows.count()) - (await onLine())).toBe(0)
  await expect(forYou.getByRole("button", { name: /^For you/ })).toContainText(
    String(await onLine())
  )

  // Its row leads to the Task, where the Question is answered: it
  // leaves the desk and the line's number at once.
  await led.click()
  const task = page.getByRole("region", { name: "ask", exact: true })
  await task.getByRole("button", { name: "Allow", exact: true }).click()
  await page.getByRole("tab", { name: "Task details" }).click()
  await expect(led).toHaveCount(0)
  await expect.poll(async () => (await rows.count()) - (await onLine())).toBe(0)
})
