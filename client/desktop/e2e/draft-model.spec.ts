/** The model picked in a New Task says which account it starts on (#5570):
 * a limit of one model puts its account out for that one alone. */
import { readFileSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { expect, test } from "@playwright/test"
import { draftTask, hold, startWindow, type Window } from "./window"

let window: Window
test.afterEach(async () => window?.close())

test("a model picked in a New Task moves it to the fallback while its account is out for that model, and back with the model it starts on", async () => {
  window = await startWindow({
    other: true,
    files: {
      "config/agents.toml": '[start]\naccount = "fake"\nfallback = "other"\n',
    },
  })
  const { page, dir } = window
  // Each signed in by its key, and of one Harness, the one offers what the
  // other did.
  const list = join(dir, "config/harnesses.toml")
  const entries = readFileSync(list, "utf8")
    .replace('id = "fake"\n', '$&kind = "api"\n')
    .replace('id = "other"\n', '$&kind = "api"\nof = "fake"\n')
  writeFileSync(list, entries)
  const draft = page.getByRole("region", { name: "New", exact: true })
  const to = (name: string) =>
    draft.getByRole("textbox", { name: `Message to ${name}` })
  const model = draft.getByRole("button", { name: /^Model:/ })
  const pick = async (name: string) => {
    await model.click()
    await page
      .getByRole("listbox", { name: "Model" })
      .getByRole("option", { name })
      .click()
    await expect(model).toHaveAccessibleName(new RegExp(`^Model: ${name}`))
  }
  const say = async (name: string, text: string) => {
    await to(name).fill(text)
    await to(name).press("Enter")
  }

  // It says its models with its first turn.
  await draftTask(window)
  await say("Fake AI", "hello")
  await expect(page.getByText("You said: hello")).toBeVisible()
  await draftTask(window)
  await pick("Smart")
  await say("Fake AI", "this model's limit")
  await expect(
    page.getByText("You've hit this model's limit.").first()
  ).toBeVisible()

  // Out for Smart alone: a Task on Fast starts on it still.
  const out = draft.getByText(/^Fake AI is out until .* start on Other AI/)
  await draftTask(window)
  await expect(out).toHaveCount(0)
  await expect(model).toHaveAccessibleName(/^Model: Fast/)
  await pick("Smart")
  await expect(to("Other AI")).toBeVisible()
  await expect(out).toBeVisible()
  await expect(model).toHaveAccessibleName(/^Model: Smart/)
  await pick("Fast")
  await expect(to("Fake AI")).toBeVisible()
  await expect(out).toHaveCount(0)
  await expect(model).toHaveAccessibleName(/^Model: Fast/)

  // Sent before its machine answered for the model: it waits for that, and
  // its Person sees the account first.
  const release = await hold(page, "harnesses.starts_on")
  await to("Fake AI").fill("which settings")
  await pick("Smart")
  await to("Fake AI").press("Enter")
  await release()
  await expect(
    draft.getByText(
      "With this model, the Task starts on Other AI. Send again to start it there."
    )
  ).toBeVisible()
  await expect(to("Other AI")).toHaveText("which settings")
  await to("Other AI").press("Enter")
  await expect(page.getByText(/^Mode \w+, model smart/)).toBeVisible()
  await expect(
    page.getByRole("textbox", { name: "Message to Other AI" })
  ).toBeVisible()
})
