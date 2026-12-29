import type { JsonValue, ProjectId } from "@banda/contract"
import { type Mint, useMinted } from "../hooks/use-file-url"
import { useHeldUrl } from "../hooks/use-held-url"
import { localPath } from "../lib/file-links"
import { createContext, useContext, useMemo, useState } from "react"
import { LookButtons, lookedFrom } from "./look-buttons"

/** How a local picture, by its path as written, is looked at whole (ADR
 * 0193): in Quick Look, or kept as a Pane beside; none where the host
 * cannot show that path. */
export type ShowPicture = (
  path: string
) => { look: () => void; keep?: () => void } | null

/** A whole path looked at as any file is (ADR 0193): in Quick Look, or
 * kept as its own Pane, through `show.file@1`; from a chat, Quick Look
 * over the whole window (`whole`, #3671). */
export function showFile(
  run: (action: string, args: { [key: string]: JsonValue }) => void,
  project: ProjectId,
  file: string,
  whole = false
) {
  return {
    look: () => run("show.file@1", { file, project, peek: true, whole }),
    keep: () => run("show.file@1", { file, project }),
  }
}

/** The engine gives a token for a local path, which the Pane names as a
 * URL; markdown never reads the filesystem. The host says how a picture
 * is looked at whole, as its Pane runs actions; without that, it opens
 * nothing. `from` says what the paths are read from: as it changes, the
 * same path names another file. */
type Host = { from: string; resolve: Mint; show?: ShowPicture }
const Host = createContext<Host | null>(null)
export function MarkdownMedia({
  from,
  resolve,
  show,
  children,
}: Host & { children: React.ReactNode }) {
  const host = useMemo(() => ({ from, resolve, show }), [from, resolve, show])
  return <Host value={host}>{children}</Host>
}

function kindOf(src: string) {
  const ext = src.split(".").at(-1)?.toLowerCase()
  if (
    ["png", "jpg", "jpeg", "gif", "webp", "avif", "bmp", "svg"].includes(
      ext ?? ""
    )
  )
    return "image"
  if (["mp4", "webm", "mov", "m4v", "ogv"].includes(ext ?? "")) return "video"
  if (["mp3", "wav", "ogg", "m4a", "aac", "flac"].includes(ext ?? ""))
    return "audio"
  return null
}

/** An image a reply shows: a web one as it is, a local file embedded.
 * Whatever a local one shows, Copy writes it as it was written (ADR
 * 0063, decision 4). */
export function MarkdownImage({
  src,
  alt = "",
}: {
  src?: string | Blob
  alt?: string
}) {
  const path = typeof src === "string" ? src : ""
  if (!localPath(path)) return <img src={path} alt={alt} />
  return (
    <span className="contents" data-media={path} data-alt={alt}>
      <LocalMedia path={path} alt={alt} />
    </span>
  )
}

/** An embedded local file. A refusal stays readable as a file link;
 * playback is always the Person's, never automatic. */
function LocalMedia({ path, alt }: { path: string; alt: string }) {
  const host = useContext(Host)
  const resolve = host?.resolve ?? null
  const kind = kindOf(path)
  // Renewed while mounted; a persisted reply never keeps an expired URL.
  const given = useMinted(kind ? resolve : null, path)
  // A player holds its URL, so a renewed one does not start it again.
  const file = `${host?.from}\0${path}`
  const { url: held, player } = useHeldUrl(given, file)
  // The URL a picture failed to load from, until the next.
  const [broken, setBroken] = useState<string | null>(null)
  const url = kind !== "image" ? held : given === broken ? null : given
  const name = alt || path.split("/").at(-1) || path
  if (url === null)
    return (
      <a
        href={path}
        title={path}
        className="my-2 block w-fit text-primary underline"
      >
        {name}
        {kind && resolve ? " (unavailable)" : ""}
      </a>
    )
  if (url === undefined)
    return (
      <span role="status" className="text-muted-foreground">
        Loading {name}…
      </span>
    )
  if (kind === "video")
    return (
      <video
        key={file}
        aria-label={name}
        controls
        preload="metadata"
        {...player}
        className="my-2 max-h-96 max-w-full rounded-control"
      />
    )
  if (kind === "audio")
    return (
      <span className="my-2 flex max-w-full flex-col gap-1">
        <span className="text-meta text-muted-foreground">{name}</span>
        <audio
          key={file}
          aria-label={name}
          controls
          preload="metadata"
          {...player}
          className="max-w-full"
        />
      </span>
    )
  const picture = (
    <img
      src={url}
      alt={alt}
      onError={() => setBroken(url)}
      loading="lazy"
      className="max-h-96 max-w-full rounded-control object-contain"
    />
  )
  const shown = host?.show?.(path)
  if (!shown) return <span className="my-2 block w-fit">{picture}</span>
  const { look, keep } = shown
  // Its buttons above it, always shown (ADR 0193, decision 2); a click on
  // it is Quick Look too. In a Question's words they stand over it
  // (`globals.css`, `data-asks`).
  return (
    <span
      data-picture=""
      className="my-2 flex w-fit max-w-full flex-col items-end gap-0.5"
    >
      <span data-picture-acts="" className="flex gap-0.5">
        <LookButtons
          open={(kept) => (kept && keep ? keep() : look())}
          keeps={!!keep}
        />
      </span>
      <button
        type="button"
        aria-label={`Quick Look ${name}`}
        onClick={(event) => {
          // Its steps start from its row's Quick Look, which takes the
          // keys as a press of it would.
          const opener =
            event.currentTarget.parentElement?.querySelector<HTMLElement>(
              "[data-quick-look]"
            ) ?? null
          opener?.focus({ preventScroll: true })
          lookedFrom(opener)
          look()
        }}
        className="block max-w-full cursor-zoom-in rounded-control focus-visible:ring-2 focus-visible:ring-ring"
      >
        {picture}
      </button>
    </span>
  )
}
