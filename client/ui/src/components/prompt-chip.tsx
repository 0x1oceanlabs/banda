import { Extension, Node } from "@tiptap/core"
import { closeHistory } from "@tiptap/pm/history"
import { Plugin, PluginKey, type Transaction } from "@tiptap/pm/state"
import { Decoration, DecorationSet } from "@tiptap/pm/view"
import {
  aside,
  CHIP_MARK,
  type ChipKind,
  KINDS,
  type Known,
  NOTHING_KNOWN,
  sourceOf,
  unchip,
  type Unknown,
  unknownIn,
} from "@banda/ui/lib/prompt"

/**
 * A chip in a prompt (ADR 0015, decision 2): one atom, which the caret
 * steps over and Backspace takes whole, showing what it points at with an
 * icon and a short name, the whole of it on hover, and writing it into
 * the text in its kind's way. A chip's removal is a step of its own to
 * undo, which brings it back with what it pointed at.
 */
export const Chip = Node.create({
  name: "chip",
  group: "inline",
  inline: true,
  atom: true,
  selectable: true,
  addAttributes() {
    return {
      kind: {
        default: "file",
        parseHTML: (el) => el.dataset.chip,
        renderHTML: ({ kind }) => ({ "data-chip": kind }),
      },
      value: {
        default: "",
        parseHTML: (el) => el.dataset.value,
        renderHTML: ({ value }) => ({ "data-value": value }),
      },
    }
  },
  parseHTML() {
    return [{ tag: "span[data-chip]" }]
  },
  // Where the document is drawn outside the editor's view, as a copy, a
  // drag or a send takes it (#495): what the chip writes, as the text
  // copy says it.
  renderHTML({ node, HTMLAttributes }) {
    return ["span", HTMLAttributes, sourceOf(node)]
  },
  // However it goes, a chip's removal is a step of its own to undo, apart
  // from the typing before and after it.
  dispatchTransaction({ transaction, next }) {
    if (!removesChip(transaction)) return next(transaction)
    next(closeHistory(transaction))
    next(closeHistory(this.editor.state.tr))
  },
  // A chip never changes, so its view is plain DOM, not React.
  addNodeView() {
    return ({ node }) => {
      const kind = KINDS[node.attrs.kind as ChipKind] ?? KINDS.file
      const value = String(node.attrs.value)
      const dom = document.createElement("span")
      dom.dataset.chip = node.attrs.kind
      dom.dataset.value = value
      dom.title = value
      dom.className = CHIP
      dom.append(icon(kind.icon, "filled" in kind), kind.label(value))
      return { dom }
    }
  },
})

/** Whether `tr` takes away a chip: one in what a step of it replaced. */
function removesChip(tr: Transaction): boolean {
  return tr.steps.some((step, at) => {
    let found = false
    step.getMap().forEach((from, to) =>
      tr.docs[at].nodesBetween(from, to, (node) => {
        found ||= node.type.name === "chip"
        return !found
      })
    )
    return found
  })
}

/** As inline code in a reply (ADR 0058, decision 1): a chip's corner, the
 * raised fill, and the weight of the text it sits in. */
export const CHIP =
  "mx-px inline-flex items-baseline gap-1 rounded-small bg-raised px-1 align-baseline [&.ProseMirror-selectednode]:ring-2 [&.ProseMirror-selectednode]:ring-ring/50"

/** How a chip's icon looks. */
export const CHIP_ICON = "size-3.5 shrink-0 self-center text-muted-foreground"

/** A chip's icon, drawn as the window's other icons are; `filled`, as a
 * satellite is. */
function icon(paths: readonly string[], filled: boolean): SVGSVGElement {
  const svg = document.createElementNS(SVG, "svg")
  for (const [name, value] of Object.entries({
    viewBox: "0 0 24 24",
    fill: "none",
    stroke: "currentColor",
    "stroke-width": "2",
    "stroke-linecap": "round",
    "stroke-linejoin": "round",
    "aria-hidden": "true",
    class: CHIP_ICON,
  }))
    svg.setAttribute(name, value)
  for (const d of paths) {
    const path = document.createElementNS(SVG, "path")
    path.setAttribute("d", d)
    if (filled) path.setAttribute("fill", "currentColor")
    svg.append(path)
  }
  return svg
}

const SVG = "http://www.w3.org/2000/svg"

/** What the editor is told the Harness and the Thread know, as its owner
 * says it: `tr.setMeta(KNOWN, known)`. */
export const KNOWN = new PluginKey<Known>("known")

/** How a word looks that is like a command or a skill the Harness has
 * not got: dotted under, as a slip is. */
export const UNKNOWN =
  "underline decoration-warning decoration-dotted underline-offset-3"

/**
 * A word that looks like a command or a skill the Harness has not got is
 * dotted under, and says on hover that it goes as words and which one it
 * is like (`unknownIn`): a chip is what works, and this is what will not.
 * Not the word the caret is in, which is still being typed.
 */
export const UnknownWords = Extension.create({
  name: "unknownWords",
  addProseMirrorPlugins: () => [
    new Plugin<Known>({
      key: KNOWN,
      state: {
        init: () => NOTHING_KNOWN,
        apply: (tr, was) => tr.getMeta(KNOWN) ?? was,
      },
      appendTransaction: (trs, _, state) =>
        trs.some((tr) => tr.docChanged) ? unchip(state) : undefined,
      props: {
        decorations(state) {
          const known = KNOWN.getState(state) ?? NOTHING_KNOWN
          const caret = state.selection.head
          const found: Decoration[] = []
          const rest = aside(known)
          state.doc.descendants((node, pos) => {
            if (!node.isTextblock) return true
            if (node.type.spec.code) return false
            const line = node.textBetween(0, node.content.size, "", CHIP_MARK)
            const first = pos === 0 && node.type.name === "paragraph"
            for (const word of unknownIn(line, first ? known : rest)) {
              const from = pos + 1 + word.start
              const to = pos + 1 + word.end
              if (caret >= from && caret <= to) continue
              found.push(
                Decoration.inline(from, to, {
                  class: UNKNOWN,
                  title: unknownTitle(word, line),
                })
              )
            }
            return false
          })
          return DecorationSet.create(state.doc, found)
        },
      },
    }),
  ],
})

/** What a word dotted under says on hover. */
export function unknownTitle(word: Unknown, line: string): string {
  const what = line.slice(word.start, word.end)
  const kind = word.kind === "command" ? "a command" : "a skill"
  const like =
    word.like === undefined ? "" : ` Like ${KINDS[word.kind].write(word.like)}?`
  return `${what} is not ${kind} here: it goes as words.${like}`
}
