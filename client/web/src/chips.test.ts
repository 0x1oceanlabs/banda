/**
 * A chip, a pill, a tag or a count is `@banda/ui`'s `Badge`, in one of the
 * kit's variants (#4361; the inventory's fifth item, #2742): `chip`,
 * `quiet`, `pill`, `tag` or `count`. Here no element of the window, the
 * kit or an App draws one of its own: a round or small corner, a fill and
 * the meta or small type, in the strings of one tag. A class kept in a
 * constant apart from its tag is not read.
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

/** The `.tsx` files that draw, but tests. */
const drawn = () => drawingFiles(ROOT).filter((path) => path.endsWith(".tsx"))

/** Each opening tag but a `Badge`'s and those of a text that only has a
 * corner and a fill: a field, a block of code, a key. */
const tags = (source: string) =>
  openingTags(source, /^<(?!Badge\b|input\b|pre\b|kbd\b)\w/)

/** A tag whose strings, read as one class list, draw a chip: a small or
 * round corner, a fill, the meta or small type; and not a square, which
 * is a mark. */
function drawsChip(tag: string): boolean {
  const classes = tagStrings(tag).join(" ")
  const has = (word: RegExp) =>
    new RegExp(`(?:^|\\s)${word.source}(?=\\s|$)`).test(classes)
  return (
    has(/rounded-(?:small|full)/) &&
    has(/bg-(?!transparent\b)[\w[/\]()%.,-]+/) &&
    has(/text-(?:meta|small|xs)/) &&
    !has(/size-[\d.]+/)
  )
}

// list: chips-own-look
const ALLOWED = [
  // A tip or a measure, solid foreground: the tooltips' item (#2742, 9th).
  "client/ui/src/components/fade-text.tsx",
  "client/ui/src/components/width-marks.tsx",
  "client/web/src/sidebar/list/Edge.tsx",
  // The Group's handle, which is dragged, not read.
  "client/web/src/tiling/Strip.tsx",
  // An App's steps to pick from: the "pick one" item (#2742, 6th).
  "apps/agents/pane/src/asking/QuestionForm.tsx",
  // The Apps' own, each its track's to move (#4368).
  "apps/agents/pane/src/list/MoveThread.tsx",
  "apps/agents/pane/src/thread/CrewPane.tsx",
  "apps/agents/pane/src/thread/Transcript.tsx",
  "apps/browser/pane/src/Extensions.tsx",
  "apps/browser/pane/src/Lend.tsx",
  "apps/files/pane/src/SearchView.tsx",
  "apps/git/pane/src/BranchPicker.tsx",
  "apps/terminal/pane/src/TerminalPane.tsx",
].sort()

test("a chip is a Badge, with no corner, fill and type of its own (#4361)", () => {
  for (const [tag, is] of [
    [
      '<span className="shrink-0 rounded-small bg-muted px-1.5 text-meta">',
      true,
    ],
    [`<span className={cn("rounded-small bg-muted", 'text-meta')}>`, true],
    ['<span className="rounded-full bg-muted text-meta size-6">', false],
    ['<span className="rounded-small hover:bg-muted text-meta">', false],
  ] as const)
    expect(drawsChip(tag), tag).toBe(is)
  const own = drawn().filter((path) => tags(code(path)).some(drawsChip))
  expect(own.map((path) => relative(ROOT, path)).sort()).toEqual(ALLOWED)
})
