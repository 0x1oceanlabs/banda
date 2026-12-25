/**
 * Files' video and sound (ADR 0073, decision 6): Chromium's own players,
 * from the file host, which answers ranges, so a long file plays and
 * seeks at once. Their controls are quiet: no download, no speed, no
 * casting. A file Chromium cannot play, as HEVC without the hardware or
 * AVI, shows its facts and opens in its app.
 */
import { Button } from "@banda/ui/components/button"
import { useHeldUrl } from "@banda/ui/hooks/use-held-url"
import { openWithSystem } from "@banda/ui/lib/outside"
import type { PreviewProps } from "@banda/ui/module"
import { AppWindowIcon } from "lucide-react"
import { Facts, Loading } from "../Facts"

/** What a player leaves out of its controls. */
const QUIET = "nodownload noplaybackrate noremoteplayback"

export function Video({ file, local }: PreviewProps) {
  const { url, player } = useHeldUrl(file.url, file.path, file.modified)
  if (url === undefined) return <Loading />
  if (url === null) return <Unplayable file={file} local={local} />
  return (
    <div className="flex min-h-0 flex-1 items-center justify-center bg-black">
      <video
        // A new file plays from its start.
        key={file.path}
        controls
        controlsList={QUIET}
        disablePictureInPicture
        disableRemotePlayback
        preload="metadata"
        aria-label={file.name}
        {...player}
        className="size-full object-contain outline-none"
      />
    </div>
  )
}

export function Audio({ file, local }: PreviewProps) {
  const { url, player } = useHeldUrl(file.url, file.path, file.modified)
  if (url === undefined) return <Loading />
  if (url === null) return <Unplayable file={file} local={local} />
  return (
    <div className="flex min-h-0 flex-1 flex-col items-center justify-center gap-4 p-6">
      <p className="max-w-full truncate text-ui text-muted-foreground">
        {file.name}
      </p>
      <audio
        key={file.path}
        controls
        controlsList={QUIET}
        preload="metadata"
        aria-label={file.name}
        {...player}
        className="w-full max-w-md"
      />
    </div>
  )
}

/** A file Chromium cannot play: its facts, and its app. */
function Unplayable({
  file,
  local,
}: {
  file: PreviewProps["file"]
  local: PreviewProps["local"]
}) {
  const outside = local?.(file.path)
  return (
    <Facts stat={file} note="Banda cannot play this file.">
      {outside && (
        <Button
          size="sm"
          variant="outline"
          className="mt-1"
          onClick={() => openWithSystem(outside)}
        >
          <AppWindowIcon />
          Open in its app
        </Button>
      )}
    </Facts>
  )
}
