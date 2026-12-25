import { readFileSync } from "node:fs"
import { join } from "node:path"
import { expect, type Page, test } from "@playwright/test"
import {
  toSection,
  draftTask,
  markFullAccess,
  startWindow,
  type Window,
} from "./window"

let window: Window

test.afterEach(async () => {
  await window?.close()
})

test("a Person chooses the model and the mode under the message box", async () => {
  window = await startWindow()
  const { page } = window
  const { thread, composer } = await draftTask(window)
  // A shield beside the send button names the mode, and the model picker
  // the model and its effort, once the Harness offered them (ADR 0031).
  const mode = (name: string) =>
    thread.getByRole("button", { name: `Mode: ${name}` })
  const model = (name: string) =>
    thread.getByRole("button", { name: `Model: ${name}` })

  // Where the fence does not hold, as here, a new Thread starts
  // Supervised (ADR 0083).
  await expect(mode("Supervised")).toBeVisible()
  // Before its Harness said its models, the picker goes by its name.
  await expect(model("Fake AI")).toBeVisible()
  await composer.fill("which settings")
  await composer.press("Enter")
  await expect(
    thread.getByText("Mode default, model fast, brief false")
  ).toBeVisible()

  // The Harness offered its options with its first turn: its menu of
  // models, the first three while none are starred, the effort's levels
  // and Fast mode (ADR 0114, decision 5).
  await model("Fast, Medium").click()
  const effort = page.getByRole("radiogroup", { name: "Effort" })
  await expect(effort.getByRole("radio", { checked: true })).toHaveText(
    "Medium"
  )
  await page.getByRole("option", { name: /^Smart/ }).click()
  await expect(model("Smart, Medium")).toBeVisible()
  await model("Smart, Medium").click()
  await effort.getByRole("radio", { name: "Max" }).click()
  await expect(model("Smart, Max")).toBeVisible()
  const fast = page.getByRole("switch", { name: /^Fast mode/ })
  await fast.click()
  await expect(fast).toHaveAttribute("aria-checked", "true")
  await expect(model("Smart, Max, Fast mode")).toBeVisible()
  await page.screenshot({ path: "test-results/6-effort.png" })
  await page.keyboard.press("Escape")

  // With its first turn the Agent said its own modes too, and the menu
  // is theirs, by its names and lines (ADR 0200): Supervised reads as its
  // Manual. Bypass permissions the Person chose runs so, fence or none;
  // what it means with the fence is said once under the modes, and Plan
  // is Banda's beside them.
  await mode("Manual").click()
  await expect(page.getByRole("menuitemradio")).toHaveText([
    "ManualAlways ask before making changes",
    "Accept editsAutomatically accept all file edits",
    "AutoClaude handles permission decisions",
    "Bypass permissionsAccepts all permissions",
  ])
  await expect(
    page.getByRole("menuitem", {
      name: /^In Bypass permissions, this Agent is you, in Banda too\. No fence/,
    })
  ).toBeVisible()
  await expect(
    page.getByRole("menuitemcheckbox", { name: /^Plan/ })
  ).toHaveAttribute("aria-checked", "false")
  await page.getByRole("menuitemradio", { name: /Bypass permissions/ }).click()
  await mode("Bypass permissions").click()
  const brief = page.getByRole("menuitemcheckbox", { name: "Brief" })
  await brief.click()
  await expect(brief).toHaveAttribute("aria-checked", "true")
  await page.screenshot({ path: "test-results/6-modes.png" })
  await page.keyboard.press("Escape")
  await composer.fill("which settings now")
  await composer.press("Enter")
  await expect(
    thread.getByText("Mode bypassPermissions, model smart, brief true")
  ).toBeVisible()
  await composer.fill("which effort")
  await composer.press("Enter")
  await expect(thread.getByText("Effort max, fast true")).toBeVisible()

  // Plan shows only while it is on.
  const planMode = thread.getByRole("button", { name: "Plan", exact: true })
  await expect(planMode).toBeHidden()
  await composer.press("Shift+Tab")
  await expect(planMode).toBeVisible()
  await composer.fill("which settings in a plan")
  await composer.press("Enter")
  // A reply in plan mode is the plan.
  await expect(
    thread.getByRole("group", { name: "Proposed plan" })
  ).toContainText("Mode plan, model smart, brief true")
  await composer.fill("plan done")
  await composer.press("Enter")
  await expect(thread.getByText("The plan is ready.")).toBeVisible()
  await expect(mode("Accept edits")).toBeVisible()
  await expect(planMode).toBeHidden()
  await page.mouse.move(0, 0)
  await page.screenshot({ path: "test-results/7-after-the-plan.png" })
})

/** The settings Pane in `page`, and its Fence row. */
const fenceRow = (page: Page) =>
  page
    .getByRole("region", { name: "Settings", exact: true })
    .locator('[data-key="fence"]')

test("where the fence does not hold, Full access says the Agent is you, and Learn more leads to why (ADR 0083)", async () => {
  window = await startWindow()
  const { page } = window
  const { thread } = await draftTask(window)
  await thread.getByRole("button", { name: "Mode: Supervised" }).click()
  await expect(
    page.getByRole("menuitemradio", { name: /^Supervised/ })
  ).toHaveAttribute("aria-checked", "true")
  await expect(
    page.getByRole("menuitemradio", { name: /Full access/ })
  ).toContainText("Never asks. This Agent is you, in Banda too.")
  // Under the modes, the one reason, which leads to the Fence row.
  const why = page.getByRole("menuitem", {
    name: /off until it is designed whole/,
  })
  await expect(why).toHaveText(
    "No fence: off until it is designed whole (BANDA_FENCE=on turns it on). Learn more"
  )
  await page.screenshot({ path: "test-results/fence-missing-menu.png" })
  await why.click()
  const row = fenceRow(page)
  await expect(row).toBeVisible()
  await expect(row).toContainText(
    "Off. It is off until it is designed whole (BANDA_FENCE=on turns it on). New Tasks start Auto, unless you set another mode for them."
  )
  await expect(row).toContainText("In Full access, an Agent is you")
  // What an Agent gets behind the fence is for where it holds.
  await expect(row.getByRole("list", { name: "An Agent gets" })).toHaveCount(0)
})

test("where the fence holds whole, a new Thread starts Full access, with the Person's rights and not Banda's (ADR 0083)", async () => {
  window = await startWindow({ env: { BANDA_FENCE: "on" } })
  const { page } = window
  const { thread, composer } = await draftTask(window)
  const { fence } = JSON.parse(window.banda("status")) as {
    fence?: {
      fence: string
      layers?: string[]
      docker_group?: boolean
      movable?: string[]
    }
  }
  test.skip(
    fence?.fence !== "holds" ||
      !fence.layers?.includes("landlock") ||
      fence.docker_group === true ||
      (fence.movable?.length ?? 0) > 0,
    `the fence does not hold whole here: ${JSON.stringify(fence)}`
  )
  await thread.getByRole("button", { name: "Mode: Full access" }).click()
  await expect(
    page.getByRole("menuitemradio", { name: /Full access/ })
  ).toContainText("Never asks, and works with your rights, not Banda's.")
  await expect(page.getByRole("menuitem")).toHaveCount(0)
  await page.screenshot({ path: "test-results/fence-holds-menu.png" })
  await page.keyboard.press("Escape")
  await composer.fill("which settings")
  await composer.press("Enter")
  await expect(
    thread.getByText("Mode bypassPermissions, model fast, brief false")
  ).toBeVisible()

  await page.keyboard.press("Alt+Comma")
  const settings = page.getByRole("region", { name: "Settings", exact: true })
  await toSection(settings, "General")
  const row = fenceRow(page)
  await expect(row).toContainText(
    "New Tasks start Full access, unless you set another mode for them."
  )
  await expect(row.getByRole("list", { name: "It never gets" })).toContainText(
    "Banda's own data and keys"
  )

  // Its Project is trusted, as nothing marked it foreign: its Agents get
  // the GitHub token and the ssh-agent only once the Person says they
  // trust it.
  await toSection(settings, "Projects")
  const trust = settings.locator('[data-key="trust"]')
  await expect(trust).toContainText(
    "Its Agents get your GitHub token and ssh-agent once you say you trust it."
  )
  await trust.getByRole("button", { name: "Say you trust it…" }).click()
  const saying = page.getByRole("dialog", {
    name: "Give Work's Agents your GitHub token and ssh-agent?",
  })
  await expect(saying).toContainText(
    "Say you trust it, and its Agents get your GitHub token and ssh-agent from their next turn."
  )
  await page.screenshot({ path: "test-results/fence-trust-said.png" })
  await saying.getByRole("button", { name: "Trust", exact: true }).click()
  await expect(trust).toContainText(
    "Its Agents also get your GitHub token and ssh-agent."
  )
  await expect(
    trust.getByRole("button", { name: "Say you trust it…" })
  ).toHaveCount(0)
  await expect(
    trust.getByRole("button", { name: "Stop trusting" })
  ).toBeVisible()
})

test("Threads Banda keeps Supervised: one notice on the machine for those from before the fence, a line in one whose Full access was chosen (ADR 0083)", async () => {
  window = await startWindow()
  const { page, dir } = window
  const { thread, composer } = await draftTask(window)
  const toastIn = (region: string) =>
    page
      .getByRole("region", { name: region, exact: true })
      .locator("[data-sonner-toast]")
      .filter({ hasText: "Tasks in Full access now run Supervised" })
  const notice = toastIn("Notifications")
  const line = thread
    .getByRole("group", { name: "Mode" })
    .filter({ hasText: "Started Supervised" })
  let asked = 0
  /** The window drawn again, as soon after its start as the test goes:
   * not a start that broke (ADR 0039). */
  const reload = async () => {
    await page.evaluate(() => localStorage.removeItem("banda.starts"))
    await page.reload()
  }
  /** Full access as the Person picks it, by the Agent's own name for it
   * once its first turn said them (ADR 0200), then marked as `mark`, and
   * a turn: it runs Supervised, the Agent's Manual. */
  const kept = async (mark: "fenced" | null) => {
    await thread.getByRole("button", { name: /^Mode: / }).click()
    await page
      .getByRole("menuitemradio", { name: /Bypass permissions/ })
      .click()
    await expect(
      thread.getByRole("button", { name: "Mode: Bypass permissions" })
    ).toBeVisible()
    markFullAccess(dir, mark)
    asked += 1
    await composer.fill(`which settings ${asked}`)
    await composer.press("Enter")
    await expect(
      thread.getByText("Mode default, model fast, brief false")
    ).toHaveCount(asked)
    await expect(
      thread.getByRole("button", { name: "Mode: Manual" })
    ).toBeVisible()
  }

  // The Thread is made by its first message; Full access chosen in it
  // later is marked as the fence stands then.
  await composer.fill("start")
  await composer.press("Enter")
  await expect(thread.getByText("You said: start")).toBeVisible()

  // Full access from before the fence was nobody's choice: one notice,
  // which the notifications module tells, says Threads now start
  // Supervised, and leads to why.
  await kept(null)
  await expect(notice).toContainText(
    "No fence: off until it is designed whole (BANDA_FENCE=on turns it on)."
  )
  await expect(line).toHaveCount(0)
  await page.screenshot({ path: "test-results/fence-notice.png" })
  // The bell shows it again, with its Learn more (ADR 0048, #4436).
  await page
    .getByRole("banner")
    .getByRole("button", { name: "Notifications" })
    .click()
  const again = page.getByRole("region", { name: "The last notifications" })
  await expect(again).toContainText(
    "No fence: off until it is designed whole (BANDA_FENCE=on turns it on)."
  )
  await expect(notice).toHaveCount(0)
  await again.getByRole("button", { name: "Learn more", exact: true }).click()
  await expect(fenceRow(page)).toBeVisible()
  await expect(again).toHaveCount(0)
  // Settings come as a Sheet over the Thread: Esc takes it away, and the
  // keys go back to the Thread's composer, where they were (ADR 0110,
  // step 3).
  await page.keyboard.press("Escape")
  await expect(fenceRow(page)).toHaveCount(0)
  await expect(
    page
      .locator("section[data-tile][data-focused=true]")
      .getByRole("textbox", { name: "Message to Fake AI" })
  ).toBeFocused()
  // Once on this machine, not once a Thread: a turn kept so again says
  // nothing, in the time a notice would take to show; nor as the window
  // opens again.
  // A toast lasts longer than the wait, so it is counted once, not
  // waited for to go.
  await kept(null)
  await page.waitForTimeout(1000)
  expect(await notice.count()).toBe(0)
  await reload()
  await expect(thread.getByText(/^Mode default/)).toHaveCount(asked)
  await kept(null)
  await page.waitForTimeout(1000)
  expect(await notice.count()).toBe(0)

  // Full access chosen where the fence held: the Thread says so itself,
  // until its next turn ends.
  await kept("fenced")
  await expect(line).toContainText(
    "Started SupervisedNo fence: off until it is designed whole (BANDA_FENCE=on turns it on)."
  )
  await page.screenshot({ path: "test-results/fence-line.png" })
  await reload()
  await expect(line).toBeVisible()
  await composer.fill("next")
  await composer.press("Enter")
  await expect(thread.getByText("You said: next")).toBeVisible()
  await expect(line).toHaveCount(0)
  await reload()
  await expect(thread.getByText("You said: next")).toBeVisible()
  await expect(line).toHaveCount(0)
  // Or until Dismiss, which a reload keeps.
  await kept("fenced")
  await line.getByRole("button", { name: "Dismiss" }).click()
  await expect(line).toHaveCount(0)
  await reload()
  await expect(thread.getByText(/^Mode default/)).toHaveCount(asked)
  await expect(line).toHaveCount(0)
  await expect(notice).toHaveCount(0)
})

test("All models stars a model into the menu, through the machine's agents.toml (ADR 0114, decision 6)", async () => {
  window = await startWindow()
  const { page, dir } = window
  const { thread, composer } = await draftTask(window)
  await composer.fill("hello")
  await composer.press("Enter")
  await expect(thread.getByText("You said: hello")).toBeVisible()
  const model = thread.getByRole("button", { name: /^Model:/ })
  await model.click()
  await page.getByRole("button", { name: /^All models/ }).click()
  // A window over the Pane: the menu's models, then the rest.
  const all = page.getByRole("dialog", { name: "Models" })
  await expect(all.getByRole("group", { name: "In the menu" })).toBeVisible()
  await all.getByRole("button", { name: "Take Smart out of the menu" }).click()
  await expect(
    all
      .getByRole("group", { name: /^All of/ })
      .getByRole("option", { name: /^Smart/ })
  ).toBeVisible()
  await expect
    .poll(() => readFileSync(join(dir, "config/agents.toml"), "utf8"))
    .toMatch(/^fake = \["fast"\]$/m)
  await page.screenshot({ path: "test-results/6-all-models.png" })
  // Arrows and Enter choose; the window closes.
  await page.keyboard.press("ArrowDown")
  await page.keyboard.press("Enter")
  await expect(all).toBeHidden()
  await expect(model).toHaveAccessibleName(/^Model: Smart/)
  // The Thread's model stands first in the menu while it is not starred.
  await model.click()
  await expect(
    page.getByRole("listbox", { name: "Model" }).getByRole("option")
  ).toHaveText([/^Smart/, /^Fast/])
  await page.keyboard.press("Escape")
  // Esc closes the window too.
  await model.click()
  await page.getByRole("button", { name: /^All models/ }).click()
  await page.keyboard.press("Escape")
  await expect(all).toBeHidden()
})

test("a new Thread's account is chosen in its phrase, and its model in the Message box (ADR 0114)", async () => {
  window = await startWindow({ other: true })
  const { page } = window
  await draftTask(window)
  // The tile, by its title: the box is named for the Harness it writes to.
  const thread = page.getByRole("region", { name: "New Task" })
  // "Write to [who] in [where]": who lists each Harness's accounts.
  await thread.getByRole("button", { name: "Account: Fake AI" }).click()
  await page.getByRole("button", { name: /^Other AI/ }).click()
  const toOther = thread.getByRole("textbox", { name: "Message to Other AI" })
  await expect(toOther).toBeVisible()
  await toOther.fill("hello")
  await toOther.press("Enter")
  await expect(page.getByText("You said: hello")).toBeVisible()

  // Once a Thread ran on it, a Harness's models are in the Message box.
  await page.keyboard.press("Alt+Enter")
  const next = page.getByRole("region", { name: "New Task" })
  await next.getByRole("button", { name: "Account: Fake AI" }).click()
  await page.getByRole("button", { name: /^Other AI/ }).click()
  await next.getByRole("button", { name: /^Model: Fast/ }).click()
  const models = page.getByRole("listbox", { name: "Model" })
  await expect(models.getByRole("option")).toHaveText([/^Fast/, /^Smart/])
  await page.screenshot({ path: "test-results/6-every-harness.png" })
  await models.getByRole("option", { name: "Smart" }).click()
  await expect(
    next.getByRole("button", { name: "Model: Smart, Medium" })
  ).toBeVisible()
  const message = next.getByRole("textbox", { name: "Message to Other AI" })
  await message.fill("which settings")
  await message.press("Enter")
  await expect(page.getByText(/Mode default, model smart/)).toBeVisible()
})
