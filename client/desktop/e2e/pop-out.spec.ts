import { expect, test } from "@playwright/test"
import { draftTask, headerShows, startWindow, type Window } from "./window"

let window: Window

test.afterEach(async () => {
  await window?.close()
})

test("a Pane pops out into a window of its own, its place keeps a stand-in, and closing that window brings it back", async () => {
  window = await startWindow()
  const { page, app } = window
  const { thread, composer } = await draftTask(window)
  await composer.fill("hello")
  await composer.press("Enter")
  await expect(thread.getByText("You said: hello")).toBeVisible()
  const tile = page.getByRole("region", { name: "hello" })
  const popOut = async () => {
    const [popped] = await Promise.all([
      app.waitForEvent("window"),
      window!.banda("act", "pane.pop-out"),
    ])
    await popped.waitForLoadState()
    return popped
  }
  const windows = () =>
    app.evaluate(({ BrowserWindow }) => BrowserWindow.getAllWindows().length)

  /** Sizes or closes the Pane's own window, as the Person would. */
  const inPopped = (how: "size" | "close") =>
    app.evaluate(({ BrowserWindow }, how) => {
      const popped = BrowserWindow.getAllWindows().find((one) =>
        one.webContents.getURL().includes("#pane/")
      )
      if (how === "size") popped?.setSize(640, 560)
      else popped?.close()
    }, how)

  // The same Thread, in its own window; its place keeps a stand-in.
  const popped = await popOut()
  await expect(popped.getByText("You said: hello")).toBeVisible()
  // That window is given no Items: its header has the kind's icon where
  // the main window's has the Thread's Mark, and no Mark.
  const alone = popped.getByRole("region", { name: "hello" })
  await expect(
    alone.locator("header").first().locator('[data-slot="banda-mark"]')
  ).toHaveCount(0)
  expect(await headerShows(alone)).toEqual(["", "hello", "project", "buttons"])
  await expect(alone.locator("header > svg").first()).toHaveClass(
    /\blucide-message-square\b/
  )
  // Its title is plain words, with no Thread menu under it.
  await expect(alone.locator("header h2").first()).toHaveText("hello")
  await expect(
    alone.locator("header h2").first().locator('[aria-haspopup="menu"]')
  ).toHaveCount(0)
  const ask = popped.getByRole("textbox", { name: "Message to Fake AI" })
  await ask.fill("again")
  await ask.press("Enter")
  await expect(popped.getByText("You said: again")).toBeVisible()
  const standIn = tile.getByText("In its own window", { exact: true })
  await expect(standIn).toBeVisible()
  await expect(composer).toBeHidden()
  // Headless, a second window keeps no size it was made with.
  await inPopped("size")
  await page.screenshot({ path: "test-results/8c-stand-in.png" })
  await popped.screenshot({ path: "test-results/8c-popped.png" })

  // Closing its window brings it back to its place, as it is now.
  await inPopped("close")
  await expect(standIn).toBeHidden()
  await expect(tile.getByText("You said: again")).toBeVisible()
  await expect.poll(windows).toBe(1)

  // Alt+W in its window brings it back too.
  const again = await popOut()
  await expect(again.getByText("You said: again")).toBeVisible()
  const closed = again.waitForEvent("close")
  await again
    .getByRole("textbox", { name: "Message to Fake AI" })
    .press("Alt+KeyW")
    // The window goes as the key goes down, before it comes up.
    .catch(() => undefined)
  await closed
  await expect(standIn).toBeHidden()
  await expect(tile.getByText("You said: again")).toBeVisible()
  await expect.poll(windows).toBe(1)
})
