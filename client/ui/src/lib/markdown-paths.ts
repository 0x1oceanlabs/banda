/**
 * The Markdown steps for what a reply names in plain words: a `file://`
 * link becomes its path, and a path in plain text is marked for the
 * window to look at (ADR 0063, decision 2), as is a bare reference to a
 * pull request, an issue or a commit (ADR 0154, decision 1). What they
 * mark is drawn by `markdown-file.tsx` and `markdown-link.tsx`.
 */
import { textRefs } from "./bare-refs"
import { filePath, textPaths } from "./file-links"

type Mdast = { type: string; url?: string; children?: Mdast[] }
type Hast = {
  type: string
  tagName?: string
  value?: string
  properties?: Record<string, unknown>
  children?: Hast[]
}

/** The tag a path in plain text is marked with. */
export const TEXT_PATH = "banda-path"

/** The tag a bare reference in plain text is marked with. */
export const TEXT_REF = "banda-ref"

/** A remark step: a link to a `file://` URL links to its path instead, as
 * one to a path does; the window shows no `file:` link otherwise. */
export function fileUrls() {
  return (tree: Mdast) => {
    const visit = (node: Mdast) => {
      if ((node.type === "link" || node.type === "definition") && node.url)
        node.url = filePath(node.url) ?? node.url
      node.children?.forEach(visit)
    }
    visit(tree)
  }
}

/** Where a path in text is no path: in code, or a link. */
const APART = new Set(["a", "code", "pre"])

/** A rehype step, after the sanitizer: each path in plain text is marked
 * as a {@link TEXT_PATH} element of its words, and each bare reference as
 * a {@link TEXT_REF} one. */
export function proseFiles() {
  return (tree: Hast) => {
    const visit = (node: Hast) => {
      if (!node.children || (node.tagName && APART.has(node.tagName))) return
      let marks = false
      const children = node.children.flatMap((child) => {
        if (child.type !== "text") {
          visit(child)
          return [child]
        }
        const found = marked(child.value ?? "")
        marks ||= found !== null
        return found ?? [child]
      })
      if (marks) node.children = children
    }
    visit(tree)
  }
}

/** `text` as text and the paths and bare references in it, each marked;
 * none when it has none. A reference inside a path is the path's. */
function marked(text: string): Hast[] | null {
  const paths = text.includes("/") ? textPaths(text) : []
  const refs = textRefs(text)
  if (paths.length === 0 && refs.length === 0) return null
  const found = [
    ...paths.map((path) => ({ ...path, tagName: TEXT_PATH })),
    ...refs.map((ref) => ({ ...ref, tagName: TEXT_REF })),
  ].sort((a, b) => a.start - b.start)
  const nodes: Hast[] = []
  let at = 0
  for (const { start, text: words, tagName } of found) {
    if (start < at) continue
    if (start > at) nodes.push({ type: "text", value: text.slice(at, start) })
    nodes.push({
      type: "element",
      tagName,
      properties: {},
      children: [{ type: "text", value: words }],
    })
    at = start + words.length
  }
  if (at < text.length) nodes.push({ type: "text", value: text.slice(at) })
  return nodes
}
