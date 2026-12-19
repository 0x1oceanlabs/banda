/**
 * Pick one of a few is `@banda/ui`'s `Segments` (#4386; the inventory's
 * sixth item, #2742): one track at 6% of the text, the one picked on the
 * background with a line. Here no group of the window, the kit or an App
 * draws a track of its own: a `radiogroup`, `tablist` or `group` 2 px
 * inside a fill or a line. A class kept in a constant apart from its tag
 * is not read.
 */
import { join, relative } from "node:path"
import { code, drawingFiles, openingTags } from "@banda/ui/testing/architecture"
import { expect, test } from "vitest"

const ROOT = join(__dirname, "../../..")
const OWNER = "client/ui/src/components/segments.tsx"

/** The `.tsx` files that draw, but tests and the owner. */
const drawn = () =>
  drawingFiles(ROOT).filter(
    (path) => path.endsWith(".tsx") && relative(ROOT, path) !== OWNER
  )

/** Each opening tag of a group of choices, its role anywhere in it. */
const groups = (source: string) =>
  openingTags(source, /^<\w/).filter((tag) =>
    /\brole="(?:radiogroup|tablist|group)"/.test(tag)
  )

/** A group whose strings, read as one class list, draw a track: 2 px or
 * 1 px inside, on a fill or in a line. */
function drawsTrack(tag: string): boolean {
  const classes = [...tag.matchAll(/"([^"]*)"|'([^']*)'|`([^`]*)`/g)]
    .map(([, double, single, back]) => double ?? single ?? back)
    .join(" ")
  return (
    /(?:^|\s)p-(?:0\.5|px)(?=\s|$)/.test(classes) &&
    /(?:^|\s)(?:bg-[\w[]|border(?=\s|$))/.test(classes)
  )
}

// list: segments-own-look
const ALLOWED = [
  // The Apps' and the platform parts' own, each its track's to move
  // (#4388).
  "apps/agents/pane/src/composer/HowPicker.tsx",
  // A Project sign's ways, a tab strip: the tabs' slice moves it (#4386).
  "client/web/src/settings/SignField.tsx",
  "platform/harnesses/pane/src/parts.tsx",
]

test("a pick-one is Segments, with no track of its own (#4386)", () => {
  for (const [tag, is] of [
    [
      '<div role="radiogroup" className="flex rounded-control border p-0.5">',
      true,
    ],
    [
      `<div role="group" className={cn("inline-flex bg-muted/60 p-0.5", x)}>`,
      true,
    ],
    [
      '<div role="group" aria-label="How long" className="flex gap-1 px-2">',
      false,
    ],
  ] as const)
    expect(drawsTrack(tag), tag).toBe(is)
  const own = drawn().filter((path) => groups(code(path)).some(drawsTrack))
  expect(own.map((path) => relative(ROOT, path)).sort()).toEqual(ALLOWED)
})
