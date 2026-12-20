#!/usr/bin/env node
// Writes `src/marks.ts`: Banda's Mark, still, one drawing for each state a
// list's row shows. The drawing is the design kit's
// (`docs/design/kit/mark.js`, the Mark as approved in ADR 0099), run here
// over just enough of a document to take its still pose out as SVG. The
// frame draws that with react-native-svg; a test holds the file to this
// script's word.
//
//   node client/phone/scripts/marks.mjs          # writes src/marks.ts
//   node client/phone/scripts/marks.mjs --print  # prints it
import { readFileSync, writeFileSync } from "node:fs"
import { dirname, join } from "node:path"
import { fileURLToPath } from "node:url"

const here = dirname(fileURLToPath(import.meta.url))

/** The states a row's Mark has, by the kit's names. */
const STATES = [
  "asks",
  "failed",
  "done",
  "woke",
  "open",
  "later",
  "waits_on",
  "working",
]

/** An element that keeps its attributes and children, and says them as
 * markup. */
class Node {
  constructor(tag) {
    this.tag = tag
    this.attrs = new Map()
    this.children = []
    this.style = {}
    this.textContent = ""
  }
  setAttribute(name, value) {
    this.attrs.set(name, String(value))
  }
  removeAttribute(name) {
    this.attrs.delete(name)
  }
  appendChild(child) {
    this.children.push(child)
    return child
  }
  removeChild(child) {
    this.children = this.children.filter((one) => one !== child)
  }
  get firstChild() {
    return this.children[0]
  }
  closest() {
    return null
  }
  get innerHTML() {
    return this.children.map((child) => child.outer()).join("")
  }
  outer() {
    const attrs = [...this.attrs]
      .map(([name, value]) => ` ${name}="${value}"`)
      .join("")
    return `<${this.tag}${attrs}>${this.textContent}${this.innerHTML}</${this.tag}>`
  }
}

const document = {
  createElement: (tag) => new Node(tag),
  createElementNS: (_, tag) => new Node(tag),
  getElementById: () => true,
  readyState: "complete",
  querySelectorAll: () => [],
}
const window = {
  document,
  SVGSVGElement: class {},
  performance: { now: () => 0 },
  requestAnimationFrame: () => 0,
}
new Function(
  "window",
  "document",
  "SVGSVGElement",
  "performance",
  "requestAnimationFrame",
  readFileSync(join(here, "../../../docs/design/kit/mark.js"), "utf8")
)(
  window,
  document,
  window.SVGSVGElement,
  window.performance,
  window.requestAnimationFrame
)

/** What a still Mark never draws, taken out: the snore's letters, dots of
 * no size, a glyph of no line, bells unseen. */
const bare = (svg) =>
  svg
    .replace(/<g fill="currentColor" font-weight[^>]*>.*?<\/g>/, "")
    .replace(/<circle r="0"><\/circle>/g, "")
    .replace(/<g fill="currentColor"><\/g>/g, "")
    .replace(/<path [^>]*\bd=""[^>]*><\/path>/g, "")
    .replace(/<g fill="currentColor" opacity="0\.00">.*?<\/g>/, "")
    .replace(/^<svg [^>]*>/, (root) =>
      root
        .replace(
          / (aria-hidden|data-banda-mark|data-look|width|height)="[^"]*"/g,
          ""
        )
        .replace("<svg ", '<svg xmlns="http://www.w3.org/2000/svg" ')
    )

const marks = Object.fromEntries(
  STATES.map((state) => [
    state,
    bare(window.BandaMark.svg({ state, size: 16, seed: 0 })),
  ])
)
const text = `// Written by scripts/marks.mjs from docs/design/kit/mark.js: do not edit.
/** Banda's Mark, still, by the state it shows: an SVG whose one colour is
 * \`currentColor\`. */
export const MARKS = ${JSON.stringify(marks, null, 2)} as const
`
if (process.argv.includes("--print")) process.stdout.write(text)
else writeFileSync(join(here, "../src/marks.ts"), text)
