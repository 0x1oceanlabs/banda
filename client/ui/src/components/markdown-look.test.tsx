import { renderToStaticMarkup } from "react-dom/server"
import { expect, test } from "vitest"
import { Markdown } from "./markdown"

/**
 * Streamdown gives the box of a code block's actions, of a table's, and
 * the table's own box no name: `globals.css` finds them by the classes
 * Streamdown writes on them. Not by a child of theirs with `:has`, which
 * costs the page a style pass at every element added
 * (`client/web/src/has.test.ts`). So a Streamdown that writes other
 * classes is said here, and not found in the window.
 */
test("Streamdown's unnamed boxes carry the classes the stylesheet finds them by", () => {
  const html = renderToStaticMarkup(
    <Markdown>
      {"```ts\nconst a = 1\n```\n\n| a | b |\n|---|---|\n| 1 | 2 |\n"}
    </Markdown>
  )
  const boxOf = (inside: string) =>
    new RegExp(`<div class="([^"]*)"[^>]*><(?:div|table)[^>]*${inside}`).exec(
      html
    )?.[1]
  const actions = boxOf('data-streamdown="code-block-actions"')
  expect(actions).toContain("pointer-events-none")
  expect(actions).toContain("absolute")
  expect(boxOf('data-streamdown="table"')).toContain("overflow-x-auto")
  expect(
    /data-streamdown="table-wrapper"[^>]*><div class="([^"]*)"/.exec(html)?.[1]
  ).toContain("justify-end")
})
