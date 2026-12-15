/**
 * A diagram looked at whole (ADR 0193; #3636): a reply's, or one a file's
 * Markdown writes, by its Mermaid source. It is drawn by the same Mermaid
 * as in place, in its strict mode, and shown as a picture by the
 * previewer the window has for one, Files' own, which fits, zooms at the
 * pointer and pans; a picture runs no script. It peeks over the desk
 * (Quick Look) or stays as a Pane, and draws again from its source after
 * a restart.
 */
import { useCallback, useMemo } from "react"
import { WorkflowIcon } from "lucide-react"
import {
  DIAGRAM_MOST,
  useDiagramSvg,
} from "@banda/ui/components/markdown-diagram"
import { INTENTS } from "@banda/ui/intents"
import { bytesIn, pickPreviewer, usePreviewers } from "@banda/ui/lib/previewers"
import type { Action } from "@banda/ui/module"
import { definePane, type PaneProps, paneOf } from "@banda/ui/pane"
import { Busy, peekOrKeep, Whole } from "../whole"

/** A diagram by its source, at most `DIAGRAM_MOST` long. */
export type DiagramArgs = { source: string }

/** The name a diagram's picture goes by, which picks the image previewer. */
const NAME = "diagram.svg"
const MIME = "image/svg+xml"

export const diagramPane = definePane<DiagramArgs>({
  kind: "agents.diagram",
  name: "Diagram",
  title: () => "Diagram",
  icon: WorkflowIcon,
  // One Pane per diagram.
  identity: (args) => args.source,
  elsewhere: true,
  Pane: DiagramPane,
})

function DiagramPane({
  engine,
  project,
  args,
  peek,
  run,
  device,
}: PaneProps<DiagramArgs>) {
  const drawn = useDiagramSvg(args.source)
  const svg = drawn && "svg" in drawn ? drawn.svg : null
  const bytes = useMemo(
    () => (svg === null ? null : new TextEncoder().encode(svg)),
    [svg]
  )
  // A data URL, which nothing has to free.
  const url = useMemo(
    () =>
      svg === null
        ? null
        : `data:${MIME};charset=utf-8,${encodeURIComponent(svg)}`,
    [svg]
  )
  const read = useCallback(
    async (range?: { from: number; to?: number }) =>
      bytes ? bytesIn(bytes, range) : new Uint8Array(),
    [bytes]
  )
  const all = usePreviewers()
  const previewer = useMemo(
    () => pickPreviewer(all, { path: NAME, mime: MIME }),
    [all]
  )
  if (drawn === null) return <Busy />
  if ("failed" in drawn)
    return (
      <div className="m-auto max-w-md p-6 text-center">
        <p className="text-prose">This diagram cannot be drawn.</p>
        <p className="mt-1 text-meta text-muted-foreground">{drawn.failed}</p>
      </div>
    )
  if (!url || !bytes) return <Busy />
  // No image previewer here, as with Files off: the picture as it is.
  if (!previewer)
    return (
      <img
        src={url}
        alt="Diagram"
        className="m-auto max-h-full max-w-full object-contain p-6"
      />
    )
  return (
    <Whole
      previewer={previewer}
      name={NAME}
      mime={MIME}
      size={bytes.length}
      url={url}
      read={read}
      signal={NEVER}
      peek={peek === true}
      engine={engine}
      project={project}
      run={run}
      device={device}
    />
  )
}

const NEVER = new AbortController().signal

/** A diagram whole (`show.diagram@1`): over the desk in Quick Look, or as
 * a Pane beside. A source past `DIAGRAM_MOST` opens nothing. */
export const showDiagram: Action = {
  id: "agents.diagram.show",
  answers: "show.diagram@1",
  args: INTENTS["show.diagram@1"].args,
  title: "Show a diagram whole",
  section: "Panes",
  unlisted: true,
  run: (window, args = {}) => {
    const { source, project, peek, whole } = args
    if (typeof source !== "string" || source.length > DIAGRAM_MOST) return
    peekOrKeep(
      window,
      paneOf(diagramPane, { source }),
      project,
      peek !== true,
      whole
    )
  },
}
