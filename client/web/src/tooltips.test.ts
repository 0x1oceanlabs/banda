/**
 * A tip is Banda's one tooltip, `TIP` of `@banda/ui` (#4428; the
 * inventory's ninth item, #2742): no class string draws one by hand, the
 * text's colour as its ground and its ground as the text. A `Button`'s
 * title shows through it (`client/ui/src/components/tooltip.test.tsx`).
 */
import { join, relative } from "node:path"
import { code, drawingFiles } from "@banda/ui/testing/architecture"
import { READS_EVERY_FILE } from "@banda/ui/testing/reads-every-file"
import { expect, test, vi } from "vitest"

vi.setConfig({ testTimeout: READS_EVERY_FILE })

const ROOT = join(__dirname, "../../..")
const OWNER = "client/ui/src/components/tooltip.tsx"

/** A class string with the text's colour as its ground, whole, and the
 * ground as its text: a tip's look. */
const TIP_LOOK =
  /["'`](?=[^"'`]*(?<![\w:-])bg-foreground(?![\w/-]))(?=[^"'`]*\btext-background\b)[^"'`]*["'`]/

// list: tip-own
const ALLOWED = [
  // A count on a badge, not a tip.
  "client/ui/src/components/badge.tsx",
]

test("a tip is TIP, drawn by no one else (#4428)", () => {
  for (const [source, own] of [
    ['"rounded-small bg-foreground px-2 text-meta text-background"', true],
    ['"bg-foreground text-background"', true],
    ['"bg-foreground/30 text-background"', false],
    ['"hover:bg-foreground text-background"', false],
    ['"bg-foreground text-foreground"', false],
  ] as const)
    expect(TIP_LOOK.test(source), source).toBe(own)
  const own = drawingFiles(ROOT)
    .filter((path) => /\.tsx?$/.test(path))
    .map((path) => relative(ROOT, path))
    .filter((path) => path !== OWNER && TIP_LOOK.test(code(join(ROOT, path))))
  expect(own.sort()).toEqual(ALLOWED)
  expect(TIP_LOOK.test(code(join(ROOT, OWNER)))).toBe(true)
})
