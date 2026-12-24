import type { Nodes, Root } from "hast"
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

/** The most elements one in another that are drawn, Chromium's own limit
 * for HTML. At some 1200 the page runs out of stack as it draws or removes
 * them, where no error boundary catches it (#5185). */
const DEEPEST = 512

/** What a text nested deeper than is drawn is refused with. */
export class TooDeep extends Error {}

/** Refuses a tree nested too deep to draw. */
export const notTooDeep = () => (tree: Root) => {
  let level: Nodes[] = [tree]
  for (let depth = 0; level.length > 0; depth++) {
    if (depth > DEEPEST) throw new TooDeep(`over ${DEEPEST} in one another`)
    level = level.flatMap((node) => ("children" in node ? node.children : []))
  }
}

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
