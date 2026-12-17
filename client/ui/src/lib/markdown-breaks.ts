/**
 * A remark step that keeps each line of a paragraph a line, as a chat
 * does, where Markdown folds them into one: for what is written as a
 * message, as another Task's Agent's is (#2409).
 */
type Mdast = { type: string; value?: string; children?: Mdast[] }

export function lineBreaks() {
  return (tree: Mdast) => {
    const visit = (node: Mdast) => {
      // A formula has none, and is drawn by whether it has.
      if (!node.children) return
      node.children = node.children.flatMap((child) => {
        if (child.type !== "text") {
          visit(child)
          return [child]
        }
        return child
          .value!.split("\n")
          .flatMap((value, at) => [
            ...(at > 0 ? [{ type: "break" }] : []),
            ...(value ? [{ type: "text", value }] : []),
          ])
      })
    }
    visit(tree)
  }
}
