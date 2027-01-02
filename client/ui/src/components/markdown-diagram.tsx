/**
 * A reply's diagram (ADR 0193; #3636): drawn in place, its buttons above
 * it, always shown: Quick Look and Open as Pane where its host gives a
 * way, and Copy. It opens larger by its source, so a diagram of a file's
 * Markdown opens as one of a reply does.
 */
import { mermaid } from "@streamdown/mermaid"
import {
  createContext,
  type ReactNode,
  useContext,
  useEffect,
  useId,
  useMemo,
  useState,
} from "react"
import { useIsCodeFenceIncomplete } from "streamdown"
import type { JsonValue, ProjectId } from "@banda/contract"
import { useDiagramLook } from "../lib/diagram-look"
import { CopyButton } from "./copy-button"
import { BLOCK_ACT, LookButtons } from "./look-buttons"

/** The longest source a diagram opens larger with: Mermaid's own bound
 * (`maxTextSize`), past which it draws nothing. */
export const DIAGRAM_MOST = 50_000

/** How the host looks at a diagram whole, by its source: in Quick Look,
 * or with `keep` as a Pane beside. None where it gives no way. */
export type ShowDiagram = (source: string, keep?: boolean) => void
const Shows = createContext<ShowDiagram | null>(null)

/** The host's way to look at the diagrams of the Markdown inside. */
export function MarkdownDiagrams({
  show,
  children,
}: {
  show: ShowDiagram | null | undefined
  children: ReactNode
}) {
  return <Shows value={show ?? null}>{children}</Shows>
}

/** The verb a diagram is looked at whole by. */
export const SHOW_DIAGRAM = "show.diagram@1"

/** A host's look at a diagram through `show.diagram@1`, as an Agent or
 * the CLI would ask it; a chat's over the whole window (`whole`,
 * #3671). */
export function showDiagram(
  run: (action: string, args: { [key: string]: JsonValue }) => void,
  project: ProjectId,
  whole = false
): ShowDiagram {
  return (source, keep) =>
    run(SHOW_DIAGRAM, {
      source,
      project,
      ...(!keep && { peek: true, whole }),
    })
}

/** A Pane's look at its Markdown's diagrams: through `show.diagram@1`,
 * only where something answers it, as Agents does. */
export function useShowDiagram(
  run:
    ((action: string, args: { [key: string]: JsonValue }) => void) | undefined,
  runs: ((action: string) => { runs: boolean }) | undefined,
  project: ProjectId,
  whole = false
): ShowDiagram | null {
  return useMemo(
    () =>
      run && (runs?.(SHOW_DIAGRAM).runs ?? true)
        ? showDiagram(run, project, whole)
        : null,
    [run, runs, project, whole]
  )
}

/** A diagram as Streamdown draws it, `children`, under its buttons. */
export function MarkdownDiagram({
  source,
  children,
}: {
  source: string
  children: ReactNode
}) {
  const host = useContext(Shows)
  const incomplete = useIsCodeFenceIncomplete()
  const shows = !incomplete && source.length <= DIAGRAM_MOST ? host : null
  return (
    <div className="my-2 flex min-w-0 flex-col gap-0.5">
      <div className="flex justify-end gap-0.5">
        {shows && <LookButtons open={(keep) => shows(source, keep)} />}
        <CopyButton label="Copy diagram" text={source} className={BLOCK_ACT} />
      </div>
      {children}
    </div>
  )
}

/** Mermaid's config, as its plugin takes it: the look's `theme` is
 * Mermaid's `base`, which its type names alone. */
type MermaidConfig = Parameters<typeof mermaid.getMermaid>[0]

/** A diagram drawn whole, as the Thread draws it: the same Mermaid, in
 * its strict mode, in the look's colours and font. */
export type Drawn = { svg: string } | { failed: string } | null

/** The faces of the font `family` as the page's stylesheets load them,
 * each written into CSS whole, so a picture, which loads none of the
 * page's fonts, draws its words in the font they were measured in. Read
 * once a family. */
const faces = new Map<string, Promise<string>>()
function facesOf(family: string): Promise<string> {
  let css = faces.get(family)
  if (!css) {
    css = embed(family)
    faces.set(family, css)
  }
  return css
}

async function embed(family: string): Promise<string> {
  const rules: CSSFontFaceRule[] = []
  for (const sheet of document.styleSheets) {
    let list: CSSRuleList
    try {
      list = sheet.cssRules
    } catch {
      continue
    }
    for (const rule of list)
      if (
        rule instanceof CSSFontFaceRule &&
        unquoted(rule.style.getPropertyValue("font-family")) === family
      )
        rules.push(rule)
  }
  const written = await Promise.all(
    rules.map(async (rule) => {
      const at = /url\(\s*["']?([^"')]+)["']?\s*\)/.exec(
        rule.style.getPropertyValue("src")
      )?.[1]
      if (!at) return ""
      try {
        const from = rule.parentStyleSheet?.href ?? document.baseURI
        const bytes = await (await fetch(new URL(at, from))).arrayBuffer()
        const part = (name: string) => rule.style.getPropertyValue(name)
        return `@font-face{font-family:"${family}";font-style:${part("font-style") || "normal"};font-weight:${part("font-weight") || "normal"};${part("unicode-range") ? `unicode-range:${part("unicode-range")};` : ""}src:url(data:font/woff2;base64,${base64(bytes)})}`
      } catch {
        return ""
      }
    })
  )
  return written.join("")
}

const unquoted = (name: string) => name.trim().replace(/^["']|["']$/g, "")

function base64(bytes: ArrayBuffer): string {
  const all = new Uint8Array(bytes)
  let text = ""
  for (let at = 0; at < all.length; at += 0x8000)
    text += String.fromCharCode(...all.subarray(at, at + 0x8000))
  return btoa(text)
}

/** The first family of a CSS font list: `"Inter Variable", sans-serif`
 * names Inter Variable. */
export const familyOf = (font: string) => unquoted(font.split(",")[0] ?? "")

/** Mermaid's `svg`, which is HTML, as the XML a picture and a saved file
 * are read as: a label's `<br>` has no end there, and its `&nbsp;` is no
 * entity XML knows (#5619). Parsed apart from the page, it runs and loads
 * nothing. */
function asXml(svg: string): string {
  const page = new DOMParser().parseFromString(svg, "text/html")
  const drawn = page.querySelector("svg")
  return drawn ? new XMLSerializer().serializeToString(drawn) : svg
}

/** The air round a diagram's picture, in its own px: Mermaid ends it at
 * its lines. */
const AIR = 24

/** `svg` at its own size, with air round it. Mermaid's is as wide as what
 * holds it, so a picture of it, held by nothing, has no size to show. */
export function sized(svg: string): string {
  const end = svg.indexOf(">")
  const root = svg.slice(0, end)
  const box = /\sviewBox="([^"]*)"/.exec(root)
  const [x, y, w, h] =
    box?.[1]
      ?.trim()
      .split(/[\s,]+/)
      .map(Number) ?? []
  if (!box || x === undefined || y === undefined || !w || !h) return svg
  const [wide, high] = [w + 2 * AIR, h + 2 * AIR]
  return (
    root
      .replace(/\s(width|height)="[^"]*"/g, "")
      .replace(/max-width:[^;"]*;?\s*/, "")
      .replace(
        box[0],
        ` width="${wide}" height="${high}" viewBox="${x - AIR} ${y - AIR} ${wide} ${high}"`
      ) + svg.slice(end)
  )
}

/** `svg` on `ground`, as the Thread's card lays it, with `fonts`, the
 * CSS of the faces its words are in: a picture has neither of its own. */
export function grounded(svg: string, ground: string, fonts = ""): string {
  const color = `background-color: ${ground}`
  const laid = /^<svg\b[^>]*\sstyle="/.test(svg)
    ? svg.replace(/^(<svg\b[^>]*?\sstyle=")/, `$1${color}; `)
    : svg.replace(/^<svg\b/, `<svg style="${color}"`)
  return fonts
    ? laid.replace(/^(<svg\b[^>]*>)/, `$1<style>${fonts}</style>`)
    : laid
}

/** `source` drawn as an SVG, again as the look changes; none while it
 * is drawn. */
export function useDiagramSvg(source: string): Drawn {
  const { config, look } = useDiagramLook()
  const id = `diagram-${useId().replace(/[^\w-]/g, "")}`
  const [drawn, setDrawn] = useState<{ key: string; drawn: Drawn }>()
  const key = `${look}\n${source}`
  useEffect(() => {
    let gone = false
    const draw = async (): Promise<Drawn> => {
      if (source.length > DIAGRAM_MOST)
        return { failed: "It is longer than a diagram may be." }
      try {
        // The Thread's own config: Mermaid is one, and its config the
        // last one given, so a picture asks for no other.
        const { svg } = await mermaid
          .getMermaid(config as MermaidConfig)
          .render(id, source)
        const fonts = await facesOf(familyOf(config.fontFamily))
        return {
          svg: grounded(
            sized(asXml(svg)),
            config.themeVariables.background,
            fonts
          ),
        }
      } catch (error) {
        return {
          failed: error instanceof Error ? error.message : String(error),
        }
      }
    }
    void draw().then((now) => gone || setDrawn({ key, drawn: now }))
    return () => {
      gone = true
    }
  }, [key, config, id, source])
  return drawn?.key === key ? drawn.drawn : null
}
