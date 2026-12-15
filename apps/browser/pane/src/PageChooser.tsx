/** A page's file chooser in a machine's tab, centered in its view as a
 * page's dialog is (#3559): the Person drags rows of Files there, files
 * of that machine, which the page gets as its chooser gives them; or
 * cancels it. */
import { useState } from "react"
import type { Chooser } from "@banda/contract/browser"
import type { ProjectFile } from "@banda/core/react"
import { Button } from "@banda/ui/components/button"
import { bringsFiles, droppedFiles } from "@banda/ui/lib/file-drag"
import { FileUpIcon } from "lucide-react"
import { siteOf } from "./desktop"
import { OverPage, useAnswering } from "./PageDialog"

/** The files of a drop on `chooser`, by their paths on its machine; or
 * why it takes none: `across` says why a file is not of that machine. */
export function filesOf(
  data: DataTransfer,
  chooser: Chooser,
  machine: string,
  across: (file: ProjectFile) => string | undefined
): readonly string[] | { why: string } {
  const files = droppedFiles(data)
  if (!files?.length)
    return { why: `Only rows of Files on ${machine} go to this page.` }
  const why = files.map(across).find((words) => words !== undefined)
  if (why) return { why }
  if (files.length > 1 && !chooser.multiple)
    return { why: "This page takes one file here." }
  return files.map((file) => file.path)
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
  const [over, setOver] = useState(false)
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
        data-over={over || undefined}
        className="grid place-items-center gap-2 rounded-control border border-dashed px-4 py-6 text-center text-muted-foreground data-over:border-primary data-over:text-foreground"
        onDragOver={(event) => {
          if (!bringsFiles(event.dataTransfer)) return
          event.preventDefault()
          event.dataTransfer.dropEffect = "copy"
          setOver(true)
        }}
        onDragLeave={(event) => {
          const to = event.relatedTarget
          if (!(to instanceof Node && event.currentTarget.contains(to)))
            setOver(false)
        }}
        onDrop={(event) => {
          event.preventDefault()
          setOver(false)
          const files = filesOf(event.dataTransfer, chooser, machine, across)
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
