import { readFileSync } from "node:fs"
import { join, relative } from "node:path"
import { sources } from "@banda/ui/testing/architecture"
import { expect, test } from "vitest"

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
      /data-clamp(?:ed|-more)(?![:\w-])|["'>]\s*Show (?:full|the whole|less|more|all)\b/.test(
        // Its words, not what a comment says of them.
        readFileSync(join(folder, file), "utf8").replace(
          /\/\*[\s\S]*?\*\/|\/\/.*$/gm,
          ""
        )
      )
    )
  expect(clamping).toEqual([])
})
