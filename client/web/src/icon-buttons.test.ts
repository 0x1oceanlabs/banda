/**
 * Icon buttons have three sizes and one pressed look, in `@banda/ui`'s
 * Button (#4341; the inventory's second item, #4085): 28 px, `icon-sm`,
 * in the bar and the sidebar's foot, 24, `icon-xs`, in a head, 20,
 * `icon-row`, inside a row or a tab; pressed or on, `pressed:`, a
 * ghost one stands on a faint fill. Here no icon Button of the window
 * sets its own size, and nothing of the window's or an App's draws a
 * pressed look by hand.
 */
import { readdirSync, readFileSync } from "node:fs"
import { join, relative } from "node:path"
import { expect, test } from "vitest"

const SRC = __dirname
const APPS = join(__dirname, "../../../apps")

/** The sources under `folder`, but tests and what is built or fetched. */
function sources(folder: string): string[] {
  return readdirSync(folder, { withFileTypes: true }).flatMap((entry) => {
    const path = join(folder, entry.name)
    if (entry.isDirectory())
      return /^(node_modules|dist|target)$/.test(entry.name)
        ? []
        : sources(path)
    return /\.tsx$/.test(entry.name) && !entry.name.includes(".test.")
      ? [path]
      : []
  })
}

/** Each opening tag that takes an icon size, from its `<` to its `>`:
 * the first outside an attribute's "…" or a `{…}`. */
function iconTags(text: string): string[] {
  return [...text.matchAll(/size="icon[^"]*"/g)].map(({ index }) => {
    const from = text.lastIndexOf("<", index)
    let depth = 0
    let quote = ""
    for (let at = from + 1; at < text.length; at++) {
      const char = text[at]
      if (quote) quote = char === quote ? "" : quote
      else if (char === '"' && depth === 0) quote = char
      else if (char === "{") depth++
      else if (char === "}") depth--
      else if (char === ">" && depth === 0) return text.slice(from, at + 1)
    }
    return text.slice(from)
  })
}

/** A size of its own: the button's, or its icon's through `[&_svg]:`. */
const OWN_SIZE = /(?:^|[\s"'`:])size-\d/

/** A pressed look drawn by hand. */
const OWN_PRESSED = /(?:^|[\s"'`:-])pressed:[\w[]/

// list: icon-buttons-own-look
const ALLOWED = [
  // Awake's pills are a "pick one of few", the inventory's sixth (#4085, 6).
  "bar/awake/Awake.tsx",
]

test("the one icon Button: no icon size of its own, no pressed look by hand (#4341)", () => {
  expect(
    iconTags(
      '<Button size="icon-xs" onClick={() => a > b}>\n<X className="size-4" />'
    )
  ).toEqual(['<Button size="icon-xs" onClick={() => a > b}>'])
  const own = [
    ...sources(SRC).filter((path) => {
      const text = readFileSync(path, "utf8")
      return (
        OWN_PRESSED.test(text) ||
        iconTags(text).some((tag) => OWN_SIZE.test(tag))
      )
    }),
    // The Apps draw their own sizes, yet press as the window does.
    ...sources(APPS).filter((path) =>
      OWN_PRESSED.test(readFileSync(path, "utf8"))
    ),
  ]
  expect(own.map((path) => relative(SRC, path)).sort()).toEqual(ALLOWED)
})
