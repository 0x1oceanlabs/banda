import type { Root } from "hast"
import { fromMarkdown } from "mdast-util-from-markdown"
import { gfmFromMarkdown } from "mdast-util-gfm"
import { toHast } from "mdast-util-to-hast"
import { gfm } from "micromark-extension-gfm"
import { defaultRehypePlugins } from "streamdown"
import { unified } from "unified"

// The same steps on the page and when reading a block back from its
// message. The sanitizer keeps the schemes of links and images to the
// web's. Streamdown's harden also blocked local file paths (ADR 0063).
export const htmlSteps = [
  defaultRehypePlugins.raw,
  defaultRehypePlugins.sanitize,
]

const html = unified().use(htmlSteps)

/** The structure of a reply as drawn, before the page adds its controls.
 * Keep raw HTML for the parser and sanitizer, never a browser document. */
export function bodyOf(markdown: string): Root {
  const tree = fromMarkdown(markdown, {
    extensions: [gfm()],
    mdastExtensions: [gfmFromMarkdown()],
  })
  return html.runSync(toHast(tree, { allowDangerousHtml: true })) as Root
}
