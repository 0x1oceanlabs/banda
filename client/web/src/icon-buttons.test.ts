/**
 * Icon buttons have three sizes and one pressed look, in `@banda/ui`'s
 * Button (#4341; the inventory's second item, #4085): 28 px, `icon-sm`,
 * in the bar and the sidebar's foot, 24, `icon-xs`, in a head, 20,
 * `icon-row`, inside a row or a tab; pressed or on, `aria-pressed`, a
 * ghost one stands on a faint fill. Here no icon Button of the window
 * sets its own size, and nothing draws a pressed look by hand.
 */
import { readdirSync, readFileSync } from "node:fs"
import { join, relative } from "node:path"
import { expect, test } from "vitest"

const SRC = __dirname

/** The window's sources, but its tests. */
function sources(folder: string): string[] {
  return readdirSync(folder, { withFileTypes: true }).flatMap((entry) => {
    const path = join(folder, entry.name)
    if (entry.isDirectory()) return sources(path)
    return /\.tsx$/.test(entry.name) && !entry.name.includes(".test.")
      ? [path]
      : []
  })
}

/** Each opening tag that takes an icon size, from its `<` to its end. */
function iconTags(text: string): string[] {
  return [...text.matchAll(/size="icon[^"]*"/g)].map(({ index }) => {
    const from = text.lastIndexOf("<", index)
    const end = text.slice(index).search(/\n\s*\/?>/)
    return text.slice(from, end < 0 ? undefined : index + end)
  })
}

/** A size of its own: the button's, or its icon's through `[&_svg]:`. */
const OWN_SIZE = /(?:^|[\s"'`:])size-\d/

/** A pressed look drawn by hand. */
const OWN_PRESSED = /aria-pressed:/

// list: icon-buttons-own-look
const ALLOWED = [
  // Awake's pills are a "pick one of few", the inventory's sixth (#4085, 6).
  "bar/awake/Awake.tsx",
]

test("the one icon Button: no icon size of its own, no pressed look by hand (#4341)", () => {
  expect(
    iconTags('<Button\n  size="icon-xs"\n  className="size-5"\n/>')
  ).toEqual(['<Button\n  size="icon-xs"\n  className="size-5"'])
  const own = sources(SRC).filter((path) => {
    const text = readFileSync(path, "utf8")
    return (
      OWN_PRESSED.test(text) || iconTags(text).some((tag) => OWN_SIZE.test(tag))
    )
  })
  expect(own.map((path) => relative(SRC, path)).sort()).toEqual(ALLOWED)
})
