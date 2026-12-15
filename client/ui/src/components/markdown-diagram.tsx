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
  useState,
} from "react"
import { useIsCodeFenceIncomplete } from "streamdown"
import type { JsonValue, ProjectId } from "@banda/contract"
import { useDiagramLook } from "../lib/diagram-look"
import { CopyButton } from "./copy-button"
import { LookButtons } from "./look-buttons"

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

/** A host's look at a diagram through `show.diagram@1`, as an Agent or
 * the CLI would ask it. */
export function showDiagram(
  run: (action: string, args: { [key: string]: JsonValue }) => void,
  project: ProjectId
): ShowDiagram {
  return (source, keep) =>
    run("show.diagram@1", { source, project, ...(!keep && { peek: true }) })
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
        <CopyButton label="Copy diagram" text={source} />
      </div>
      {children}
    </div>
  )
}

/** Mermaid's config, as its plugin takes it: the look's `theme` is
 * Mermaid's `base`, which its type names alone. */
type MermaidConfig = Parameters<typeof mermaid.getMermaid>[0]

/** A diagram drawn whole, as the Thread draws it: the same Mermaid, in
 * its strict mode, in the look's colours. */
export type Drawn = { svg: string } | { failed: string } | null

/** A picture is drawn apart from the page, with none of its web fonts:
 * its words are measured and drawn in the system's. */
const SYSTEM_FONT = "sans-serif"

function apart<Config extends { themeVariables: object }>(config: Config) {
  return {
    ...config,
    fontFamily: SYSTEM_FONT,
    themeVariables: { ...config.themeVariables, fontFamily: SYSTEM_FONT },
  }
}

/** `svg` on `ground`, as the Thread's card lays it: a picture's ground is
 * none of its own. */
export function grounded(svg: string, ground: string): string {
  const color = `background-color: ${ground}`
  return /^<svg\b[^>]*\sstyle="/.test(svg)
    ? svg.replace(/^(<svg\b[^>]*?\sstyle=")/, `$1${color}; `)
    : svg.replace(/^<svg\b/, `<svg style="${color}"`)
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
        const { svg } = await mermaid
          .getMermaid(apart(config) as MermaidConfig)
          .render(id, source)
        return { svg: grounded(svg, config.themeVariables.background) }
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
