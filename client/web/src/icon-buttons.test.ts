/**
 * Icon buttons have three sizes and one pressed look, in `@banda/ui`'s
 * Button (#4341; the inventory's second item, #4085): 28 px, `icon-sm`,
 * in the bar and the sidebar's foot, 24, `icon-xs`, in a head, 20,
 * `icon-row`, inside a row or a tab; pressed or on, `pressed:`, a
 * ghost one stands on a faint fill. Here no icon Button of the window
 * sets its own size, and nothing of the window's or an App's draws a
 * pressed look by hand.
 */
import { existsSync } from "node:fs"
import { join, relative } from "node:path"
import {
  code,
  openingTags,
  parts,
  sources,
} from "@banda/ui/testing/architecture"
import { expect, test } from "vitest"

const SRC = __dirname
const ROOT = join(__dirname, "../../..")

/** The `.tsx` files under `folder`, but tests. */
const drawn = (folder: string) =>
  sources(folder, { tests: false }).filter((path) => path.endsWith(".tsx"))

/** The Apps' panes. The platform parts' pressed looks are "pick one",
 * the inventory's sixth (#4085, 6). */
const panes = () =>
  [...parts(ROOT).values()]
    .filter((folder) => folder.startsWith(join(ROOT, "apps")))
    .map((folder) => join(folder, "pane/src"))
    .filter((folder) => existsSync(folder))
    .flatMap(drawn)

/** Each opening tag that takes an icon size. */
const iconTags = (source: string) => openingTags(source, /size="icon[^"]*"/g)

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
    ...drawn(SRC).filter((path) => {
      const source = code(path)
      return (
        OWN_PRESSED.test(source) ||
        iconTags(source).some((tag) => OWN_SIZE.test(tag))
      )
    }),
    // The Apps draw their own sizes, yet press as the window does.
    ...panes().filter((path) => OWN_PRESSED.test(code(path))),
  ]
  expect(own.map((path) => relative(SRC, path)).sort()).toEqual(ALLOWED)
})
