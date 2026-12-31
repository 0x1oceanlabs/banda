/**
 * The ways from a section to its files: open one on this device, or copy
 * where another machine's is.
 */
import { Button } from "@banda/ui/components/button"
import { copyText } from "@banda/ui/lib/clipboard"
import { cn } from "@banda/ui/lib/utils"
import { CopyIcon, ExternalLinkIcon } from "lucide-react"
import { device } from "../boot"

/** A file of this device's, opened where the Person edits it. */
export function OpenFile({
  file,
  words,
  className,
}: {
  file: string
  words: string
  className?: string
}) {
  // A device that opens nothing outside Banda, as a tab, offers no file.
  if (!device.has("open_outside")) return null
  return (
    <Button
      variant="ghost"
      size="sm"
      className={cn("text-muted-foreground", className)}
      onClick={() => device.settings.reveal(file)}
    >
      <ExternalLinkIcon />
      {words}
    </Button>
  )
}

/** Another machine's file, which this computer cannot open: where it is
 * there, to copy (ADR 0106, decision 7, call 18). */
export function ThereFile({
  path,
  name,
  className,
}: {
  path: string
  name?: string
  className?: string
}) {
  return (
    <Button
      variant="ghost"
      size="sm"
      className={cn(
        "max-w-72 font-mono text-meta text-muted-foreground",
        className
      )}
      title={`Copy where it is on ${name ?? "that machine"}`}
      onClick={() => copyText(path)}
    >
      <span className="truncate">{path}</span>
      <CopyIcon />
    </Button>
  )
}
