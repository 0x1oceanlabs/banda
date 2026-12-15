import { renderToStaticMarkup } from "react-dom/server"
import { expect, test } from "vitest"
import { Markdown } from "./markdown"

/**
 * Streamdown gives the box of a code block's actions no name:
 * `globals.css` finds it by the classes Streamdown writes on it. Not by a
 * child of its with `:has`, which costs the page a style pass at every
 * element added (`client/web/src/has.test.ts`). So a Streamdown that
 * writes other classes is said here, and not found in the window. A
 * table's box is Banda's own (`markdown-table.tsx`).
 */
test("Streamdown's unnamed boxes carry the classes the stylesheet finds them by", () => {
  const html = renderToStaticMarkup(
    <Markdown>{"```ts\nconst a = 1\n```\n"}</Markdown>
  )
  const boxOf = (inside: string) =>
    new RegExp(`<div class="([^"]*)"[^>]*><(?:div|table)[^>]*${inside}`).exec(
      html
    )?.[1]
  const actions = boxOf('data-streamdown="code-block-actions"')
  expect(actions).toContain("pointer-events-none")
  expect(actions).toContain("absolute")
})
