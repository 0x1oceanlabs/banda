/**
 * `/clear` in a Task (#4733): its Agent forgets what was said, and its
 * Person still reads it, under one line that says so.
 */
import { expect, test } from "@playwright/test"
import { cardTask, pictures, startWindow, type Window } from "./window"

let window: Window

test.afterEach(async () => {
  await window?.close()
})

test("/clear from the menu clears what the Agent remembers, and the Task stays as it is", async () => {
  window = await startWindow()
  const { card, composer } = await cardTask(window, "remember apples")
  await expect(card.getByText("I will remember apples.")).toBeVisible()
  const fork = card.getByRole("button", { name: "Fork from this response" })
  await expect(fork).toBeEnabled()

  await composer.fill("/cl")
  const commands = card.getByRole("listbox", { name: "Slash commands" })
  await expect(commands.getByRole("option")).toHaveText([/^\/clear/])
  await pictures(window, "thread-clear-menu")
  await composer.press("Enter")
  await composer.press("Enter")

  await expect(
    card.getByText(
      "conversation cleared · the Agent remembers nothing from before"
    )
  ).toBeVisible()
  await expect(card.getByText("I will remember apples.")).toBeVisible()
  // No session holds what was said before, so none goes on from there.
  await expect(fork).toBeDisabled()
  await composer.fill("what do you remember")
  await composer.press("Enter")
  await expect(card.getByText("I remember: .")).toBeVisible()
  await expect(fork.first()).toBeDisabled()
  await expect(fork.last()).toBeEnabled()
  await pictures(window, "thread-clear")
})
