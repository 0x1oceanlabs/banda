/**
 * What a Thread looks at whole that is no file (ADR 0193): an image of a
 * message, a reply's table. It is drawn by the previewer the window has
 * for its kind, Files' own: the chat draws no viewer of its own. It
 * peeks over the desk (Quick Look) or stays as a Pane, and its header
 * saves it to this computer, as it is no file of a Project's.
 */
import { Suspense } from "react"
import { DownloadIcon } from "lucide-react"
import type { Engine, JsonValue, ProjectId } from "@banda/contract"
import { LookAct } from "@banda/ui/components/look-buttons"
import { InHeader } from "@banda/ui/components/pane-header"
import { Spinner } from "@banda/ui/components/spinner"
import { toast } from "@banda/ui/components/sonner"
import { useDark } from "@banda/ui/hooks/use-dark"
import { dataUrl } from "@banda/ui/lib/files"
import { THIS_COMPUTER } from "@banda/ui/lib/outside"
import { problem } from "@banda/ui/lib/words"
import { previewOf } from "@banda/ui/lib/previewers"
import type { Previewer, PreviewProps, WindowApi } from "@banda/ui/module"
import type { PaneProps, PaneState } from "@banda/ui/pane"

/** `name`'s bytes, as `read` gives them, drawn by `previewer`; with Save
 * where the Pane's device saves a file (`save_file`). */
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
  run,
  device,
  kept = NOTHING_KEPT,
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
  /** How its view stands, as one that kept it. */
  kept?: PreviewProps["kept"]
} & Pick<PaneProps<unknown>, "run" | "device">) {
  const theme = useDark() ? "dark" : "light"
  // Through the window's action, the Person's alone, which hands the
  // bytes to the device; the page's own download would land them unasked.
  const save =
    run && device?.has("save_file")
      ? () =>
          void read()
            .then((bytes) =>
              dataUrl(new Blob([bytes as BlobPart], { type: mime }))
            )
            .then(
              (url) => run("bytes.save", { url, name }),
              (error) => toast.error(problem(error, "Save"))
            )
      : undefined
  return (
    <div className="flex h-full min-h-0 flex-col">
      {save && (
        <InHeader>
          <LookAct
            name="Save"
            title={`Save to ${THIS_COMPUTER}`}
            icon={<DownloadIcon />}
            onClick={save}
          />
        </InHeader>
      )}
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
          kept,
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
