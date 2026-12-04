import { useEffect, useMemo, useState } from "react"
import type { Engine, ProjectId } from "@banda/contract"
import type { Image, ImageId } from "@banda/contract/agents"
import { DialogTrigger } from "@banda/ui/components/dialog"
import { Spinner } from "@banda/ui/components/spinner"
import {
  Thumbnail,
  ThumbnailBusy,
  ThumbnailImage,
} from "@banda/ui/components/thumbnail"
import { ImageOffIcon } from "lucide-react"
import { UNNAMED, urlOf } from "../../composer/images"
import { ImagePreview } from "@banda/ui/components/image-preview"

/** Shows the images a Thread's messages carry. */
export type ImageReader = {
  /** An image as a `data:` URL, read once while the Pane is open. */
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
  return useMemo(() => {
    const urls = new Map<ImageId, Promise<string>>()
    const ready = new Map<ImageId, string>()
    return {
      read: (image) => {
        let url = urls.get(image)
        if (!url) {
          url = engine.call("agents.image", { image }, { project }).then(urlOf)
          url.then(
            (read) => ready.set(image, read),
            // A read that failed goes again the next time.
            () => urls.delete(image)
          )
          urls.set(image, url)
        }
        return url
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
    }
  }, [engine, project])
}

/** The images a message carries, above its text: a press shows one
 * whole. */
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

/** An image of a Thread, small: a press shows it whole. `wide`, as wide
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
  return (
    <ImagePreview name={name} url={url}>
      <Thumbnail
        render={<DialogTrigger />}
        aria-label={`Open ${name}`}
        title={name}
        size={size}
        className="cursor-zoom-in"
      >
        <ThumbnailImage src={url} alt={name} />
      </Thumbnail>
    </ImagePreview>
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
