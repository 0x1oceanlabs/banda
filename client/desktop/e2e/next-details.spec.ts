/**
 * The Task's details in the new window (#3822): each part a section with
 * its name, its sum and a fold, which is the same for every Task, beside
 * the messages and in the side panel. There they are a tab as any other,
 * shown or hidden in one way wherever they stand (#5717). Its pictures
 * are `next-details-*.png`, in the dark and the light.
 */
import { execFileSync } from "node:child_process"
import { existsSync, readFileSync, rmSync, writeFileSync } from "node:fs"
import { join, resolve } from "node:path"
import { expect, test } from "@playwright/test"
import { fakeGh } from "./gh"
import {
  addWork,
  call,
  cardTask,
  cardTab,
  git,
  GLASS,
  openBeside,
  startWindow,
  tasksOf,
  wallpaper,
  type Window,
} from "./window"

let window: Window
test.afterEach(async () => window?.close())

/** What the shell of the Task's own session is handed for `banda`, as the
 * fake agent told it in `shells`; none before a session of a Task's. */
const handed = (shells: string): Record<string, string> | null =>
  existsSync(shells) ? JSON.parse(readFileSync(shells, "utf8")).session : null

/** Keeps `steps` as the Plan of the Task whose shell has `own`, as its
 * Agent does: no one else keeps a Plan. */
function plan(own: Record<string, string>, steps: object[]) {
  const env = { PATH: process.env.PATH, ...own }
  const banda = resolve(import.meta.dirname, "../../../target/debug/banda")
  execFileSync(
    banda,
    ["call", "agents.plan", "--params", JSON.stringify({ steps })],
    { env, encoding: "utf8" }
  )
}

/** The window's picture, in the light and the dark. */
async function shoot(name: string) {
  const { page, dir } = window
  wallpaper(dir)
  for (const mode of ["light", "dark"] as const) {
    writeFileSync(
      join(dir, "config/look.toml"),
      `mode = "${mode}"\n${GLASS}[motion]\noff = true\n`
    )
    const html = expect(page.locator("html"))
    await (mode === "dark" ? html : html.not).toHaveClass(/\bdark\b/)
    // The desk's picture paints a frame after the look comes.
    await page.waitForTimeout(250)
    await page.screenshot({
      path: `test-results/next-details-${name}-${mode}.png`,
    })
  }
}

test("the Task's details are sections that fold to their sum, for every Task, beside the messages and in the side panel (#3822)", async () => {
  const shells = test.info().outputPath("shells.json")
  window = await startWindow({ env: { FAKE_AGENT_SHELLS: shells } })
  const { page, dir } = window
  await addWork(window)
  const folder = join(dir, "root", "Work")
  git(folder, "init", "-q", "-b", "main")
  writeFileSync(join(folder, "app.ts"), "export const a = 1\n")
  git(folder, "add", "-A")
  git(folder, "commit", "-qm", "First")
  const { card } = await cardTask(window)
  // Kept at once: a session for its title writes over it.
  let own: Record<string, string> | null = null
  await expect.poll(() => (own ??= handed(shells))).not.toBeNull()
  await page.setViewportSize({ width: 1440, height: 900 })

  const beside = card.getByRole("complementary", { name: "Details" })
  const changes = beside.getByRole("button", { name: /^Changes/ })
  // With nothing changed the branch is said once: by its row while open,
  // by the sum while folded.
  await expect(changes).toHaveText("Changesno changes")
  const branch = beside.getByRole("button", { name: "main", exact: true })
  await expect(branch).toBeVisible()
  await changes.click()
  await expect(changes).toHaveText("Changesmain · no changes")
  await expect(branch).toHaveCount(0)
  // A long branch is cut short, and "no changes" stays in the head.
  git(folder, "switch", "-qc", `banda/${"a-long-name-".repeat(6)}end`)
  await expect(changes).toContainText("end · no changes")
  const none = changes.getByText("no changes")
  expect((await none.boundingBox())!.height).toBeLessThan(28)
  const head = (await changes.boundingBox())!
  const said = (await none.boundingBox())!
  expect(said.x + said.width).toBeLessThanOrEqual(head.x + head.width)
  // A new file with no lines in it is a change still.
  writeFileSync(join(folder, "empty"), "")
  await expect(changes).toHaveText("Changes1 file")
  rmSync(join(folder, "empty"))
  git(folder, "switch", "-q", "main")
  await expect(changes).toHaveText("Changesmain · no changes")
  await changes.click()

  // What the session read is not in it, and with no Plan no section is.
  await expect(beside.getByText("Read as it started")).toHaveCount(0)
  await expect(beside.getByRole("button", { name: /^Plan/ })).toHaveCount(0)

  writeFileSync(
    join(folder, "app.ts"),
    "export const a = 2\nexport const b = 3\n"
  )
  writeFileSync(join(folder, "new.ts"), "export const c = 4\n")
  await expect(changes).toHaveText(/^Changes\+3−1$/)
  plan(own!, [
    { text: "Read the notes", state: "done" },
    { text: "Build the page", state: "done" },
    { text: "Try it on both machines", state: "in_progress" },
    {
      text: "Say which name it has",
      state: "waits",
      needs: "Pick one of the two names",
    },
    { text: "Open the pull request", state: "pending" },
  ])
  const steps = beside.getByRole("button", { name: /^Plan/ })
  await expect(steps).toHaveText("Plan2 of 5")
  await expect(beside.getByText("Try it on both machines")).toBeVisible()
  await shoot("open")

  // It lies plain on the card, with no ground, edge or shadow of its own
  // (#5717), and it ends by the composer's bottom line however much it
  // holds.
  expect(
    await beside.evaluate((element) => {
      const { backgroundColor, borderTopWidth, boxShadow } =
        getComputedStyle(element)
      return { backgroundColor, borderTopWidth, boxShadow }
    })
  ).toEqual({
    backgroundColor: "rgba(0, 0, 0, 0)",
    borderTopWidth: "0px",
    boxShadow: "none",
  })
  const dock = card.locator("[data-chat] [data-slot=composer-box]")
  await page.setViewportSize({ width: 1440, height: 330 })
  const bottom = async (at: typeof dock) => {
    const box = (await at.boundingBox())!
    return box.y + box.height
  }
  await expect
    .poll(async () => (await bottom(beside)) - (await bottom(dock)))
    .toBeLessThanOrEqual(1)
  await beside.getByText("2 files").scrollIntoViewIfNeeded()
  await expect(beside.getByText("2 files")).toBeInViewport()
  await page.setViewportSize({ width: 1440, height: 900 })

  // Folded, each is one line, and stays so in the side panel.
  await steps.click()
  await changes.click()
  await expect(beside.getByText("Try it on both machines")).toHaveCount(0)
  await expect(steps).toHaveText("Plan2 of 5")
  await expect(steps).toHaveAttribute("aria-expanded", "false")
  await shoot("folded")

  // A key that asks for the branch opens its section for it alone.
  await composerIn(card).click()
  await page.keyboard.press("Alt+Shift+KeyG")
  await expect(page.getByPlaceholder(/branch/i)).toBeVisible()
  await page.keyboard.press("Escape")
  await expect(changes).toHaveAttribute("aria-expanded", "false")

  // Its row opens the Diff beside, and the details go to the panel as
  // they were left.
  await changes.click()
  await beside.getByRole("button", { name: /^2 files/ }).click()
  await card.getByRole("tab", { name: "Details" }).click()
  const panel = card.getByRole("tabpanel", { name: "Details" })
  await expect(panel.getByRole("button", { name: /^Plan/ })).toHaveAttribute(
    "aria-expanded",
    "false"
  )
  await expect(panel.getByText("2 files")).toBeVisible()
  await shoot("panel")
})

test("the pull requests a Task links are a section of its details, and a row opens its Pane beside (#3827)", async () => {
  const title = "PR 42 " + "with a long title ".repeat(6).trim()
  const bin = fakeGh(
    { 41: "RUNNING", 42: "FAILURE", 43: "MERGED" },
    { 42: title }
  )
  window = await startWindow({
    env: { PATH: `${bin}:${process.env.PATH ?? ""}` },
  })
  const { page } = window
  const { card } = await cardTask(window)
  await page.setViewportSize({ width: 1440, height: 900 })
  const beside = card.getByRole("complementary", { name: "Details" })
  const head = beside.getByRole("button", { name: /^Pull request/ })
  await expect(
    beside.getByRole("button", { name: /^Changes|^Init/ }).first()
  ).toBeVisible()
  await expect(head).toHaveCount(0)

  const thread = tasksOf(window)[0]!.id
  const link = (number: number) =>
    call(window, "pulls.link", {
      pull: `https://github.com/o/r/pull/${number}`,
      thread,
    })
  link(41)
  await expect(head).toHaveText("Pull request1 running")
  await head.click()
  await expect(head).toHaveText("Pull request#41 · 1 running")
  await head.click()
  await shoot("pull")
  link(42)
  link(43)
  await expect(head).toHaveText("Pull requests2 open")
  const rows = beside.getByRole("button", { name: /^PR \d+/ })
  await expect(rows).toHaveCount(3)
  await expect(rows.nth(0)).toHaveAccessibleName(
    /#42 · checks failed · Your turn/
  )
  await expect(rows.nth(1)).toHaveAccessibleName(/#41 · checks running/)
  await expect(rows.nth(2)).toHaveAccessibleName(/#43 · merged/)
  // A long title gives way to the number and whose turn it is.
  const failed = rows.first()
  await expect(failed).toHaveAttribute("title", new RegExp(title))
  await expect(failed.getByText("Your turn")).toBeVisible()
  const number = await failed.getByText("#42").boundingBox()
  const box = await failed.boundingBox()
  expect(number!.x + number!.width).toBeLessThanOrEqual(box!.x + box!.width)
  expect(box!.height).toBe((await rows.nth(1).boundingBox())!.height)
  await head.click()
  await expect(head).toHaveText(
    "Pull requests2 open · 1 failed, #42 checks failed"
  )
  await head.click()
  await shoot("pulls")
  await beside.getByRole("button", { name: /^PR 41/ }).click()
  await expect(card.getByRole("tab", { name: /#41/ })).toBeVisible()
  await page.getByRole("tab", { name: "Checks" }).click()
  await expect(page.getByRole("tab", { name: "Checks" })).toHaveAttribute(
    "aria-selected",
    "true"
  )
})

test("the Person puts the sections in order and hides them, for every Task: by ⋯, by a drag, and in Edit details (#3835)", async () => {
  const bin = fakeGh({ 41: "RUNNING" })
  const shells = test.info().outputPath("shells.json")
  window = await startWindow({
    env: {
      PATH: `${bin}:${process.env.PATH ?? ""}`,
      FAKE_AGENT_SHELLS: shells,
    },
  })
  const { page, dir } = window
  await addWork(window)
  const folder = join(dir, "root", "Work")
  git(folder, "init", "-q", "-b", "main")
  writeFileSync(join(folder, "app.ts"), "export const a = 1\n")
  const { card } = await cardTask(window)
  let own: Record<string, string> | null = null
  await expect.poll(() => (own ??= handed(shells))).not.toBeNull()
  plan(own!, [
    { text: "Read the notes", state: "done" },
    { text: "Build the page", state: "in_progress" },
  ])
  call(window, "pulls.link", {
    pull: "https://github.com/o/r/pull/41",
    thread: tasksOf(window)[0]!.id,
  })
  await page.setViewportSize({ width: 1440, height: 900 })
  const beside = card.getByRole("complementary", { name: "Details" })
  const at = (id: string) => beside.locator(`[data-section="${id}"]`)
  const head = (id: string) => at(id).locator("[data-section-head]")
  const order = () =>
    beside
      .locator("[data-section]:not(:empty)")
      .evaluateAll((all) => all.map((one) => one.getAttribute("data-section")))
  const file = () => {
    const path = join(dir, "config/agents.toml")
    return existsSync(path) ? readFileSync(path, "utf8") : ""
  }
  const [PLAN, GIT, PULLS] = ["agents.plan", "git.branch", "pulls.linked"]
  await expect.poll(order).toEqual([PLAN, GIT, PULLS])

  // ⋯ stands in the head under the pointer, and takes no room else.
  const more = beside.getByRole("button", { name: "Hide or move Changes" })
  await expect(more.locator("..")).toHaveCSS("opacity", "0")
  await head(GIT).hover()
  await expect(more.locator("..")).toHaveCSS("opacity", "1")
  await more.click()
  await shoot("more")
  await page.getByRole("menuitem", { name: "Move up" }).click()
  await expect.poll(order).toEqual([GIT, PLAN, PULLS])
  await expect
    .poll(file)
    .toContain('order = ["git.branch", "agents.plan", "pulls.linked"]')
  // The first one goes no higher.
  await head(GIT).hover()
  await more.click()
  await expect(page.getByRole("menuitem", { name: "Move up" })).toBeDisabled()
  await page.getByRole("menuitem", { name: "Hide Changes" }).click()
  await expect.poll(order).toEqual([PLAN, PULLS])
  await expect.poll(file).toContain('hidden = ["git.branch"]')
  // The focus stays in the card, as ⋯ has gone with its section.
  await expect(beside.locator(":focus")).toHaveCount(1)

  // A key that asks for a hidden one's row shows it for that alone.
  await composerIn(card).click()
  await page.keyboard.press("Alt+Shift+KeyG")
  await expect(page.getByPlaceholder(/branch/i)).toBeVisible()
  await page.keyboard.press("Escape")
  await expect.poll(order).toEqual([PLAN, PULLS])

  // A right-click: every section is its head, the hidden one too.
  await beside.getByText("Build the page").click({ button: "right" })
  const done = beside.getByRole("button", { name: "Done", exact: true })
  await expect(done).toBeVisible()
  await expect(beside.getByText("Build the page")).toHaveCount(0)
  await expect.poll(order).toEqual([GIT, PLAN, PULLS])
  await expect(at(GIT)).toHaveCSS("opacity", "0.45")
  await shoot("edit")
  await beside.getByRole("button", { name: "Show Changes" }).click()
  await expect(at(GIT)).toHaveCSS("opacity", "1")
  await expect.poll(file).toContain("hidden = []")
  await page.keyboard.press("Escape")
  await expect(done).toHaveCount(0)
  await expect(beside.getByText("Build the page")).toBeVisible()

  // From ⋯ too, and Esc ends it there as well.
  await head(GIT).hover()
  await more.click()
  await page.getByRole("menuitem", { name: "Edit details…" }).click()
  await expect(done).toBeVisible()
  await expect(page.getByRole("menu")).toHaveCount(0)
  await page.keyboard.press("Escape")
  await expect(done).toHaveCount(0)

  // A press let go outside the card drags nothing.
  const from = (await head(PULLS).boundingBox())!
  await page.mouse.move(from.x + 40, from.y + 14)
  await page.mouse.down()
  await page.mouse.move(from.x - 200, from.y + 14)
  await page.mouse.up()
  await page.mouse.move(from.x + 40, from.y - 4, { steps: 4 })
  await expect(done).toHaveCount(0)

  // A slip of the pointer starts it and moves nothing, though the card
  // folds under it.
  const kept = file()
  await page.mouse.move(from.x + 40, from.y + 14)
  await page.mouse.down()
  await page.mouse.move(from.x + 40, from.y + 9)
  await expect(done).toBeVisible()
  await page.mouse.move(from.x + 40, from.y + 8)
  await page.mouse.up()
  await expect.poll(order).toEqual([GIT, PLAN, PULLS])
  // Esc with one held leaves it where it stood.
  const slid = (await head(PULLS).boundingBox())!
  await page.mouse.move(slid.x + 40, slid.y + 14)
  await page.mouse.down()
  await page.mouse.move(slid.x + 40, slid.y - 40, { steps: 6 })
  await expect.poll(order).not.toEqual([GIT, PLAN, PULLS])
  await page.keyboard.press("Escape")
  await expect(done).toHaveCount(0)
  await expect.poll(order).toEqual([GIT, PLAN, PULLS])
  await expect(at(PULLS)).toHaveCSS("transform", "none")
  await page.mouse.up()
  expect(file()).toBe(kept)

  // A head dragged starts Edit details, and the drag goes on.
  await page.mouse.move(from.x + 40, from.y + 14)
  await page.mouse.down()
  await page.mouse.move(from.x + 40, from.y, { steps: 4 })
  await expect(done).toBeVisible()
  // The card folded under the pointer, and the held one stays in it.
  const inside = async () => {
    const [held, whole] = [
      (await at(PULLS).boundingBox())!,
      (await beside.boundingBox())!,
    ]
    return held.y + held.height <= whole.y + whole.height + 1
  }
  await expect.poll(inside).toBe(true)
  const first = (await at(GIT).boundingBox())!
  await page.mouse.move(from.x + 44, first.y + 6, { steps: 8 })
  await expect.poll(order).toEqual([PULLS, GIT, PLAN])
  // The held one is under the pointer, where it was taken.
  const heldAt = (await at(PULLS).boundingBox())!
  expect(Math.abs(heldAt.y + 14 - (first.y + 6))).toBeLessThan(3)
  await shoot("drag")
  await page.mouse.up()
  await expect.poll(order).toEqual([PULLS, GIT, PLAN])
  await expect
    .poll(file)
    .toContain('order = ["pulls.linked", "git.branch", "agents.plan"]')
  await done.click()
  // The release folded nothing.
  await expect(beside.getByRole("button", { name: /^PR 41/ })).toBeVisible()

  // All hidden, it says so, and how to have them back.
  const hidden = [PLAN, GIT, PULLS].join(" ")
  window.banda(
    "act",
    "agents.details.arrange",
    "--args",
    JSON.stringify({ hidden })
  )
  await expect(beside).toHaveText("Some sections are hiddenEdit details")
  await shoot("none")
  await beside.getByRole("button", { name: "Edit details" }).click()
  await expect.poll(order).toEqual([PULLS, GIT, PLAN])
  await done.click()

  // Dragged past a hidden one, which shows only once the drag starts. The
  // Plan off, the card's button says its count.
  window.banda(
    "act",
    "agents.details.arrange",
    "--args",
    JSON.stringify({ hidden: GIT })
  )
  await expect.poll(order).toEqual([PULLS, PLAN])
  const plans = (await head(PLAN).boundingBox())!
  await page.mouse.move(plans.x + 40, plans.y + 14)
  await page.mouse.down()
  await page.mouse.move(plans.x + 40, plans.y, { steps: 4 })
  await expect.poll(order).toHaveLength(3)
  const past = (await at(GIT).boundingBox())!
  await page.mouse.move(plans.x + 44, past.y + 4, { steps: 8 })
  await expect.poll(order).toEqual([PULLS, PLAN, GIT])
  await page.mouse.up()
  await expect
    .poll(file)
    .toContain('order = ["pulls.linked", "agents.plan", "git.branch"]')
  const button = card.getByRole("button", {
    name: "Details",
    exact: true,
  })
  await expect(button).toHaveText("")
  window.banda(
    "act",
    "agents.details.arrange",
    "--args",
    JSON.stringify({ hidden: PLAN })
  )
  await expect(button).toHaveText("1/2")
  // A click leaves the focus where it was: the next key, Shift alone too,
  // draws no ring round the button (#5779).
  await button.click()
  await page.keyboard.press("Shift")
  await expect(button).not.toBeFocused()
})

test("the Task's details are a tab as any other: × closes it, Ctrl Shift T and the head's button bring it back, it is carried along its row, and hidden it stays hidden beside the messages and after a restart (#5717)", async () => {
  window = await startWindow()
  const { page, dir } = window
  await addWork(window)
  const folder = join(dir, "root", "Work")
  git(folder, "init", "-q", "-b", "main")
  writeFileSync(join(folder, "app.ts"), "export const a = 1\n")
  git(folder, "add", "-A")
  git(folder, "commit", "-qm", "First")
  const { card } = await cardTask(window)
  await page.setViewportSize({ width: 1440, height: 900 })

  // With no Pane beside it and room, they stand beside the messages.
  const beside = card.getByRole("complementary", { name: "Details" })
  await expect(beside.getByRole("button", { name: /^Changes/ })).toBeVisible()
  const row = card.locator("[data-tabs='0']")
  const names = () => row.locator("[data-tab-name]").allInnerTexts()
  const details = cardTab(page, "Details")
  const panel = card.getByRole("tabpanel", { name: "Details" })
  const close = card.getByRole("button", { name: "Close Details" })
  const button = card.getByRole("button", {
    name: "Details",
    exact: true,
  })

  // A Pane beside the Agent: they are a tab among the panel's, the first,
  // behind the Pane, with a × as the others have.
  await openBeside(page, "Files")
  await expect(beside).toHaveCount(0)
  await expect.poll(names).toEqual(["Details", "Work"])
  await expect(details).toHaveAttribute("aria-selected", "false")
  await details.hover()
  await expect(close).toBeVisible()
  await shoot("tab")

  // × closes it, and the Pane in front stays.
  await close.click()
  await expect.poll(names).toEqual(["Work"])
  await expect(cardTab(page, "Work")).toHaveAttribute("aria-selected", "true")
  // The key that brings a Pane back brings it back, in front; + says so.
  await card.getByRole("button", { name: "Open beside the Agent" }).click()
  await expect(
    page.getByRole("menuitem", { name: /Reopen Details/ })
  ).toBeVisible()
  await page.keyboard.press("Escape")
  await page.keyboard.press("Control+Shift+KeyT")
  await expect.poll(names).toEqual(["Details", "Work"])
  await expect(details).toHaveAttribute("aria-selected", "true")
  await expect(panel.getByRole("button", { name: /^Changes/ })).toBeVisible()
  await shoot("tab-front")

  // Beside the panel the head has no button for them (#5716): their
  // tab's × closes them and + brings them back; behind another tab, their
  // tab brings them to the front.
  await expect(button).toHaveCount(0)
  await details.hover()
  await close.click()
  await expect.poll(names).toEqual(["Work"])
  await card.getByRole("button", { name: "Open beside the Agent" }).click()
  await page.getByRole("menuitem", { name: /Reopen Details/ }).click()
  await expect(details).toHaveAttribute("aria-selected", "true")
  await cardTab(page, "Work").click()
  await expect(details).toHaveAttribute("aria-selected", "false")
  await details.click()
  await expect(details).toHaveAttribute("aria-selected", "true")
  // Its key closes them, and brings them back.
  await page.keyboard.press("Control+Shift+KeyB")
  await expect.poll(names).toEqual(["Work"])
  await page.keyboard.press("Control+Shift+KeyB")
  await expect(details).toHaveAttribute("aria-selected", "true")

  // Carried past the Pane's tab, it stands there, and a Pane opened after
  // stands after it.
  const carry = async (tab: typeof details, to: { x: number; y: number }) => {
    const from = (await tab.boundingBox())!
    await page.mouse.move(from.x + from.width / 2, from.y + from.height / 2)
    await page.mouse.down()
    await page.mouse.move(from.x + from.width / 2 + 12, to.y, { steps: 3 })
    await page.mouse.move(to.x, to.y, { steps: 8 })
    await page.mouse.up()
  }
  const files = (await cardTab(page, "Work").boundingBox())!
  await carry(details, {
    x: files.x + files.width + 40,
    y: files.y + files.height / 2,
  })
  await expect.poll(names).toEqual(["Work", "Details"])
  await openBeside(page, "Terminal")
  await expect.poll(async () => (await names()).length).toBe(3)
  expect((await names()).slice(0, 2)).toEqual(["Work", "Details"])
  // A Pane's tab carried first goes there among the Panes, and the
  // details' tab keeps the neighbour it had.
  const last = row.getByRole("tab").last()
  // The terminal's tab is named by its shell, once that runs.
  const term = "the terminal"
  const known = ["hello", "Details", "Work"]
  const tabs = async () =>
    (await names()).map((name) => (known.includes(name) ? name : term))
  const first = (await cardTab(page, "Work").boundingBox())!
  await carry(last, { x: first.x + 4, y: first.y + first.height / 2 })
  await expect.poll(tabs).toEqual([term, "Work", "Details"])
  await shoot("tab-carried")
  // Its place is the Task's to keep, as a Pane's tab's is: the page built
  // anew draws it there.
  await page.reload()
  await expect(card.getByRole("log")).toBeVisible()
  await expect.poll(tabs).toEqual([term, "Work", "Details"])

  // Closed, they are hidden wherever they would stand: the panel hidden,
  // nothing comes beside the messages, until the button shows them.
  await details.hover()
  await close.click()
  await expect.poll(tabs).toEqual([term, "Work"])
  await card.getByRole("button", { name: "Hide the side panel" }).click()
  await expect(row).toHaveCount(0)
  await expect(beside).toHaveCount(0)
  await button.click()
  await expect(beside.getByRole("button", { name: /^Changes/ })).toBeVisible()
  await button.click()
  await expect(beside).toHaveCount(0)
  // The Task keeps it: the page built anew draws none.
  await page.reload()
  await expect(card.getByRole("log")).toBeVisible()
  await expect(button).toBeVisible()
  await expect(beside).toHaveCount(0)
  await button.click()
  await expect(beside.getByRole("button", { name: /^Changes/ })).toBeVisible()

  // A card with room for one side: every Pane is a tab, the Thread first,
  // and the details are the tab after it, with no ×. Its tab shows them,
  // and the Thread's own tab the messages again.
  await page.setViewportSize({ width: 900, height: 800 })
  await expect(beside).toHaveCount(0)
  await expect.poll(tabs).toEqual(["hello", "Details", term, "Work"])
  await expect(close).toHaveCount(0)
  // The Thread's is as wide as its name, the others of one width (#5842).
  const [own, ...others] = await row
    .getByRole("tab")
    .evaluateAll((all) => all.map((tab) => tab.parentElement!.offsetWidth))
  expect(own).toBeLessThan(112)
  expect(others).toEqual([160, 160, 160])
  // No tab is carried there: none can be dropped among them.
  await expect(row.locator("[data-carries], [data-details]")).toHaveCount(0)
  await details.click()
  await expect(details).toHaveAttribute("aria-selected", "true")
  await expect(panel.getByRole("button", { name: /^Changes/ })).toBeVisible()
  await shoot("tab-narrow")
  await cardTab(page, "hello").click()
  await expect(details).toHaveAttribute("aria-selected", "false")

  // The row is the card's one head there (#5716): the Task's tab has its
  // Mark and names it, and its own head is not drawn. With no list beside
  // it, the way back is first, and a tab not in front is its sign alone.
  await page.setViewportSize({ width: 390, height: 844 })
  await expect(card.locator("[data-form=lead]")).toBeHidden()
  await expect(cardTab(page, "hello").locator("svg").first()).toBeVisible()
  const wide = () =>
    row.getByRole("tab").evaluateAll((all) =>
      all.map((tab) => {
        const { width } = tab.getBoundingClientRect()
        return width > 32 ? tab.textContent!.replace(/^z+/, "") : ""
      })
    )
  await expect.poll(wide).toEqual(["hello", "", "", ""])
  const way = card.getByRole("button", { name: /^Back to the list/ })
  expect((await way.locator("svg").boundingBox())!.x).toBeCloseTo(16, 0)
  await cardTab(page, "Work").click()
  await expect.poll(wide).toEqual(["", "", "", "Work"])
  await shoot("tab-alone")
  // Renamed by its key, the Task has the title's field, and the row alone
  // after.
  await cardTab(page, "hello").click()
  await card.getByRole("textbox", { name: "Message to Fake AI" }).click()
  await page.keyboard.press("F2")
  const field = row.getByRole("textbox", { name: "Title" })
  await expect(field).toBeFocused()
  await expect(card.locator("[data-form=lead]")).toBeHidden()
  await page.keyboard.press("Escape")
  await expect(field).toHaveCount(0)
  await expect(cardTab(page, "hello")).toBeVisible()
  // The details in front, F2 opens it in the row too; another tab taken
  // keeps what was typed.
  await cardTab(page, "Details").click()
  await page.keyboard.press("F2")
  await expect(field).toBeFocused()
  await field.fill("renamed")
  await cardTab(page, "Work").click()
  await expect(field).toHaveCount(0)
  await cardTab(page, "renamed").click()
  await expect.poll(wide).toEqual(["renamed", "", "", ""])
  // Its place moves to the head as the window gets room: what was typed is
  // kept, and no field is left.
  await page.keyboard.press("F2")
  await field.fill("kept")
  await page.setViewportSize({ width: 1440, height: 900 })
  await expect(card.locator("[data-form=lead]").getByText("kept")).toBeVisible()
  await expect(card.getByRole("textbox", { name: "Title" })).toHaveCount(0)
  await expect(
    card.getByRole("textbox", { name: "Message to Fake AI" })
  ).toBeFocused()
  await expect(card.getByRole("log").getByText("hello").first()).toBeVisible()
})

test("with no Pane beside the Agent and no room beside its messages, the head's button opens the side panel with the Details as its one tab, and its × closes the panel; it never opens by itself (#5717)", async () => {
  window = await startWindow()
  const { page, dir } = window
  await addWork(window)
  const folder = join(dir, "root", "Work")
  git(folder, "init", "-q", "-b", "main")
  writeFileSync(join(folder, "app.ts"), "export const a = 1\n")
  git(folder, "add", "-A")
  git(folder, "commit", "-qm", "First")
  const { card } = await cardTask(window)
  // Room for two sides, and none for the details beside the messages.
  await page.setViewportSize({ width: 1100, height: 800 })
  const beside = card.getByRole("complementary", { name: "Details" })
  const row = card.locator("[data-tabs='0']")
  const names = () => row.locator("[data-tab-name]").allInnerTexts()
  const details = cardTab(page, "Details")
  const panel = card.getByRole("tabpanel", { name: "Details" })
  const close = card.getByRole("button", { name: "Close Details" })
  const button = card.getByRole("button", {
    name: "Details",
    exact: true,
  })
  const columns = () =>
    card.evaluate(
      (node) => getComputedStyle(node).gridTemplateColumns.split(" ").length
    )

  // Nothing opens by itself: the Agent has the card.
  await expect(card.getByRole("log")).toBeVisible()
  await expect(beside).toHaveCount(0)
  await expect(row).toHaveCount(0)
  expect(await columns()).toBe(1)
  await expect(page.getByRole("dialog", { name: "Details" })).toHaveCount(0)

  // The button opens the panel, the details its one tab, in front, at
  // half the card; the messages stay beside it.
  await button.click()
  await expect.poll(names).toEqual(["Details"])
  await expect(details).toHaveAttribute("aria-selected", "true")
  await expect(panel.getByRole("button", { name: /^Changes/ })).toBeVisible()
  await expect(card.getByRole("log")).toBeVisible()
  expect(await columns()).toBe(2)
  await shoot("alone")

  // Its × closes the panel, and the key that brings a Pane back, it.
  await details.hover()
  await close.click()
  await expect(row).toHaveCount(0)
  expect(await columns()).toBe(1)
  await page.keyboard.press("Control+Shift+KeyT")
  await expect.poll(names).toEqual(["Details"])
  // Beside the panel the head has no button for them (#5716): their key
  // closes it too, and opens it.
  await expect(button).toHaveCount(0)
  await page.keyboard.press("Control+Shift+KeyB")
  await expect(row).toHaveCount(0)
  await page.keyboard.press("Control+Shift+KeyB")
  await expect.poll(names).toEqual(["Details"])
  await page.keyboard.press("Control+Shift+KeyB")
  await expect(row).toHaveCount(0)

  // A Pane opened beside it: the details, shown again, are a tab among
  // the panel's; the Pane closed, they keep the panel.
  await button.click()
  await expect.poll(names).toEqual(["Details"])
  await openBeside(page, "Files")
  await expect.poll(names).toEqual(["Details", "Work"])
  await cardTab(page, "Work").hover()
  await card.getByRole("button", { name: "Close Work" }).click()
  await expect.poll(names).toEqual(["Details"])
  await expect(details).toHaveAttribute("aria-selected", "true")

  // With room beside the messages, hidden and shown again they stand there.
  await page.keyboard.press("Control+Shift+KeyB")
  await expect(row).toHaveCount(0)
  await page.setViewportSize({ width: 1500, height: 800 })
  await button.click()
  await expect(beside.getByRole("button", { name: /^Changes/ })).toBeVisible()
  await expect(row).toHaveCount(0)
})

const composerIn = (card: ReturnType<Window["page"]["locator"]>) =>
  card.getByRole("textbox", { name: "Message to Fake AI" })
