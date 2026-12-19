/**
 * A Task whose Agent said what it does as its wait ends (#3446): its card
 * says "Waits:" and those words on line 2, the whole in its tip; one that
 * said none says "Waits on" as before. Its pictures are
 * `next-waits-words-*.png`.
 */
import { expect, test } from "@playwright/test"
import {
  agentCalls,
  firstThread,
  leaveSidebar,
  passOf,
  pictures,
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

test("a Task whose Agent said what it does as its wait ends says Waits: and those words, whole in its tip; one with no words says Waits on (#3446)", async () => {
  window = await startWindow({ old: true })
  const shown = window
  const { page } = shown
  await firstThread(page)
  await send(shown, "Review the release")
  await send(shown, "Ship the release")
  const ships = { dir: await passOf(shown) }
  await send(shown, "Tidy the docs")
  const tidies = { dir: await passOf(shown) }
  const review = threadNamed(shown, "Review the release")!.id
  const waits = async (by: { dir: string }, args: object) => {
    const said = await agentCalls(by, "wait", { thread: review, ...args })
    expect(said.isError).toBeFalsy()
  }
  await waits(ships, { to: "merge it and tell you" })
  await waits(tidies, {})
  shown.banda("act", "window.next")

  const sidebar = sidebarOf(page)
  const ship = sidebar.getByRole("option", { name: /^Ship the release/ })
  await expect(ship).toContainText("Waits:")
  await expect(ship).toContainText("merge it and tell you")
  await expect(ship).toHaveAccessibleDescription(/Waits: merge it and tell you/)
  // With no words, one line as before, heard as waiting on.
  await expect(
    sidebar.getByRole("option", { name: /^Tidy the docs, Waits on/ })
  ).not.toContainText("Waits:")
  await leaveSidebar(page)
  await pictures(shown, "next-waits-words")
})
