/**
 * A rule with `:has` styles the element that has, and no other (#2448).
 *
 * A rule that styles another element by what one has, as Tailwind's
 * `group-has-*` does, makes Chromium work the whole page's style out
 * again at every element added or taken out anywhere: 40 ms for each row
 * a Thread gained, with eight long Tasks open
 * (`docs/research/2026-12-07-window-responsiveness.md`). It costs by
 * being in the page, wherever it is used, so none is allowed in the files
 * that draw.
 *
 * Instead: the element that has says it in a variable its parts read
 * (`has-[…]:[--name:value]`, and `[prop:var(--name,…)]` on the part); or
 * the part asks its own siblings (`has-[~…]`, `[&>.a~.b]`); or the state
 * is a `data-` attribute the code sets, read with `group-data-*`.
 */
import { readFileSync } from "node:fs"
import { join, relative } from "node:path"
import { drawingFiles } from "@banda/ui/testing/architecture"
import { READS_EVERY_FILE } from "@banda/ui/testing/reads-every-file"
import { expect, test, vi } from "vitest"

vi.setConfig({ testTimeout: READS_EVERY_FILE })

const root = join(import.meta.dirname, "../../..")

/** `text` from `at`, which opens a bracket, to the one that closes it. */
function closed(text: string, at: number): number {
  let depth = 0
  for (let to = at; to < text.length; to++) {
    if ("([".includes(text[to])) depth++
    else if (")]".includes(text[to]) && --depth === 0) return to
  }
  return text.length
}

/** Whether a selector styles another element by what one has: after a
 * `:has(…)` and the rest of its own compound comes a combinator and more;
 * or any element may be the one that has, as in `.a > :has(.b)`. */
function stylesAnother(selector: string): boolean {
  for (
    let at = selector.indexOf(":has(");
    at !== -1;
    at = selector.indexOf(":has(", at + 1)
  ) {
    // The one that has is named: by more than `:not(` and the like
    // around it.
    const before = selector.slice(0, at).replace(/(?::[\w-]+\()+$/, "")
    if (before === "" || /[\s>+~,(]$/.test(before)) return true
    // How many brackets are open around it.
    let around = 0
    for (const char of selector.slice(0, at))
      around += char === "(" ? 1 : char === ")" ? -1 : 0
    let to = closed(selector, at + 4) + 1
    for (;;) {
      // The rest of its own compound is still the same element.
      while (to < selector.length && !/[\s>+~,){]/.test(selector[to])) {
        if ("([".includes(selector[to])) to = closed(selector, to) + 1
        else to += selector[to] === "\\" ? 2 : 1
      }
      // Out of the brackets around it, past their other selectors.
      if (around === 0 || !/^\s*[,)]/.test(selector.slice(to))) break
      for (let depth = 0; to < selector.length; to++) {
        if (selector[to] === "(") depth++
        else if (selector[to] === ")" && depth-- === 0) break
      }
      around--
      to++
    }
    if (/^\s*(?:[>+~]\s*|\s)[^\s,)>+~{]/.test(selector.slice(to))) return true
  }
  return false
}

/** The Tailwind classes in `source` that style another element by what
 * one has. */
function classes(source: string): string[] {
  const found: string[] = []
  for (const [word] of source.matchAll(/[^\s"'`]+/g)) {
    // `group-has-*` and `peer-has-*`: a descendant, or a later sibling.
    if (/(?:^|:)(?:group|peer)-has-/.test(word)) found.push(word)
    // `has-[…]:*:…` and `has-[…]:[&>…]:…`: a child of the one that has.
    else if (
      /(?:^|:)(?:not-)?has-(?:\[(?:[^[\]]|\[[^\]]*\])*\]|[\w=-]+):.*(?:\*\*?:|\[&)/.test(
        word
      )
    )
      found.push(word)
    // A selector written out, in a variant of its own or in `in-[…]`:
    // read as Tailwind makes it, with the class where `&` is.
    else
      for (let at = word.indexOf("["); at !== -1;) {
        const to = closed(word, at)
        const written = word.slice(at + 1, to).replaceAll("_", " ")
        const selector = written.includes("&")
          ? written.replaceAll("&", ".x")
          : `${written} .x`
        if (written.includes(":has(") && stylesAnother(selector)) {
          found.push(word)
          break
        }
        at = word.indexOf("[", to)
      }
  }
  return found
}

/** The rules of a stylesheet that do: by their selector, or by a rule
 * nested in one whose selector has `:has`. */
function rules(sheet: string): string[] {
  const found: string[] = []
  const plain = sheet.replace(/\/\*[\s\S]*?\*\//g, "")
  /** Whether each block now open was opened by a selector with `:has`. */
  const open: boolean[] = []
  let from = 0
  for (let at = 0; at < plain.length; at++) {
    const char = plain[at]
    if (char === ";") from = at + 1
    else if (char === "}") {
      open.pop()
      from = at + 1
    } else if (char === "{") {
      const selector = plain.slice(from, at).trim()
      const rule = !selector.startsWith("@")
      if (rule && (stylesAnother(selector) || open.some(Boolean)))
        found.push(selector.replace(/\s+/g, " "))
      open.push(rule && selector.includes(":has("))
      from = at + 1
    }
  }
  return found
}

/** The examples' classes as they are written: Tailwind reads this file
 * too, and would make a rule of each class it found whole. */
const written = (classes: string) => classes.replaceAll("h@s", "has")

test("the check knows a rule that styles another element by what one has", () => {
  expect(
    classes(
      written(
        "group-h@s-data-[slot=a]/item:pt-2 h@s-[>a]:[&>input]:pt-3 h@s-[>a]:*:m-0 peer-h@s-checked:block [&:h@s(>a)_b]:p-0 dark:group-h@s-[:focus]/x:ring-0 h@s-[>[data-a=b]]:[&>[role=c],[role=d]]:mt-px [.a:h@s(.b)_&]:p-0 in-[.g:h@s(:focus)]:ring-0"
      )
    )
  ).toHaveLength(9)
  expect(
    classes(
      written(
        "h@s-[>svg]:gap-2 *:h@s-[>a]:flex h@s-[~input]:pt-2 [&>input:h@s(~[data-a])]:pt-3 [&:not(:h@s(~[data-a]))]:mb-0 h@s-[>a]:h@s-[:focus-visible]:ring-3 h@s-[[data-b]:focus]:[--time:hidden] group-data-[a=b]/x:p-0"
      )
    )
  ).toEqual([])
  expect(
    rules(`
      .a:has(.b) .c { top: 0 }
      .a:has(> .b) > .c { top: 0 }
      .c:is(:where(.g):has(.b) *) { top: 0 }
      .a:has(.b) { & .c { top: 0 } }
      :where([x], .w > :first-child:not(:has(table))) button { top: 0 }
      :is(.x, .y) > :has(> .b) { top: 0 }
    `)
  ).toHaveLength(6)
  expect(
    rules(`
      .a:has(.b):not([c]), .d .a:has(> .b) { --x: 1 }
      .a:not(:has(~ .b)) { top: 0 }
      :is(.x) > .y:has(> .b):hover { top: 0 }
      @media (pointer: coarse) { .a:has(.b) { top: 0 } }
      .a { & .c:has(.b) { top: 0 } }
    `)
  ).toEqual([])
})

test("a rule with :has styles the element that has, and no other (#2448)", () => {
  const found = drawingFiles(root).flatMap((file) => {
    const source = readFileSync(file, "utf8")
    const those = file.endsWith(".css") ? rules(source) : classes(source)
    return those.map((each) => `${relative(root, file)}: ${each}`)
  })
  expect(found).toEqual([])
})
