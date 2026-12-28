/**
 * An Arc's pause (#5644): its turn that a usage limit stopped says in one
 * line when it goes on; its words go on now, and its chevron opens to every
 * way there is. What its Person writes into its work stands paler till the
 * Arc comes to it. Its pictures are `next-arc-pause-*.png`.
 */
import { readFileSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { expect, test } from "@playwright/test"
import {
  addWork,
  call,
  leaveSidebar,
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

test("an Arc stopped by its limit says when it goes on in one line, and a message it has not read is paler (#5644)", async () => {
  window = await startWindow()
  const { page } = window
  await addWork(window)
  await send(window, "banda arc")
  const arc = threadNamed(window, "banda arc")!.id
  call(window, "agents.make_arc", { task: arc, arc: true })
  const sidebar = sidebarOf(page)
  await sidebar.locator("[data-arc]").click()
  await leaveSidebar(page)
  const card = page.locator("[data-next-card]")
  const field = card.getByRole("textbox", { name: "Message to Fake AI" })
  const say = async (words: string) => {
    await field.fill(words)
    await field.press("Enter")
  }

  // Written into its work: paler, and it says when it is read.
  await say("pages 1")
  await expect
    .poll(() => threadNamed(window!, "banda arc")?.latest?.state)
    .toBe("running")
  await say("read the rent too")
  const unread = card.getByText("Reads it after this step")
  await expect(card.getByText("read the rent too")).toBeVisible()
  await expect(unread).toBeAttached()
  await pictures(window, "next-arc-pause-unread")
  writeFileSync(join(window.dir, "root", "Work", "go"), "")
  await expect(unread).toHaveCount(0)

  // Its limit: the card first, and one line once it goes on by itself.
  await say("limit")
  const until = card.getByRole("button", { name: /^Wait until / })
  await expect(until).toBeVisible({ timeout: 30_000 })
  await until.click()
  // Put off, it leaves the front, as any Task does.
  await expect(card.getByText("Nothing open")).toBeVisible()
  await sidebar.locator("[data-arc]").click()
  await leaveSidebar(page)
  // No other account has room: nothing to go on with now, and its chevron
  // alone opens the rest, by keys too, in grey.
  const row = card.getByText(
    /^Paused until (\S+ )?\d\d:\d\d · goes on by itself$/
  )
  await expect(row).toBeVisible()
  await expect(card.getByText("Go on now")).toHaveCount(0)
  const limit = card.getByRole("group", { name: /^Waiting for .* reset/ })
  await expect(limit).toHaveCount(0)
  await pictures(window, "next-arc-pause", [1440, 728, 390])
  const ways = card.getByRole("button", { name: "Ways to go on" })
  await ways.focus()
  await page.keyboard.press("Enter")
  await expect(limit).toBeVisible()
  await pictures(window, "next-arc-pause-open")
  await ways.press("Enter")
  await expect(limit).toHaveCount(0)
})

test("Go on now, in the line of an Arc's pause, goes on at once on another account (#5644)", async () => {
  window = await startWindow()
  const { page } = window
  await addWork(window)
  // Two accounts of one Harness, which share its sessions.
  const list = join(window.dir, "config/harnesses.toml")
  const fake = readFileSync(list, "utf8")
  const account = (id: string, name: string, more = "") =>
    fake.replace('"fake"', `"${id}"`).replace('"Fake AI"', `"${name}"`) + more
  writeFileSync(
    list,
    account("claude", "Personal") +
      account("claude-work", "Work", 'of = "claude"\n')
  )
  const latest = () => threadNamed(window!, "limit")?.latest
  await expect
    .poll(() => window!.banda("call", "harnesses.list"))
    .toContain("claude-work")
  call(window, "agents.send", {
    harness: "claude",
    text: "limit",
    settings: null,
  })
  await expect.poll(() => latest()?.state).toBe("failed")
  const arc = threadNamed(window, "limit")!.id
  call(window, "agents.make_arc", { task: arc, arc: true })
  const sidebar = sidebarOf(page)
  await sidebar.locator("[data-arc]").click()
  const card = page.locator("[data-next-card]")
  await card.getByRole("button", { name: /^Wait until / }).click()
  await expect(card.getByText("Nothing open")).toBeVisible()
  await sidebar.locator("[data-arc]").click()
  await leaveSidebar(page)

  const go = card.getByRole("button", { name: "Go on now with Work" })
  await expect(go).toBeVisible()
  await expect(go).toHaveText("Go on now")
  await pictures(window, "next-arc-pause-go", [1440, 728, 390])
  const ways = card.getByRole("button", { name: "Ways to go on" })
  const limit = card.getByRole("group", { name: /^Waiting for Personal's/ })
  await ways.click()
  await expect(limit).toBeVisible()
  await pictures(window, "next-arc-pause-go-open")
  await ways.click()
  await expect(limit).toHaveCount(0)
  const stopped = latest()!.turn
  await go.click()
  await expect.poll(() => latest()?.turn).not.toBe(stopped)
  await expect(
    card.getByRole("textbox", { name: "Message to Work" })
  ).toBeVisible()
})
