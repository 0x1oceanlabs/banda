/**
 * An empty place or a stand-in is `@banda/ui`'s `Empty`, as the kit draws
 * it (#4393; the inventory's seventh item, #2742). Here no part of an
 * `Empty` in the window, the kit or an App takes a gap, a padding, a
 * margin, a type or a colour of the text from its call: its place only,
 * as `h-full`. A class kept in a constant apart from its tag is not read.
 */
import { join, relative } from "node:path"
import {
  code,
  drawingFiles,
  openingTags,
  tagStrings,
  READS_EVERY_FILE,
} from "@banda/ui/testing/architecture"
import { expect, test, vi } from "vitest"

// It parses every drawing file, as a process of its own.
vi.setConfig({ testTimeout: READS_EVERY_FILE })

const ROOT = join(__dirname, "../../..")

/** A gap, a padding, a margin (a negative one too), or a type or colour
 * of the text, under a variant too: what the kit's `Empty` gives each of
 * its parts. */
const LOOK =
  /(?:^|[\s:])-?(?:gap-|space-[xy]-|p[xytblrse]?-|m[xytblrse]?-|font-|leading-|tracking-|text-(?!(?:left|right|center|balance|pretty|nowrap|wrap|ellipsis|clip)\b))[\w[]/

/** Whether a tag of `source` is a part of an `Empty` with a look of its
 * own. */
const ownEmpty = (source: string) =>
  openingTags(
    source,
    /^<Empty(?:Header|Media|Title|Description|Content)?\b/
  ).some((tag) => tagStrings(tag).some((words) => LOOK.test(words)))

// list: empty-own-look
const ALLOWED = [
  // Its media and its line at its own sizes: its track's (#4420).
  "apps/files/pane/src/Facts.tsx",
]

test("an empty place is the kit's Empty, with no gap, padding, type or colour of its own (#4393)", () => {
  for (const [source, own] of [
    ['<Empty className="h-full">', false],
    ['<Empty className="gap-1 px-4 pt-9">', true],
    ['<EmptyDescription className="text-meta">', true],
    ['<EmptyTitle className="max-w-full truncate">', false],
    ['<EmptyMedia className="text-muted-foreground">', true],
    ['<Empty className="-mt-4 space-y-3">', true],
    ['<EmptyTitle className="font-semibold leading-tight">', true],
    ['<EmptyContent className="empty:hidden">', false],
  ] as const)
    expect(ownEmpty(source), source).toBe(own)
  const own = drawingFiles(ROOT)
    .filter((path) => path.endsWith(".tsx"))
    .filter((path) => ownEmpty(code(path)))
  expect(own.map((path) => relative(ROOT, path)).sort()).toEqual(ALLOWED)
})
