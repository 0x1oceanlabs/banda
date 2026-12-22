/** A page's file chooser in a machine's tab, centered in its view as a
 * page's dialog is (#3559): the Person drags files there, rows of Files
 * of that machine or files of their own device, or chooses them from
 * their device (#3678), which the page gets as its chooser gives them;
 * or cancels it. */
import {
  type DragEvent,
  type HTMLAttributes,
  type ReactNode,
  useEffect,
  useRef,
  useState,
} from "react"
import type { Chooser } from "@banda/contract/browser"
import type { ProjectFile } from "@banda/core/react"
import { Button } from "@banda/ui/components/button"
import { Spinner } from "@banda/ui/components/spinner"
import { bringsFiles, dropped as brought } from "@banda/ui/lib/file-drag"
import { FileUpIcon } from "lucide-react"
import { siteOf } from "./address"
import { OverPage, useAnswering } from "./PageDialog"
import type { Picker } from "./use-watch"

/** Files for a page of a machine's tab: that machine's `files`, by their
 * paths there, or `mine`, of the Person's device, which are given the
 * tab first (`given.ts`). */
export type ForPage =
  | { files: string[]; mine?: undefined }
  | { mine: readonly File[]; files?: undefined }

/** What a drop brings a page of `machine`, its chooser or the page
 * itself (#3610); or why it takes none: `across` says why a file is not
 * of that machine, and `one`, that only one goes. A drop is read once:
 * main's drag is gone once it is. */
export function forPage(
  files: ReturnType<typeof brought>,
  machine: string,
  across: (file: ProjectFile) => string | undefined,
  one = false
): ForPage | { why: string } {
  const many = { why: "This page takes one file here." }
  if (files && "folder" in files) {
    if (files.folder)
      return { why: "A page takes files: drop the files of the folder." }
    return files.files.length > 1 && one ? many : { mine: files.files }
  }
  if (!files?.length)
    return {
      why: `This page takes files: from Files on ${machine}, or from this device.`,
    }
  const why = files.map(across).find((words) => words !== undefined)
  if (why) return { why }
  if (files.length > 1 && one) return many
  return { files: files.map((file) => file.path) }
}

/** A place over a machine's page that files are dropped on,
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
  phone,
  onPicking,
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
  /** A phone drags nothing: it has the button alone. */
  phone: boolean
  /** Where the device's picker is, which opens over the tab. */
  onPicking: (picker: Picker) => void
  /** Gives the page the files, or none, which cancels its chooser:
   * `signal` stops them on their way. */
  onFiles: (files: ForPage, signal?: AbortSignal) => Promise<void>
  onDone: () => void
}) {
  const picker = useRef<HTMLInputElement>(null)
  const { busy, error, setError, run } = useAnswering(onDone)
  const [dropping, dropped] = useDropping(!busy)
  const none = { files: [] }
  const sending = useRef<AbortController>(null)
  const give = (files: ForPage) =>
    void run(async () => {
      const { signal } = (sending.current = new AbortController())
      await onFiles(files, signal).catch((error: unknown) => {
        if (!signal.aborted) throw error
        return onFiles(none)
      })
    })
  // Files on their way are stopped first.
  const cancel = () => (busy ? sending.current?.abort() : give(none))
  useEffect(() => {
    // React's types have no `onCancel` for an input.
    picker.current!.oncancel = () => onPicking("closed")
    return () => onPicking(null)
  }, [onPicking])
  const { multiple } = chooser
  const many = multiple ? "files" : "a file"
  return (
    <OverPage
      site={`${siteOf(url)} asks for ${many}`}
      focused={focused}
      error={error}
      onEscape={cancel}
      actions={
        <>
          <Button type="button" variant="outline" size="sm" onClick={cancel}>
            Cancel
          </Button>
          <Button
            type="button"
            variant="outline"
            size="sm"
            disabled={busy}
            onClick={() => {
              onPicking("open")
              picker.current?.click()
            }}
          >
            {phone && busy && <Spinner />}
            Choose from this device
          </Button>
          {/* After the buttons: the card's first field or button takes
              the focus, and this one takes none. */}
          <input
            ref={picker}
            type="file"
            multiple={multiple}
            hidden
            aria-label="Files from this device"
            onChange={(event) => {
              const mine = [...(event.target.files ?? [])]
              event.target.value = ""
              onPicking("closed")
              if (mine.length) give({ mine })
            }}
          />
        </>
      }
    >
      {phone ? (
        <Quiet>
          {machine} keeps {multiple ? "them" : "it"} until the tab closes.
        </Quiet>
      ) : (
        <div
          className="grid place-items-center gap-2 rounded-control border border-dashed px-4 py-6 text-center text-muted-foreground data-over:border-primary data-over:text-foreground"
          {...dropping}
          onDrop={(event) => {
            dropped(event)
            const files = forPage(
              brought(event.dataTransfer),
              machine,
              across,
              !multiple
            )
            if ("why" in files) return setError(files.why)
            give(files)
          }}
        >
          {busy ? (
            <Spinner className="size-5" />
          ) : (
            <FileUpIcon className="size-5" />
          )}
          Drag {many} here
          <Quiet>From Files on {machine}, or from this device</Quiet>
        </div>
      )}
    </OverPage>
  )
}

const Quiet = ({ children }: { children: ReactNode }) => (
  <p className="text-meta text-muted-foreground">{children}</p>
)
