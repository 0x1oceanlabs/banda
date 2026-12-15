import { readFileSync } from "node:fs"
import { join, relative } from "node:path"
import { sources } from "@banda/ui/testing/architecture"
import { expect, test } from "vitest"

// A sub-agent's brief is a line of its row, "Claude asked … more", the
// kit's .s-brief, not long text: its own two marks, and no more.
const BRIEF =
  /data-clamped=\{all \? undefined : "brief"\}[\s\S]*?data-clamp-more=\{all \? undefined : ""\}/

/**
 * One "Show more" in a Thread (#3643): text clamps through `useClamp`
 * alone, so a message, a plan and a report open the same way.
 */
test("only clamp.tsx clamps a Thread's long text", () => {
  const folder = join(import.meta.dirname, "..", "..")
  // list: agents-clamps
  const allowed = new Set([
    // A question's "Show all: a picture" names what it hides; it is no
    // clamp of long text.
    "asking/Questions.tsx",
    "entries/parts/clamp.tsx",
  ])
  const clamping = sources(folder, { tests: false })
    .map((file) => relative(folder, file))
    .filter((file) => !allowed.has(file))
    .filter((file) =>
      /data-clamp(?:ed|-more)|["'>]\s*Show (?:full|the whole|less)\b/.test(
        readFileSync(join(folder, file), "utf8").replace(BRIEF, "")
      )
    )
  expect(clamping).toEqual([])
})
