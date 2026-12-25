import { copyFileSync, existsSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { expect, test } from "@playwright/test"
import {
  bandaMenu,
  draftTask,
  GLASS,
  startWindow,
  wallpaper,
  type Window,
} from "./window"

let window: Window

test.afterEach(async () => {
  await window?.close()
})

test("the text size comes from look.toml", async () => {
  window = await startWindow({ look: "[font]\nsize = 16\n" })
  const root = window.page.locator("html")
  // 16px text: the root grows by 16/14, and the rest with it, each level
  // of the type scale too (ADR 0113, decision 3).
  await expect(root).toHaveCSS("--text-root", "18.286px")
  await expect(root).toHaveCSS("--ui-size", "16px")
  await expect(root).toHaveCSS("--meta-size", "13.714px")
  const size = await root.evaluate((e) =>
    parseFloat(getComputedStyle(e).fontSize)
  )
  expect(size).toBeCloseTo(18.286, 1)
})

test("the desk is Banda's own glass, made of the wallpaper", async () => {
  window = await startWindow({ look: GLASS })
  const { page, dir } = window
  const root = page.locator("html")
  // No picture yet: the desk is solid.
  await expect(root).toHaveAttribute("data-material", "banda")
  await expect(root).not.toHaveAttribute("data-glass")
  wallpaper(dir)
  await expect(root).toHaveAttribute("data-glass", "")
  const drawn = () =>
    page.evaluate(
      () =>
        getComputedStyle(document.documentElement, "::before").backgroundImage
    )
  await expect.poll(drawn).toContain("app://banda/desk/wallpaper")
  // The desktop serves the look's picture, and no other file, whatever the
  // address asks for.
  const served = await page.evaluate(
    () =>
      new Promise<number>((done) => {
        const image = new Image()
        image.onload = () => done(image.naturalWidth)
        image.onerror = () => done(-1)
        image.src = "app://banda/desk/wallpaper?of=%2Fetc%2Fpasswd"
      })
  )
  expect(served).toBe(1)
  await page.screenshot({ path: "test-results/19b-banda-glass.png" })

  // What floats over the window is glass too: the Banda menu frosts what is
  // under it.
  const menu = page.getByRole("dialog", { name: "Banda menu" })
  const { composer } = await draftTask(window)
  await expect(composer).toBeVisible()
  // Menus stay solid over glass, with no blur under them (ADR 0075).
  await bandaMenu(page)
  await expect(menu).toHaveCSS("backdrop-filter", "none")
  await page.keyboard.press("Escape")
  await expect(menu).toBeHidden()

  // Dark, the desk is made of the dark picture (ADR 0030).
  copyFileSync(join(dir, "config/wall.png"), join(dir, "config/night.png"))
  writeFileSync(
    join(dir, "config/look.toml"),
    `mode = "dark"\n${GLASS}wallpaper-dark = "night.png"\n`
  )
  await expect.poll(drawn).toContain("night.png")
  await expect(root).toHaveAttribute("data-glass", "")

  writeFileSync(join(dir, "config/look.toml"), `${GLASS}glass = false\n`)
  await expect(root).not.toHaveAttribute("data-glass")
  await bandaMenu(page)
  await expect(menu).toHaveCSS("backdrop-filter", "none")
})

test("the system's glass is its material, with Banda's grain over it", async () => {
  window = await startWindow({
    look: '[desk]\nmaterial = "system"\n',
  })
  const { page } = window
  const root = page.locator("html")
  // On Linux the window lets the desktop through for the compositor to
  // blur; Banda draws no picture, and lays its tint and grain over it.
  await expect(root).toHaveAttribute("data-material", "system")
  await expect(root).toHaveAttribute("data-glass", "")
  const drawn = await page.evaluate(() => ({
    picture: getComputedStyle(document.documentElement, "::before")
      .backgroundImage,
    grain: getComputedStyle(document.body, "::before").opacity,
  }))
  expect(drawn.picture).toBe("none")
  expect(drawn.grain).toBe("0.04")

  // The grain adds texture without painting coloured speckles on the desk.
  const grain = await page.evaluate(async () => {
    const { backgroundImage } = getComputedStyle(document.body, "::before")
    const tile = new Image()
    tile.src = JSON.parse(backgroundImage.slice(4, -1))
    await tile.decode()
    const canvas = document.createElement("canvas")
    canvas.width = tile.naturalWidth
    canvas.height = tile.naturalHeight
    const ctx = canvas.getContext("2d")!
    ctx.fillStyle = "gray"
    ctx.fillRect(0, 0, canvas.width, canvas.height)
    ctx.drawImage(tile, 0, 0)
    const { data } = ctx.getImageData(0, 0, canvas.width, canvas.height)
    const shades = new Set<number>()
    let neutral = true
    for (let i = 0; i < data.length; i += 4) {
      shades.add(data[i])
      if (data[i] !== data[i + 1] || data[i] !== data[i + 2]) neutral = false
    }
    return { neutral, shades: shades.size }
  })
  expect(grain.neutral).toBe(true)
  expect(grain.shades).toBeGreaterThan(1)
})

test("the window takes its look from look.toml, and again on each save", async () => {
  window = await startWindow({
    look: '[gaps]\ninner = 12\n[colors]\naccent = "#c2410c"\n',
  })
  const { page, dir } = window
  const file = join(dir, "config/look.toml")
  // Each settings file's schema is there for an editor (ADR 0016).
  await expect
    .poll(() => existsSync(join(dir, "config/schemas/look.schema.json")))
    .toBe(true)
  const { thread } = await draftTask(window)
  const root = page.locator("html")
  await expect(root).toHaveCSS("--gap-inner", "12px")
  // What has the focus takes the accent.
  await expect(thread).toHaveAttribute("data-focused", "true")
  await expect(root).toHaveCSS("--focus", "#c2410c")
  await page.screenshot({ path: "test-results/19-look.png" })

  // A broken file keeps the last good look, and the bar names its line.
  writeFileSync(file, "[gaps]\ninner = oops\n")
  const problem = page.getByRole("status", { name: /^The look: / })
  await expect(problem).toHaveAttribute("aria-label", /look\.toml:2:9: /)
  await expect(root).toHaveCSS("--gap-inner", "12px")

  writeFileSync(file, 'mode = "dark"\n[gaps]\ninner = 20\n')
  await expect(root).toHaveCSS("--gap-inner", "20px")
  await expect(root).toHaveClass(/\bdark\b/)
  await expect(problem).toBeHidden()
  await page.screenshot({ path: "test-results/20-look-dark.png" })
})
