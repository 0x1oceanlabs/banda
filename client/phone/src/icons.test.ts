import { readFileSync } from "node:fs"
import { join } from "node:path"
import { expect, test } from "vitest"

import { expo } from "../app.json"

const phone = join(__dirname, "..")
const link = "modules/banda-link/android/src/main"

test("Icon Composer lights the desktop sign's three tiles without its plate", () => {
  const icon = join(phone, expo.ios.icon)
  const { groups } = JSON.parse(readFileSync(join(icon, "icon.json"), "utf8"))
  const layer = groups[0].layers[0]["image-name"]
  const rects = (path: string) =>
    readFileSync(path, "utf8").match(/<rect [^>]+\/>/g)
  const tiles = rects(join(icon, "Assets", layer))
  expect(tiles).toHaveLength(3)
  expect(tiles).toEqual(
    rects(join(phone, "../desktop/icons/banda.svg"))?.slice(1)
  )
})

/** Check the dimensions and alpha channel in the PNG's IHDR. */
function png(path: string, size: number, alpha = false) {
  const bytes = readFileSync(join(phone, path))
  expect(bytes.subarray(1, 4).toString("latin1"), path).toBe("PNG")
  expect([bytes.readUInt32BE(16), bytes.readUInt32BE(20)], path).toEqual([
    size,
    size,
  ])
  if (alpha) expect(bytes[25], path).toBe(6) // RGBA
}

test("Android can mask and tint the sign separately from its background", () => {
  const { backgroundImage, foregroundImage, monochromeImage } =
    expo.android.adaptiveIcon
  // The files have the same dimensions. Swapping the background and the
  // monochrome layer would turn the themed sign into a solid disc.
  expect(expo.icon).toBe("./assets/icon.png")
  expect(expo.android.adaptiveIcon).toMatchObject({
    backgroundImage: "./assets/background.png",
    foregroundImage: "./assets/tiles.png",
    monochromeImage: "./assets/monochrome.png",
  })
  png(expo.icon, 1024)
  png(backgroundImage, 1024)
  png(foregroundImage, 1024, true)
  png(monochromeImage, 1024, true)
})

test("a notice uses a 24 dp silhouette instead of the full launcher icon", () => {
  const source = readFileSync(
    join(phone, link, "java/so/banda/link/Pushes.kt"),
    "utf8"
  )
  const icon = /\.setSmallIcon\(R\.drawable\.(\w+)\)/.exec(source)
  expect(icon).not.toBeNull()
  png(`${link}/res/drawable-xxxhdpi/${icon![1]}.png`, 24 * 4, true)
})
