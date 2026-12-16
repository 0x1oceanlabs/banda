/**
 * The Task's details in the new window (#3822): each part a section with
 * its name, its sum and a fold, which is the same for every Task, beside
 * the messages and in the side panel. Its pictures are
 * `next-details-*.png`, in the dark and the light.
 */
import { execFileSync } from "node:child_process"
import { existsSync, readFileSync, rmSync, writeFileSync } from "node:fs"
import { join, resolve } from "node:path"
import { expect, test } from "@playwright/test"
import { fakeGh } from "./gh"
import {
  firstThread,
  git,
  GLASS,
  startWindow,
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
  const { composer } = await firstThread(page)
  const folder = join(dir, "root", "Work")
  git(folder, "init", "-q", "-b", "main")
  writeFileSync(join(folder, "app.ts"), "export const a = 1\n")
  git(folder, "add", "-A")
  git(folder, "commit", "-qm", "First")
  await composer.fill("hello")
  await composer.press("Enter")
  // Kept at once: a session for its title writes over it.
  let own: Record<string, string> | null = null
  await expect.poll(() => (own ??= handed(shells))).not.toBeNull()
  window.banda("act", "window.next")
  await page.setViewportSize({ width: 1440, height: 900 })

  const card = page.locator("[data-next-card]")
  const beside = card.getByRole("complementary", { name: "Task details" })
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

  // Its surface is the composer's, with no shadow, and it ends by the
  // composer's bottom line however much it holds.
  const look = (element: Element) => {
    const { backgroundColor, boxShadow } = getComputedStyle(element)
    return { backgroundColor, boxShadow }
  }
  const dock = card.locator("[data-chat] form > div").last()
  expect(await beside.evaluate(look)).toEqual(await dock.evaluate(look))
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
  await card.getByRole("tab", { name: "Task details" }).click()
  const panel = card.getByRole("tabpanel", { name: "Task details" })
  await expect(panel.getByRole("button", { name: /^Plan/ })).toHaveAttribute(
    "aria-expanded",
    "false"
  )
  await expect(panel.getByText("2 files")).toBeVisible()
  await shoot("panel")
})

test("the pull requests a Task links are a section of its details, and a row opens its Pane beside (#3827)", async () => {
  const bin = fakeGh({ 41: "RUNNING", 42: "FAILURE", 43: "MERGED" })
  window = await startWindow({
    env: { PATH: `${bin}:${process.env.PATH ?? ""}` },
  })
  const { page } = window
  const { composer } = await firstThread(page)
  await composer.fill("hello")
  await composer.press("Enter")
  window.banda("act", "window.next")
  await page.setViewportSize({ width: 1440, height: 900 })
  const card = page.locator("[data-next-card]")
  const beside = card.getByRole("complementary", { name: "Task details" })
  const head = beside.getByRole("button", { name: /^Pull request/ })
  await expect(
    beside.getByRole("button", { name: /^Changes|^Init/ }).first()
  ).toBeVisible()
  await expect(head).toHaveCount(0)

  const project = JSON.parse(window.banda("project", "list")).ok[0].id
  const [task] = JSON.parse(
    window.banda("call", "agents.tasks", "--project", project)
  ).ok.tasks
  const link = (number: number) =>
    window.banda(
      "call",
      "pulls.link",
      "--project",
      project,
      "--params",
      JSON.stringify({
        pull: `https://github.com/o/r/pull/${number}`,
        thread: task.id,
      })
    )
  link(41)
  await expect(head).toHaveText("Pull request#41 running")
  await shoot("pull")
  link(42)
  link(43)
  await expect(head).toHaveText("Pull requests2 open, #42 checks failed")
  const dots = (of: typeof head) =>
    of
      .locator("[data-pull]")
      .evaluateAll((all) => all.map((dot) => dot.getAttribute("data-pull")))
  // The one that most needs the Person first, as the sidebar has it; one
  // that landed is no dot of the sum.
  expect(await dots(head)).toEqual(["failed", "running"])
  await expect(beside.getByRole("button", { name: /^PR \d+/ })).toHaveText([
    /^PR 42 #42/,
    /^PR 41 #41/,
    /^PR 43 #43.*merged$/,
  ])
  await shoot("pulls")
  await beside.getByRole("button", { name: /^PR 41/ }).click()
  await expect(card.getByRole("tab", { name: /#41/ })).toBeVisible()
})

const composerIn = (card: ReturnType<Window["page"]["locator"]>) =>
  card.getByRole("textbox", { name: "Message to Fake AI" })
