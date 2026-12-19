/**
 * A tab is `@banda/ui`'s, as the kit draws it (#4386; the inventory's
 * sixth item, #2742): `TabsTrigger`, or `TAB` on a strip drawn by hand
 * with keys of its own. Here no `role="tab"` of the window, the kit or an
 * App takes a look of its own.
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

/** The kit's tab, imported where a strip is drawn by hand. */
const KIT = /import \{[^}]*\bTAB\b[^}]*\} from "@banda\/ui\/components\/tabs"/

/** A fill, a shadow, a ring or a colour of the text, under a variant
 * too: a look, where beside the kit's a tab takes only its place. */
const LOOK =
  /(?:^|[\s:])(?:bg-|shadow-|ring-|text-(?!(?:ui|meta|small|xs|left|right|center|nowrap|wrap|ellipsis|clip|balance|pretty)\b))[\w[]/

/** Whether `source` draws a tab of its own: a `role="tab"` whose classes
 * are not the kit's `TAB`, or a tab that adds a look to the kit's. */
function ownTab(source: string): boolean {
  const kit = KIT.test(source)
  return openingTags(source, /^<\w/).some((tag) => {
    const trigger = /^<TabsTrigger\b/.test(tag)
    if (!trigger && !/\brole="tab"/.test(tag)) return false
    if (!trigger && !(kit && /\bTAB\b/.test(tag))) return true
    return tagStrings(tag).some((words) => LOOK.test(words))
  })
}

// list: tabs-own-look
const ALLOWED = [
  // A Pane's own tabs, with their ×, drag and the card's focus: a card's
  // (the card shell's item, #2742, 8th) and the old Deck's.
  "client/web/src/card/Tabs.tsx",
  "client/web/src/tiling/Tabs.tsx",
  // A browser's pages, not a control.
  "apps/browser/pane/src/BrowserPane.tsx",
  // The Apps' and the platform parts' own, each its track's to move
  // (#4392).
  "apps/files/pane/src/views/sheet.tsx",
  "platform/harnesses/pane/src/UsagePane.tsx",
].sort()

test("a tab is the kit's, with no look of its own (#4386)", () => {
  const imported = 'import { TAB } from "@banda/ui/components/tabs"\n'
  for (const [source, own] of [
    [`${imported}<b role="tab" className={cn(TAB, "gap-1")} />`, false],
    ['const TAB = "h-7"\nconst x = <b role="tab" className={TAB} />', true],
    ['<b role="tab" className="bg-accent" />', true],
    ['<TabsTrigger value="a" className="gap-1" />', false],
    ['<TabsTrigger value="a" className="bg-background shadow-float" />', true],
    [`${imported}<b role="tab" className={cn(TAB, "bg-accent")} />`, true],
  ] as const)
    expect(ownTab(source), source).toBe(own)
  const own = drawingFiles(ROOT)
    .filter((path) => path.endsWith(".tsx"))
    .filter((path) => ownTab(code(path)))
  expect(own.map((path) => relative(ROOT, path)).sort()).toEqual(ALLOWED)
})
