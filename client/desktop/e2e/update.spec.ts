import type { AppUpdate } from "@banda/contract/updates"
import { expect, test } from "@playwright/test"
import { cardTask, startWindow, type Window } from "./window"

let window: Window

test.afterEach(async () => {
  await window?.close()
})

/** Says what this machine's app does with its update, as main says it to
 * its engine (`updates.app`, ADR 0137): a checkout's Banda Local has no
 * update of its own, and says nothing. The page reads it where it reads
 * everything of a machine's update, on `updates.state`. */
const tell = (window: Window, app: AppUpdate) => {
  window.banda("call", "updates.app", "--params", JSON.stringify(app))
}

test("Banda's update shows on the bar as it downloads, is ready, or cannot install", async () => {
  window = await startWindow()
  const { page } = window
  const known = { name: "Banda Dev", running: "0.1.0-dev.62" }
  const coming = {
    ...known,
    phase: "downloading" as const,
    version: "0.1.0-dev.66",
  }
  const { composer } = await cardTask(window)
  const downloading = page.getByRole("button", { name: /^Downloading/ })

  // A download that is over in two seconds never shows.
  tell(window, { ...coming, share: 0.1 })
  await page.waitForTimeout(1000)
  await expect(downloading).toBeHidden()
  await expect(downloading).toHaveAccessibleName("Downloading dev.66 · 10%")
  tell(window, { ...coming, share: 0.38 })
  await expect(downloading).toHaveAccessibleName("Downloading dev.66 · 38%")
  tell(window, { ...coming, share: 0.38, down: 11_800_000, size: 31_000_000 })
  // The head says how far, with no button; a machine alone has no row.
  await downloading.click()
  const popover = page.locator("[data-slot=popover-content]")
  const say = popover.locator("[data-update-say]")
  await expect(say).toHaveText("12 of 31 MB")
  await expect(popover.getByRole("progressbar")).toBeVisible()
  await expect(popover.getByRole("button")).toHaveCount(0)
  await expect(popover.locator("[data-machine]")).toHaveCount(0)
  await page.keyboard.press("Escape")

  // Ready, while a Thread works: the bar has its icon alone, and the
  // popover one Update. No notes (ADR 0131).
  await composer.fill("slow please")
  await composer.press("Enter")
  tell(window, { ...known, phase: "ready", version: "0.1.0-dev.66" })
  const ready = page.getByRole("button", { name: "Banda Dev dev.66 is ready" })
  await expect(ready).toHaveText("")
  await ready.click()
  await expect(popover.locator("[data-update-title]")).toHaveText(
    "Banda Dev dev.66 is ready"
  )
  await expect(popover.getByRole("button", { name: "Update" })).toBeVisible()
  await page.screenshot({ path: "test-results/8-update-ready.png" })
  await page.keyboard.press("Escape")
  await expect(popover).toBeHidden()

  // Failed: the icon goes red, and the words are the Person's; the
  // program's own are in the line's hover.
  tell(window, {
    ...known,
    phase: "failed",
    why: "EACCES: Banda cannot write /opt",
  })
  const failed = page.getByRole("button", { name: /^Couldn't update/ })
  await failed.click()
  await expect(say).toHaveText("Banda may not write where it keeps its copy")
  await expect(popover).not.toContainText("/opt")
  await expect(say).toHaveAttribute("title", "EACCES: Banda cannot write /opt")
  await page.keyboard.press("Escape")
  tell(window, { ...known, phase: "none" })
  await expect(failed).toBeHidden()
})

test("the widget stays on the bar with nothing to say, and Check now asks the engine (ADR 0045, ADR 0137)", async () => {
  window = await startWindow()
  const { page } = window
  const known = { name: "Banda Dev", running: "0.1.0-dev.101", always: true }
  await cardTask(window)

  // With nothing to say it stands there, quiet, Banda's as Banda Dev's;
  // a checkout's engine takes none, and it says so.
  const widget = page.locator("[data-update]")
  tell(window, {
    name: "Banda",
    running: "0.5811.0",
    always: true,
    phase: "none",
  })
  await expect(widget).toHaveAccessibleName("Banda's updates are off")
  tell(window, { ...known, phase: "none" })
  await expect(widget).toHaveAccessibleName("Banda Dev's updates are off")
  await widget.click()
  const popover = page.locator("[data-slot=popover-content]")
  // Check now is the engine's look: a checkout's takes nothing, and
  // answers at once.
  const check = popover.getByRole("button", { name: "Check now" })
  await check.click()
  await expect(check).toBeEnabled()
  await page.keyboard.press("Escape")

  // The bar follows the download.
  tell(window, {
    ...known,
    phase: "downloading",
    version: "0.1.0-dev.104",
    share: 0.38,
  })
  await expect(
    page.locator('[data-update="downloading"]')
  ).toHaveAccessibleName("Downloading dev.104 · 38%")

  // One that could not says why in words, with Try again.
  tell(window, {
    ...known,
    phase: "failed",
    why: "net::ERR_INTERNET_DISCONNECTED",
  })
  await widget.click()
  await expect(popover).toContainText(
    "Couldn't reach the releases. Check the connection."
  )
  await expect(popover.getByRole("button", { name: "Try again" })).toBeVisible()
})

test("on macOS the widget says a version is out, with its brew command (ADR 0033, decision 6)", async () => {
  window = await startWindow()
  const { page, app } = window
  const command = "brew update && brew upgrade --cask banda-dev"
  await cardTask(window)
  tell(window, {
    name: "Banda Dev",
    running: "0.1.0-dev.62",
    always: true,
    phase: "out",
    version: "0.1.0-dev.66",
    command,
  })

  await page.getByRole("button", { name: "Banda Dev dev.66 is ready" }).click()
  const popover = page.locator("[data-slot=popover-content]")
  await expect(popover).toContainText("Run this in a terminal to update:")
  await expect(popover.getByText(command)).toBeVisible()
  // brew installs it: no Update.
  await expect(
    popover.getByRole("button", { name: "Update", exact: true })
  ).toHaveCount(0)
  await popover.getByRole("button", { name: "Copy command" }).click()
  await expect(popover.getByRole("button", { name: "Copied" })).toBeVisible()
  expect(await app.evaluate(({ clipboard }) => clipboard.readText())).toBe(
    command
  )
  await page.screenshot({ path: "test-results/8-update-out.png" })
})

test("Update is one call: the engine holds it for the Agents its restart would stop, asks the app, and the new window says it updated (ADR 0072, ADR 0137)", async () => {
  window = await startWindow()
  const { page } = window
  const known = { name: "Banda", running: "0.1751.0" }
  const ready = { ...known, phase: "ready" as const, version: "0.1763.0" }
  /** What this machine's engine says of its updates now. */
  const state = () =>
    JSON.parse(window.banda("update")) as {
      held?: boolean
      wants_app?: number
    }
  const { composer } = await cardTask(window)

  // A Thread works, on an engine that stops with the window, as a
  // checkout's does and Windows': the head says so before the click, and
  // Update stops nothing. The engine holds it and drains for the Agent:
  // the bar's clock and the head say it, the button stops the Agent, and
  // nothing asks the app (ADR 0218).
  await composer.fill("wait please")
  await composer.press("Enter")
  tell(window, ready)
  await page.getByRole("button", { name: "Banda 1763 is ready" }).click()
  const popover = page.locator("[data-slot=popover-content]")
  const title = popover.locator("[data-update-title]")
  const say = popover.locator("[data-update-say]")
  await expect(say).toHaveText("Updates once 1 Agent finishes")
  // Clicked twice, it still stops no Agent.
  await popover.getByRole("button", { name: "Update", exact: true }).dblclick()
  await expect(title).toHaveText("1763 waits for 1 Agent")
  await expect(say).toHaveText(/^Once it finishes · new turns wait \d+ min$/)
  await expect(
    popover.getByRole("button", { name: "Stop it and update" })
  ).toBeVisible()
  await expect(popover.getByRole("button")).toHaveCount(1)
  expect(state()).toMatchObject({ held: true })
  expect(state().wants_app).toBeUndefined()
  await page.screenshot({ path: "test-results/8-update-held.png" })

  // The window loads again: the wait is the engine's, and still there.
  await page.reload()
  await page.getByRole("button", { name: "1763 waits for 1 Agent" }).click()
  await expect(title).toHaveText("1763 waits for 1 Agent")
  await page.keyboard.press("Escape")

  // The Agent is done: the engine asks the app to restart, by itself.
  await page.getByRole("button", { name: "Stop", exact: true }).click()
  await expect.poll(() => state().wants_app ?? 0).toBeGreaterThan(Date.now())
  expect(state().held).toBeFalsy()

  // While the app installs and restarts, there is no button.
  tell(window, { ...ready, phase: "installing" })
  await page.getByRole("button", { name: "Updating to 1763" }).click()
  await expect(say).toHaveText("Banda restarts by itself in a moment")
  await expect(popover.getByRole("button")).toHaveCount(0)
  // An app that installs is asked no more.
  expect(state().wants_app).toBeUndefined()
  tell(window, { ...ready, phase: "restarting" })
  await expect(title).toHaveText("Updating to 1763")
  await page.screenshot({ path: "test-results/8-update-restarting.png" })
  await page.keyboard.press("Escape")

  // The new Banda says it updated until the Person closes it.
  tell(window, {
    ...known,
    running: "0.1763.0",
    phase: "updated",
    from: "0.1751.0",
  })
  const updated = page.getByRole("button", { name: "Updated to 1763" })
  await expect(updated).toHaveText("")
  await updated.click()
  await expect(title).toHaveText("Updated to 1763")
  await page.screenshot({ path: "test-results/8-update-updated.png" })
  // Closed, it was seen: this window says no more of it.
  await page.keyboard.press("Escape")
  await expect(updated).toBeHidden()
})
