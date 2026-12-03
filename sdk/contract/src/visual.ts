/**
 * A Visual's page, as every part that meets one agrees on it (ADR 0037,
 * decisions 3 to 5): what the page may do, the look it wears and the
 * words it and its frame say, the sheet and script Banda puts first in
 * it, and what the check makes of a page it laid out. The Thread's frame
 * speaks one side, the window serves the page, and the check lays it
 * out: the window's main, or the driver of the machine's browser (ADR
 * 0132, decision 7). Pure, so each of them takes it, and plain tests
 * cover it.
 */
import type { Logged } from "./agents"
import { type Look, RENAMED, shown } from "./look"

/** What a Visual's page may do: run its scripts and forms, and nothing
 * of its origin's, as both its frame and its response say. */
export const SANDBOX = "allow-scripts allow-forms"

/** The fragment that gives the page its first look, before it paints. */
export const LOOK_KEY = "banda-look"

export const SAID = {
  /** The window to the page: the look changed. */
  look: "ui/notifications/host-context-changed",
  /** The page to the window: its height now. */
  size: "ui/notifications/size-changed",
  /** The page to the window: open this address. */
  link: "ui/open-link",
  /** The page to the window: a key it left to the window. Banda's own
   * word, as MCP Apps has none. */
  key: "banda/key",
} as const

/** The keys a page leaves to the window, when it does not take them:
 * `Esc`, and Ctrl or ⌘ with + − 0, so a preview closes and zooms with
 * the keyboard in its page too. No other, so a page cannot press the
 * window's keys. */
export const PASSED = ["Escape", "Equal", "Minus", "Digit0"] as const

export type Theme = "light" | "dark"

/** The look a Visual wears: T3 Code's variable names, Banda's colours. */
export type VisualLook = {
  theme: Theme
  variables: Record<string, string>
}

/** The variables a page may use, as T3 Code names them, that the look
 * has under the same names. */
const SAME = [
  "--background",
  "--foreground",
  "--card",
  "--card-foreground",
  "--popover",
  "--popover-foreground",
  "--primary",
  "--primary-foreground",
  "--secondary",
  "--secondary-foreground",
  "--muted",
  "--muted-foreground",
  "--accent",
  "--accent-foreground",
  "--destructive",
  "--border",
  "--input",
  "--ring",
  "--chart-1",
  "--chart-2",
  "--chart-3",
  "--chart-4",
  "--chart-5",
  "--font-sans",
  "--font-mono",
]

/** The rest, each with the look's token nearest it. */
const NEAREST: Readonly<Record<string, string>> = {
  "--destructive-foreground": "--primary-foreground",
  "--warning": "--attention",
  "--warning-foreground": "--primary-foreground",
  "--success": "--added",
  "--success-foreground": "--primary-foreground",
  "--info": "--chart-2",
  "--info-foreground": "--primary-foreground",
  "--code-background": "--muted",
  "--code-foreground": "--foreground",
  "--chart-6": "--chart-1",
  // A renamed token under its old name (ADR 0100, decision 10): shadcn's
  // `--radius`, a control's corner now.
  ...Object.fromEntries(
    Object.entries(RENAMED).map(([old, now]) => [`--${old}`, `--${now}`])
  ),
}

/** A soft ground of a colour, for a box that says it. */
const SURFACES = ["--accent", "--destructive", "--warning"]

/** The look for a page, from `read`, which gives a token's value now. */
export function visualLook(
  read: (token: string) => string,
  dark: boolean
): VisualLook {
  const variables: Record<string, string> = {}
  const pairs = [
    ...SAME.map((name) => [name, name]),
    ...Object.entries(NEAREST),
  ]
  for (const [name, token] of pairs) {
    const value = read(token).trim()
    if (value) variables[name] = value
  }
  for (const name of SURFACES) {
    const colour = variables[name]
    if (colour)
      variables[`${name}-surface`] =
        `color-mix(in oklab, ${colour} 16%, transparent)`
  }
  return { theme: dark ? "dark" : "light", variables }
}

/** The look for a page from the look's own values, light or dark as
 * asked, as main lays a page out with no window to read it from: the
 * scheme the window would show (`shown`) over the look's vars, as the
 * window applies them. */
export function visualLookOf(look: Look | null, dark: boolean): VisualLook {
  if (!look) return visualLook(() => "", dark)
  const scheme = shown({ ...look, mode: dark ? "dark" : "light" }, dark)
  const tokens = { ...look.vars, ...scheme.colors }
  // The look names the font families under longer names than the page's,
  // as globals.css does.
  const families: Record<string, string> = {
    "--font-sans": tokens["--font-family-sans"] ?? "",
    "--font-mono": tokens["--font-family-mono"] ?? "",
  }
  return visualLook(
    (token) => tokens[token] ?? families[token] ?? "",
    scheme.dark
  )
}

/** The look as MCP Apps' host context says it, in the address's fragment
 * and in each message alike. */
const context = (look: VisualLook) => ({
  theme: look.theme,
  styles: { variables: look.variables },
})

/** The page's address with its first look. */
export function lookedAt(address: string, look: VisualLook): string {
  const first = encodeURIComponent(JSON.stringify(context(look)))
  return `${address}#${LOOK_KEY}=${first}`
}

/** What the window posts the page when the look changes. */
export function lookMessage(look: VisualLook): unknown {
  return { jsonrpc: "2.0", method: SAID.look, params: context(look) }
}

/** Banda's sheet under the page's: no ground of its own, so the page sits
 * on the Thread; the look's text and font; an 8px gutter for focus rings
 * and shadows; no scrollbars, as the frame fits the page. */
const BASE = [
  "html{box-sizing:border-box;padding:8px;background:transparent;",
  "color:var(--foreground);font-family:var(--font-sans),system-ui,sans-serif;",
  "font-size:14px;line-height:1.5;scrollbar-width:none}",
  "html::-webkit-scrollbar{display:none}",
  "*,*::before,*::after{box-sizing:inherit}",
  "body{margin:0}",
].join("")

/** The page's own height, as a script reads it with `root` its root:
 * past the frame, what scrolls; within it, what it lays out, so it can
 * shrink too. The check reads it as the frame does. */
export const HEIGHT = `Math.ceil(root.scrollHeight > root.clientHeight
  ? root.scrollHeight
  : root.getBoundingClientRect().height)`

/** The page's side of the frame, as visual-frame.ts says the words. */
const BRIDGE = `(() => {
  const root = document.documentElement
  const NAME = /^--[a-z0-9-]+$/
  const wear = (look) => {
    if (!look || typeof look !== "object") return
    const variables = (look.styles && look.styles.variables) || {}
    for (const [name, value] of Object.entries(variables)) {
      if (NAME.test(name) && typeof value === "string")
        root.style.setProperty(name, value.replace(/[;{}<>]/g, ""))
    }
    if (look.theme === "dark" || look.theme === "light") {
      root.style.colorScheme = look.theme
      root.dataset.theme = look.theme
    }
  }
  const first = new RegExp("[#&]${LOOK_KEY}=([^&]*)").exec(location.hash)
  if (first) {
    try { wear(JSON.parse(decodeURIComponent(first[1]))) } catch {}
    history.replaceState(null, "", location.pathname + location.search)
  }
  const say = (method, params) =>
    parent.postMessage({ jsonrpc: "2.0", method, params }, "*")
  addEventListener("message", (event) => {
    const said = event.data
    if (event.source === parent && said && said.method === "${SAID.look}")
      wear(said.params)
  })
  let told = 0
  const size = () => {
    const height = ${HEIGHT}
    if (height === told) return
    told = height
    say("${SAID.size}", { height })
  }
  new ResizeObserver(size).observe(root)
  addEventListener("load", size)
  document.addEventListener("click", (event) => {
    const link = event.target instanceof Element && event.target.closest("a[href]")
    if (!link) return
    const url = new URL(link.href, location.href)
    if (url.protocol !== "http:" && url.protocol !== "https:") return
    event.preventDefault()
    say("${SAID.link}", { url: url.href })
  }, true)
  const PASSED = ${JSON.stringify(PASSED)}
  addEventListener("keydown", (event) => {
    if (!event.isTrusted || event.defaultPrevented || !PASSED.includes(event.code)) return
    const ctrl = event.ctrlKey || event.metaKey
    if ((event.code === "Escape") === ctrl) return
    if (ctrl) event.preventDefault()
    const { code, ctrlKey, metaKey, shiftKey, altKey } = event
    say("${SAID.key}", { code, ctrlKey, metaKey, shiftKey, altKey })
  })
})()`

const PUT = `<meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><style id="banda-base">${BASE}</style><script>${BRIDGE}</script>`

/** Where the page's head opens, or else its root, or else its doctype. */
const HEAD = /<head(?=[\s>])/i
const ROOT = /<html(?=[\s>])/i
const DOCTYPE = /^\s*<!doctype/i

/** Where the tag `opening` starts in `html` ends, if it is there and
 * closes. Read in one pass, however long the page and whatever it
 * repeats: the page is an Agent's. */
function after(html: string, opening: RegExp): number {
  const found = opening.exec(html)
  if (!found) return -1
  return html.indexOf(">", found.index + found[0].length) + 1 || -1
}

/** The Agent's page with Banda's sheet and script first in it. */
export function dressed(html: string): string {
  for (const opening of [HEAD, ROOT, DOCTYPE]) {
    const at = after(html, opening)
    if (at > 0) return `${html.slice(0, at)}${PUT}${html.slice(at)}`
  }
  return `${PUT}${html}`
}

/** The longest side of a picture: what a model reads of one at most, so
 * nothing larger is sent only to be shrunk. */
const LONGEST_SIDE = 1_568
/** How many console lines it keeps, and how much of each. */
const LINES = 20
const LONGEST_LINE = 500

/** A console line, as the Agent reads it. */
export function logged(level: string, message: string): Logged | undefined {
  if (level !== "error" && level !== "warning") return undefined
  const text =
    message.length > LONGEST_LINE
      ? `${message.slice(0, LONGEST_LINE)}…`
      : message
  return { level, text }
}

/** The console's first lines, and one that says how many more there
 * were; it keeps no more than it answers. */
export class Logs {
  readonly #lines: Logged[] = []
  #more = 0

  hear(level: string, message: string): void {
    const line = logged(level, message)
    if (!line) return
    if (this.#lines.length < LINES) this.#lines.push(line)
    else this.#more += 1
  }

  said(): Logged[] {
    if (this.#more === 0) return this.#lines
    const more = {
      level: "warning",
      text: `${this.#more} more lines left out.`,
    }
    return [...this.#lines, more]
  }
}

/** A picture's size within [LONGEST_SIDE], its shape kept. */
export function fitted(width: number, height: number) {
  const scale = Math.min(1, LONGEST_SIDE / Math.max(width, height))
  return {
    width: Math.max(1, Math.round(width * scale)),
    height: Math.max(1, Math.round(height * scale)),
  }
}

/** How tall a page's place is as it first lays out, as T3 Code's. */
export const VIEWPORT = 800
/** The tallest page the check pictures. */
export const TALLEST = 4_000

/** Two frames, so what changed is painted: a script's expression. */
export const PAINTED = `new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done)))`

/** The page's height as its frame would say it, once its fonts are in
 * and two frames painted: a script's expression. */
export const MEASURE = `document.fonts.ready
  .then(() => ${PAINTED})
  .then(() => { const root = document.documentElement; return ${HEIGHT} })`
