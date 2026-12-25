import { copyFileSync, writeFileSync } from "node:fs"
import { join, resolve } from "node:path"
import { expect, test } from "@playwright/test"
import { playsOnPastRestart, putLongSound } from "./restart"
import { atDoor, cardTask, startWindow, type Window } from "./window"

// What a Thread draws of the files its messages name, in the window and
// in a browser at a door, where their bytes come by the engine's (P1-3;
// the first slice left on #2571's road, #4592).

let window: Window
test.afterEach(async () => window?.close())

test("markdown shows local images, video and audio, with an image preview and working playback", async () => {
  window = await startWindow()
  const { page, dir } = window
  const { card, composer } = await cardTask(window)
  const folder = join(dir, "root", "Work")
  copyFileSync(
    resolve(import.meta.dirname, "shot.png"),
    join(folder, "a picture.png")
  )
  copyFileSync(
    resolve(import.meta.dirname, "media.webm"),
    join(folder, "clip.webm")
  )
  copyFileSync(
    resolve(import.meta.dirname, "media.wav"),
    join(folder, "sound.wav")
  )
  writeFileSync(join(folder, "corrupt.png"), "not an image")
  const markdown = [
    "![Sample picture](<./a picture.png>)",
    `![A video](${join(folder, "clip.webm")})`,
    "![A sound](sound.wav)",
    "![Missing](./absent.png)",
    "![Corrupt](./corrupt.png)",
    "![Notes](./notes.txt)",
  ].join("\n\n")
  await composer.fill(markdown)
  await composer.press("Enter")
  const picture = card.getByRole("button", {
    name: "Quick Look Sample picture",
  })
  await expect(picture).toBeVisible()
  await expect
    .poll(() =>
      picture
        .locator("img")
        .evaluate((img: HTMLImageElement) => img.naturalWidth)
    )
    .toBeGreaterThan(0)
  await expect(
    card.getByRole("link", { name: "Missing (unavailable)", exact: true })
  ).toBeVisible()
  await expect(
    card.getByRole("link", { name: "Notes", exact: true })
  ).toBeVisible()
  await expect(
    card.getByRole("link", { name: "Corrupt (unavailable)", exact: true })
  ).toBeVisible()
  const video = card.locator("video")
  const audio = card.locator("audio")
  for (const player of [video, audio]) {
    await expect(player).toHaveAttribute("controls", "")
    await expect
      .poll(() =>
        player.evaluate((media: HTMLMediaElement) => media.readyState)
      )
      .toBeGreaterThanOrEqual(1)
    expect(
      await player.evaluate((media: HTMLMediaElement) => media.paused)
    ).toBe(true)
    await player.evaluate(async (media: HTMLMediaElement) => {
      media.muted = true
      await media.play()
    })
    await expect
      .poll(() =>
        player.evaluate((media: HTMLMediaElement) => media.currentTime)
      )
      .toBeGreaterThan(0)
    await player.evaluate((media: HTMLMediaElement) => {
      media.pause()
      media.currentTime = 0.1
    })
    await expect
      .poll(() =>
        player.evaluate((media: HTMLMediaElement) => media.currentTime)
      )
      .toBeCloseTo(0.1)
  }
  await page.screenshot({ path: test.info().outputPath("media.png") })
  // A picture from the Project's folder is a file, looked at in Quick
  // Look (ADR 0193).
  await picture.click()
  const preview = page.getByRole("region", {
    name: "Quick Look: a picture.png",
  })
  await expect(preview.getByRole("img")).toBeVisible()
  await page.keyboard.press("Escape")
  await expect(preview).toBeHidden()
})

test("a sound that plays in a reply plays on as its engine restarts, and goes on where it is sought to (#5531)", async () => {
  test.skip(atDoor(), "at a door no window starts the engine again")
  window = await startWindow()
  const { card, composer } = await cardTask(window)
  putLongSound(join(window.dir, "root", "Work", "long.wav"))
  await composer.fill("![A sound](long.wav)")
  await composer.press("Enter")
  await playsOnPastRestart(window, card.locator("audio"))
})
