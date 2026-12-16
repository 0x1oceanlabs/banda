/**
 * The files of the Person's device given a machine's tab, in the browser
 * Pane's bar (#3618): where they are on the tab's machine, each copied as
 * a path, and that they go as the tab does.
 */
import type { GivenFile } from "@banda/contract/browser"
import { Button } from "@banda/ui/components/button"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuGroup,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@banda/ui/components/dropdown-menu"
import { toast } from "@banda/ui/components/sonner"
import { copyText } from "@banda/ui/lib/clipboard"
import { FileIcon, FileUpIcon } from "lucide-react"
import { Fragment } from "react"

/** The files given the tab, once there is one. */
export function YourFiles({
  given,
  machine,
}: {
  given: readonly GivenFile[] | undefined
  /** The name of the tab's machine. */
  machine: string
}) {
  if (!given?.length) return null
  // The tab's folder, which holds a folder for each file, of a machine
  // with either slash.
  const up = (path: string) =>
    path.slice(0, Math.max(path.lastIndexOf("/"), path.lastIndexOf("\\")))
  const folder = up(up(given[0]!.path))
  const copy = (file: string) =>
    void copyText(file).then(() => toast.success("Path copied"))
  return (
    <DropdownMenu>
      <DropdownMenuTrigger
        render={
          <Button
            variant="ghost"
            size="icon-xs"
            aria-label="Your files for this tab"
            title="Your files for this tab"
            className="shrink-0"
          />
        }
      >
        <FileUpIcon />
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end" className="w-72">
        <DropdownMenuGroup>
          <DropdownMenuLabel>Your files for this tab</DropdownMenuLabel>
          {given.map((file) => (
            <DropdownMenuItem key={file.path} onClick={() => copy(file.path)}>
              <FileIcon />
              <span className="min-w-0 flex-1 truncate">{file.name}</span>
              <span className="text-meta text-muted-foreground">Copy path</span>
            </DropdownMenuItem>
          ))}
        </DropdownMenuGroup>
        <DropdownMenuSeparator />
        <div className="px-2 py-1.5 text-meta text-muted-foreground">
          <p>
            On {machine}, in{" "}
            <span className="font-mono wrap-anywhere">
              {folder.split(/(?<=[/\\])/).map((part, at) => (
                // A long path goes on to the next line after a slash.
                <Fragment key={at}>
                  {part}
                  <wbr />
                </Fragment>
              ))}
            </span>
          </p>
          <p>They go when the tab closes.</p>
        </div>
      </DropdownMenuContent>
    </DropdownMenu>
  )
}
