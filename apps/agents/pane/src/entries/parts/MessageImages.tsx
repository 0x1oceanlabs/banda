import { useEffect, useMemo, useState } from "react"
import { Refused, type Engine, type ProjectId } from "@banda/contract"
import type { Image, ImageId } from "@banda/contract/agents"
import { Spinner } from "@banda/ui/components/spinner"
import {
  Thumbnail,
  ThumbnailBusy,
  ThumbnailImage,
} from "@banda/ui/components/thumbnail"
import { ImageOffIcon } from "lucide-react"
import { lookedFrom } from "@banda/ui/components/look-buttons"
import { readsTokensOf, tokenUrl } from "@banda/ui/hooks/use-file-url"
import { UNNAMED, urlOf } from "../../composer/images"
import { useLookImage } from "../../image/look"

/** Shows the images a Thread's messages carry. */
export type ImageReader = {
  /** An image as a URL the page shows, read once while the Pane is
   * open: its bytes read by a token beside the API as a `blob:` URL, or a
   * `data:` URL where the engine or this device reads no token (P4-2,
   * #3135). */
  read: (image: ImageId) => Promise<string>
  /** Remembers a URL the window already has, such as for an image just
   * added. */
  remember: (image: ImageId, url: string) => void
  /** The URL already read, if it is. */
  peek: (image: ImageId) => string | undefined
  /** Lets go of an image's URL, such as one taken off the message. */
  forget: (image: ImageId) => void
}

export function useImageReader(
  engine: Engine,
  project: ProjectId
): ImageReader {
  const reader = useMemo(() => imageReader(engine, project), [engine, project])
  useEffect(() => () => reader.close(), [reader])
  return reader
}

/** The images of Project `project` as `engine`, a Pane's session, gives
 * them, each read once. A token's bytes are read whole as it is given,
 * so the URL lasts while the Pane does, past the token's hour and the
 * engine's restarts; base64 where they cannot be read so. */
export function imageReader(
  engine: Engine,
  project: ProjectId
): ImageReader & { close: () => void } {
  const urls = new Map<ImageId, Promise<string>>()
  const ready = new Map<ImageId, string>()
  // The `blob:` URLs made since the Pane last closed, let go as it closes:
  // the Thread and the composer may show one image at once.
  const made = new Set<string>()
  let era = 0
  let tokens = readsTokensOf(engine)
  const base64 = (image: ImageId) =>
    engine.call("agents.image", { image }, { project }).then(urlOf)
  const ask = async (image: ImageId) => {
    const started = era
    if (!tokens) return base64(image)
    const answer = await engine
      .call("agents.image", { image, token: true }, { project })
      // An engine before `token` (#3213) refuses it as a parameter it
      // does not take, `invalid`: a refusal `agents.image` gives nothing
      // else. It is not asked for one again.
      .catch((error: unknown) => {
        if (!(error instanceof Refused) || error.refusal.code !== "invalid")
          throw error
        tokens = false
        return null
      })
    if (!answer) return base64(image)
    if (!answer.token) return urlOf(answer)
    const at = tokenUrl(engine, answer.token.token, "media")
    const bytes = at ? await blobAt(at) : null
    if (!bytes) return base64(image)
    const url = URL.createObjectURL(bytes)
    if (started !== era) {
      URL.revokeObjectURL(url)
      throw new Error("The Pane closed while its image was read.")
    }
    made.add(url)
    return url
  }
  return {
    read: (image) => {
      const known = urls.get(image)
      if (known) return known
      const asked = ask(image)
      asked.then(
        (read) => urls.get(image) === asked && ready.set(image, read),
        // A read that failed goes again the next time.
        () => urls.get(image) === asked && urls.delete(image)
      )
      urls.set(image, asked)
      return asked
    },
    remember: (image, url) => {
      urls.set(image, Promise.resolve(url))
      ready.set(image, url)
    },
    peek: (image) => ready.get(image),
    forget: (image) => {
      urls.delete(image)
      ready.delete(image)
    },
    close: () => {
      era += 1
      for (const url of made) URL.revokeObjectURL(url)
      made.clear()
      urls.clear()
      ready.clear()
    },
  }
}

/** How long a token's bytes are waited for before base64 is asked. */
const SLOW = 30_000

/** The bytes the byte host serves at `url`, or none where it refuses or
 * is slow. */
const blobAt = (url: string): Promise<Blob | null> =>
  fetch(url, { signal: AbortSignal.timeout(SLOW) }).then(
    (read) => (read.ok ? read.blob() : null),
    () => null
  )

/** The images a message carries, above its text: a press looks at one
 * whole, in Quick Look (ADR 0193). */
export function MessageImages({
  images,
  reader,
}: {
  images: Image[]
  reader: ImageReader
}) {
  if (images.length === 0) return null
  return (
    <ul aria-label="Images" className="flex flex-wrap justify-end gap-2">
      {images.map((image) => (
        <li key={image.id}>
          <ThreadImage image={image} reader={reader} />
        </li>
      ))}
    </ul>
  )
}

/** An image of a Thread, small: a press looks at it whole. `wide`, as wide
 * as a picture a tool call answered shows, in its own shape. */
export function ThreadImage({
  image,
  reader,
  size = "lg",
}: {
  image: Image
  reader: ImageReader
  size?: "lg" | "wide"
}) {
  const url = useUrl(reader, image.id)
  const look = useLookImage()
  const name = image.name ?? UNNAMED
  if (url === null)
    return (
      <Thumbnail
        title={`${name} could not be shown.`}
        size={size}
        className="flex items-center justify-center text-muted-foreground"
      >
        <ImageOffIcon className="size-5" />
      </Thumbnail>
    )
  if (url === undefined)
    return (
      <Thumbnail title={name} size={size}>
        <ThumbnailBusy>
          <Spinner />
        </ThumbnailBusy>
      </Thumbnail>
    )
  const picture = <ThumbnailImage src={url} alt={name} />
  if (!look)
    return (
      <Thumbnail title={name} size={size}>
        {picture}
      </Thumbnail>
    )
  return (
    <Thumbnail
      render={<button type="button" />}
      data-quick-look=""
      aria-label={`Quick Look ${name}`}
      title={name}
      size={size}
      className="cursor-zoom-in"
      onClick={(event) => {
        lookedFrom(event.currentTarget)
        look({ image: image.id, name, mime: image.mime })
      }}
    >
      {picture}
    </Thumbnail>
  )
}

/** The image's URL once read: `undefined` while it is read, `null` when
 * it could not be. */
export function useUrl(reader: ImageReader, image: ImageId | undefined) {
  const [read, setRead] = useState<{ image: ImageId; url: string | null }>()
  useEffect(() => {
    if (image === undefined) return
    let current = true
    reader.read(image).then(
      (url) => current && setRead({ image, url }),
      () => current && setRead({ image, url: null })
    )
    return () => {
      current = false
    }
  }, [reader, image])
  if (image === undefined) return undefined
  return read?.image === image ? read.url : reader.peek(image)
}
