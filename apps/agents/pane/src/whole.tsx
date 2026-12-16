/**
 * What a Thread looks at whole that is no file (ADR 0193): an image of a
 * message, a reply's table. It is drawn by the previewer the window has
 * for its kind, Files' own: the chat draws no viewer of its own. It
 * peeks over the desk (Quick Look) or stays as a Pane.
 */
import { Suspense } from "react"
import type { Engine, JsonValue, ProjectId } from "@banda/contract"
import { Spinner } from "@banda/ui/components/spinner"
import { useDark } from "@banda/ui/hooks/use-dark"
import { previewOf } from "@banda/ui/lib/previewers"
import type { Previewer, PreviewProps, WindowApi } from "@banda/ui/module"
import type { PaneState } from "@banda/ui/pane"

/** `name`'s bytes, as `read` gives them, drawn by `previewer`. */
export function Whole({
  previewer,
  name,
  mime,
  size,
  url,
  read,
  signal,
  peek,
  engine,
  project,
}: {
  previewer: Previewer
  name: string
  mime: string
  size: number | null
  url: string | null
  read: PreviewProps["read"]
  signal: AbortSignal
  peek: boolean
  engine: Engine
  project: ProjectId
}) {
  const theme = useDark() ? "dark" : "light"
  return (
    <div className="flex h-full min-h-0 flex-col">
      <Suspense fallback={<Busy />}>
        {previewOf(previewer, {
          file: {
            path: name,
            shown: name,
            name,
            mime,
            size,
            modified: null,
            url,
          },
          read,
          mode: peek ? "quick" : "pane",
          line: null,
          theme,
          signal,
          engine,
          project,
          kept: NOTHING_KEPT,
          keep: ignore,
          keeps: false,
        })}
      </Suspense>
    </div>
  )
}

const NOTHING_KEPT = {}

const ignore = () => {}

export function Busy() {
  return (
    <div className="m-auto">
      <Spinner />
    </div>
  )
}

/** `pane` in Quick Look, over the whole window with `whole` as a chat's
 * block opens (#3671), or with `keep` as a Pane beside, as ↵ keeps one
 * from Quick Look, in `project` where the action names one. */
export function peekOrKeep(
  window: WindowApi,
  pane: PaneState,
  project: JsonValue | undefined,
  keep: JsonValue | undefined,
  whole: JsonValue | undefined
): void {
  const where = typeof project === "string" ? (project as ProjectId) : undefined
  if (keep === true) window.open(pane, where, { again: false })
  else window.peek(pane, where, { whole: whole === true })
}
