/** A page's file chooser in a machine's tab, centered in its view as a
 * page's dialog is (#3559): the Person drags rows of Files there, files
 * of that machine, which the page gets as its chooser gives them; or
 * cancels it. */
import { type DragEvent, type HTMLAttributes, useState } from "react"
import type { Chooser } from "@banda/contract/browser"
import type { ProjectFile } from "@banda/core/react"
import { Button } from "@banda/ui/components/button"
import { bringsFiles, droppedFiles } from "@banda/ui/lib/file-drag"
import { FileUpIcon } from "lucide-react"
import { siteOf } from "./desktop"
import { OverPage, useAnswering } from "./PageDialog"

/** The rows of Files of a drop on a page of `machine`, its chooser or
 * the page itself (#3610), by their paths there; or why it takes none:
 * `across` says why a file is not of that machine, and `one`, that only
 * one goes. A drop is read once: main's drag is gone once it is. */
export function filesOf(
  files: readonly ProjectFile[] | null,
  machine: string,
  across: (file: ProjectFile) => string | undefined,
  one = false
): string[] | { why: string } {
  if (!files?.length)
    return { why: `Only rows of Files on ${machine} go to this page.` }
  const why = files.map(across).find((words) => words !== undefined)
  if (why) return { why }
  if (files.length > 1 && one) return { why: "This page takes one file here." }
  return files.map((file) => file.path)
}

/** A place over a machine's page that rows of Files are dropped on,
 * while it `takes` them: its drag's props, `data-over` while they are
 * over it, and what a drop on it does first. */
export function useDropping(takes: boolean): [
  Pick<HTMLAttributes<HTMLElement>, "onDragOver" | "onDragLeave"> & {
    "data-over"?: true
  },
  (event: DragEvent) => void,
] {
  const [over, setOver] = useState(false)
  return [
    {
      "data-over": over || undefined,
      onDragOver: (event) => {
        if (!takes || !bringsFiles(event.dataTransfer)) return
        event.preventDefault()
        event.dataTransfer.dropEffect = "copy"
        setOver(true)
      },
      onDragLeave: (event) => {
        const to = event.relatedTarget
        if (!(to instanceof Node && event.currentTarget.contains(to)))
          setOver(false)
      },
    },
    (event) => {
      event.preventDefault()
      setOver(false)
    },
  ]
}

export function PageChooser({
  chooser,
  url,
  machine,
  across,
  focused,
  onFiles,
  onDone,
}: {
  chooser: Chooser
  /** The page's address, which names its site. */
  url: string
  /** The name of the machine the tab is open on. */
  machine: string
  across: (file: ProjectFile) => string | undefined
  focused: boolean
  /** Gives the page `files`, or none, which cancels its chooser. */
  onFiles: (files: readonly string[]) => Promise<void>
  onDone: () => void
}) {
  const [dropping, dropped] = useDropping(true)
  const { busy, error, setError, run } = useAnswering(onDone)
  const give = (files: readonly string[]) => run(() => onFiles(files))
  const many = chooser.multiple ? "files" : "a file"
  return (
    <OverPage
      site={`${siteOf(url)} asks for ${many}`}
      focused={focused}
      error={error}
      onEscape={() => void give([])}
      actions={
        <Button
          type="button"
          variant="outline"
          size="sm"
          disabled={busy}
          onClick={() => void give([])}
        >
          Cancel
        </Button>
      }
    >
      <div
        className="grid place-items-center gap-2 rounded-control border border-dashed px-4 py-6 text-center text-muted-foreground data-over:border-primary data-over:text-foreground"
        {...dropping}
        onDrop={(event) => {
          dropped(event)
          const files = filesOf(
            droppedFiles(event.dataTransfer),
            machine,
            across,
            !chooser.multiple
          )
          if ("why" in files) return setError(files.why)
          void give(files)
        }}
      >
        <FileUpIcon className="size-5" />
        Drag {many} from Files on {machine} here
      </div>
    </OverPage>
  )
}
