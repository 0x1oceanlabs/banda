/**
 * A popover is one of two kinds, in `@banda/ui`'s `PopoverContent`
 * (#4350; the inventory's third item, #4085): a `card`, 320 wide and
 * 12 px inside, or a `menu`, 288 wide and 4 px inside, and 384 when it is
 * `wide`, a list. Here no popover of the window or an App takes a
 * width, a padding or a gap of its own.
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

/** The `.tsx` files of the window and of the Apps' and platform parts'
 * panes, but tests. */
const drawn = () =>
  [
    SRC,
    ...[...parts(ROOT).values()]
      .map((folder) => join(folder, "pane/src"))
      .filter((folder) => existsSync(folder)),
  ]
    .flatMap((folder) => sources(folder, { tests: false }))
    .filter((path) => path.endsWith(".tsx"))

/** Each `<PopoverContent …>`, to its `>`. */
const popovers = (source: string) => openingTags(source, /<PopoverContent\b/g)

/** A width, a height, a padding or a gap of its own, in a class, under
 * a variant too, or in a style. */
const OWN =
  /(?:^|[\s"'`:])(?:max-|min-)?(?:w|h|size|p[xytrblse]?|gap)-[\w[]|style=\{/

// list: popovers-own-look
const ALLOWED = [
  // The Apps' and the platform parts' own, each its track's to move
  // (#4357).
  "apps/agents/pane/src/composer/HowPicker.tsx",
  "apps/agents/pane/src/composer/WhoPicker.tsx",
  "apps/agents/pane/src/entries/parts/Reactions.tsx",
  "apps/agents/pane/src/lines/limit.tsx",
  "apps/agents/pane/src/thread/Details.tsx",
  "apps/agents/pane/src/thread/Start.tsx",
  "apps/browser/pane/src/Lend.tsx",
  "apps/clock/pane/src/Clock.tsx",
  "apps/git/pane/src/BranchPicker.tsx",
  "platform/harnesses/pane/src/LimitsWidget.tsx",
]

test("a popover is a card or a menu, with no width, padding or gap of its own (#4350)", () => {
  expect(
    popovers('<PopoverContent onClose={() => a > b} className="w-80">x')
  ).toEqual(['<PopoverContent onClose={() => a > b} className="w-80">'])
  const own = drawn().filter((path) =>
    popovers(code(path)).some((tag) => OWN.test(tag))
  )
  expect(own.map((path) => relative(ROOT, path)).sort()).toEqual(ALLOWED)
})
