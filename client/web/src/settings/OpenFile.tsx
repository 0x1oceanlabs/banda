/**
 * The ways from a section to its files: open one on this device, or copy
 * where another machine's is.
 */
import { Button } from "@banda/ui/components/button"
import { copyText } from "@banda/ui/lib/clipboard"
import { CopyIcon, ExternalLinkIcon } from "lucide-react"
import { device } from "../boot"

/** A file of this device's, opened where the Person edits it. */
export function OpenFile({ file, words }: { file: string; words: string }) {
  // A device that opens nothing outside Banda, as a tab, offers no file.
  if (!device.has("open_outside")) return null
  return (
    <Button
      variant="ghost"
      size="sm"
      className="text-muted-foreground"
      onClick={() => device.settings.reveal(file)}
    >
      <ExternalLinkIcon />
      {words}
    </Button>
  )
}

/** Another machine's file, which this computer cannot open: where it is
 * there, to copy (ADR 0106, decision 7, call 18). */
export function ThereFile({ path, name }: { path: string; name?: string }) {
  return (
    <Button
      variant="ghost"
      size="sm"
      className="max-w-72 font-mono text-meta text-muted-foreground"
      title={`Copy where it is on ${name ?? "that machine"}`}
      onClick={() => copyText(path)}
    >
      <span className="truncate">{path}</span>
      <CopyIcon />
    </Button>
  )
}
