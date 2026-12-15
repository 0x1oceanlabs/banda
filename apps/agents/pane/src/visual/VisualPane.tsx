/** A Visual in a Pane of its own, beside its Thread (ADR 0037, decision
 * 6), or over the desk in Quick Look (ADR 0193; #3636): it fills the Pane
 * and scrolls inside it, zooms on its keys, and lasts as Panes do. */
import { ChartLineIcon } from "lucide-react"
import type { ProjectId } from "@banda/contract"
import { usePlaced } from "@banda/core/react"
import { useCallback } from "react"
import { ZoomBar } from "@banda/ui/components/zoom-bar"
import { useScope } from "@banda/ui/hooks/use-scope"
import { useZoom, zoomHandlers } from "@banda/ui/hooks/use-zoom"
import { type Action, takes } from "@banda/ui/module"
import { definePane, type PaneProps, paneOf } from "@banda/ui/pane"
import { VISUAL } from "../scopes"
import { peekOrKeep } from "../whole"
import { type VisualArgs, VisualFrame } from "./Frame"

export const visualPane = definePane<VisualArgs>({
  kind: "agents.visual",
  name: "Visual",
  title: (args) => args.title,
  icon: ChartLineIcon,
  // One Pane per Visual.
  identity: (args) => args.visual,
  // Another machine's Visual opens too, its page from that machine's
  // engine (ADR 0106, step 4d).
  elsewhere: true,
  Pane: VisualPane,
})

function VisualPane({
  project,
  args,
  engine,
  run,
  peek,
}: PaneProps<VisualArgs>) {
  const { host } = usePlaced(project, undefined)
  const place = {
    engine,
    project,
    host,
    openLink: (url: string) => run?.("link.open", { url }),
  }
  // Its zoom, kept for this Visual, on its keys (ADR 0071, decision 1)
  // and its bar; its keys at once in Quick Look, which it takes the
  // focus of.
  const zoom = useZoom(`agents.visual ${args.visual}`)
  const scope = useScope(VISUAL, zoomHandlers("agents.visual", zoom.by))
  const held = useCallback(
    (element: HTMLDivElement | null) => {
      if (element && peek) element.focus()
      return scope(element)
    },
    [scope, peek]
  )
  return (
    <div
      ref={held}
      tabIndex={-1}
      className="relative flex h-full min-h-0 flex-col outline-none"
    >
      <div className="min-h-0 flex-1 overflow-auto px-6 py-4">
        <VisualFrame place={place} {...args} zoom={zoom.zoom} />
      </div>
      <ZoomBar
        scale={`${Math.round(zoom.zoom * 100)}%`}
        title="Actual size"
        onOut={() => zoom.by(-1)}
        onIn={() => zoom.by(1)}
        onFit={() => zoom.by(0)}
      />
    </div>
  )
}

/** A Visual of a Thread whole (ADR 0193): over the desk in Quick Look,
 * or with `keep` as a Pane beside. */
export const showVisual: Action = {
  id: "agents.visual.show",
  title: "Show a Visual of a Task",
  section: "Tasks",
  unlisted: true,
  args: takes(
    {
      visual: "the Visual's id",
      title: "its title",
      height: { number: "how tall the Agent said it is, in px" },
      project: "the Project of its Task",
      keep: { flag: "true: as a Pane beside, not in Quick Look" },
      whole: {
        flag: "true, in Quick Look: over the whole window, as from a chat",
      },
    },
    ["visual", "title"]
  ),
  run: (window, args = {}) => {
    const { visual, title, height, project, keep, whole } = args
    if (typeof visual !== "string" || typeof title !== "string") return
    const tall = typeof height === "number" ? height : 0
    peekOrKeep(
      window,
      paneOf(visualPane, {
        visual: visual as VisualArgs["visual"],
        title,
        height: tall,
        heights: [],
      }),
      project,
      keep,
      whole
    )
  },
}

/** How a Thread opens a Visual: in Quick Look through
 * `agents.visual.show`, as an Agent or the CLI would ask it, or with
 * `keep` as a Pane of its own, beside in its Group. */
export function visualOpener(
  open: PaneProps<never>["open"],
  run: PaneProps<never>["run"],
  project: ProjectId
): (visual: VisualArgs, keep?: boolean) => void {
  return (visual, keep) => {
    if (keep) open(paneOf(visualPane, visual), "group")
    else
      run?.("agents.visual.show", {
        visual: visual.visual,
        title: visual.title,
        height: visual.height,
        project,
        whole: true,
      })
  }
}
