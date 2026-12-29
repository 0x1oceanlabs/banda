import { Button } from "@banda/ui/components/button"
import { DiffCounts } from "@banda/ui/components/diff"
import { fromFolder } from "@banda/ui/lib/paths"
import { FileDiffIcon } from "lucide-react"
import { wholeIn } from "../../thread/folder"
import { Card } from "../../entries/parts/Card"
import { type FileChange, total } from "../../entries/parts/changes"

/**
 * The files a turn changed, under what it wrote (ADR 0010, decision 3), as
 * a card with a verb (ADR 0058, decision 7): "Edited 2 files +38 −9".
 * A name opens the current file. Changes compares it for this turn,
 * and Review compares the whole turn.
 */
export function ChangedFiles({
  files,
  folder,
  onOpen,
  onChanges,
}: {
  files: FileChange[]
  /** The folder the Thread works in: a file in it is named from there. */
  folder?: string
  onOpen: (file: string) => void
  onChanges: (path?: string) => void
}) {
  return (
    <Card
      region
      icon={<FileDiffIcon />}
      title={`Edited ${files.length} ${files.length === 1 ? "file" : "files"}`}
      label="Changed files"
      detail={<DiffCounts {...total(files)} />}
      action={
        <Button
          size="sm"
          variant="ghost"
          // Its words end at the card's 12, as its files' do.
          className="-mr-3 text-ui font-normal text-muted-foreground focus-visible:ring-inset"
          onClick={() => onChanges()}
        >
          Review
        </Button>
      }
      className="overflow-hidden"
    >
      <ul>
        {files.map((file) => {
          const path = fromFolder(file.path, folder)
          const whole = wholeIn(folder, file.path)
          return (
            <li key={file.path} className="flex items-center border-t">
              <button
                type="button"
                title={whole ?? file.path}
                disabled={!whole}
                className="flex min-w-0 flex-1 items-center gap-2 px-3 py-1.5 text-left font-mono text-code transition-colors outline-none hover:bg-raised focus-visible:bg-raised"
                onClick={() => whole && onOpen(whole)}
              >
                <span className="sr-only">Open </span>
                <FilePath path={path} />
                {file.old === undefined && (
                  <span className="shrink-0 font-sans text-meta text-muted-foreground">
                    new
                  </span>
                )}
              </button>
              <Button
                size="sm"
                variant="ghost"
                className="shrink-0 gap-2 font-normal text-muted-foreground focus-visible:ring-inset"
                onClick={() => onChanges(file.path)}
              >
                <DiffCounts added={file.added} removed={file.removed} />
                Changes<span className="sr-only"> in {path}</span>
              </Button>
            </li>
          )
        })}
      </ul>
    </Card>
  )
}

/** A file's path: its folder dimmed, cut short first, and its name. */
function FilePath({ path }: { path: string }) {
  const slash = Math.max(path.lastIndexOf("/"), path.lastIndexOf("\\")) + 1
  return (
    <span className="flex min-w-0 flex-1">
      <span className="truncate text-muted-foreground">
        {path.slice(0, slash)}
      </span>
      <span className="max-w-full shrink-0 truncate">{path.slice(slash)}</span>
    </span>
  )
}
