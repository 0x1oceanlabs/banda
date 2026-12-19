/**
 * A list's heading is one, `@banda/ui`'s `HEADING` and `HeadingCount`
 * (#4358; the inventory's fourth item, #4085), and a menu's label is the
 * kit's, `MENU_LABEL`. Here no list counts a heading by hand, "· 3", and
 * no menu's label takes a text size of its own.
 */
import { readdirSync, readFileSync } from "node:fs"
import { join, relative } from "node:path"
import { expect, test } from "vitest"

const SRC = __dirname

/** The window's sources, but its tests. */
function sources(folder: string): string[] {
  return readdirSync(folder, { withFileTypes: true }).flatMap((entry) => {
    const path = join(folder, entry.name)
    if (entry.isDirectory()) return sources(path)
    return /\.tsx$/.test(entry.name) && !entry.name.includes(".test.")
      ? [path]
      : []
  })
}

/** The lists that head their sections. */
const LISTS = ["sidebar/list", "sidebar/cards", "next/Overview.tsx"]

/** A count written after a heading's word by hand, in JSX: "· {n}" or
 * {" · "}{n}. A title's words, `${named} · ${note}`, are no heading's. */
const COUNT = /(?:^|[>}])\s*·\s*\{|["'`]\s*·\s*["'`]\}\s*\{/m

/** A menu's label with a text size of its own. */
const LABEL_SIZE =
  /(?:<(?:DropdownMenu|ContextMenu)Label\b[^>]*className=(?:"|\{cn\()[^>]*|MENU_LABEL,[^)]*)\btext-(?:meta|ui|small|title)\b/

// list: headings-own-look
const ALLOWED: string[] = []

test("a list's heading counts as the one heading does, and a menu's label is the kit's (#4358)", () => {
  for (const hand of ["<span>· {n}</span>", '{" · "}{n}', "{label}\n  · {n}"])
    expect(COUNT.test(hand)).toBe(true)
  expect(
    LABEL_SIZE.test('<DropdownMenuLabel className="flex text-meta">')
  ).toBe(true)
  const lists = LISTS.flatMap((path) =>
    path.endsWith(".tsx") ? [join(SRC, path)] : sources(join(SRC, path))
  )
  const own = [
    ...lists.filter((path) => COUNT.test(readFileSync(path, "utf8"))),
    ...sources(SRC).filter((path) =>
      LABEL_SIZE.test(readFileSync(path, "utf8"))
    ),
  ]
  expect(own.map((path) => relative(SRC, path)).sort()).toEqual(ALLOWED)
})
