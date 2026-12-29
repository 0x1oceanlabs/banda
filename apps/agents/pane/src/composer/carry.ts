/**
 * What a new Task's message carries goes along as the draft moves to
 * another Project or machine (ADR 0231, decision 5; #5772): a Project's
 * engine keeps its pictures, and the files dropped on it, for that Project
 * alone. Each is read where it is and kept again where the draft goes,
 * all before anything moves, so a draft whose picture cannot be read
 * stays where it is with all it has.
 */
import type { Engine, ProjectId } from "@banda/contract"
import type { Image } from "@banda/contract/agents"
import { fileMint } from "@banda/ui/hooks/use-file-url"
import { KINDS } from "@banda/ui/lib/prompt"
import { keepFile } from "@banda/ui/lib/upload"
import { blobAt, readImage } from "../entries/parts/MessageImages"
import { attachImage, UNNAMED } from "./images"

/** A Project, on the machine whose engine this is. */
export type Place = { engine: Engine; project: ProjectId }

/** What of a draft is a Project's own. */
export type Carried = { text: string; images: Image[] }

/** What a draft's own became in the Project it went to: each file kept by
 * its path, and each picture by its id, as they were in the one it left. */
export type Brought = {
  files: Record<string, string>
  images: Record<string, Image>
}

/** Whether all that `carried` has of Project `project`'s own was
 * `brought`: something may have joined it while the rest went. */
export const isBrought = (
  { text, images }: Carried,
  project: ProjectId,
  brought: Brought
): boolean =>
  images.every(({ id }) => id in brought.images) &&
  keptIn(text, project).every((path) => path in brought.files)

/** `carried` with what was `brought` in place of what it was. */
export const asBrought = (
  { text, images }: Carried,
  { files, images: there }: Brought
): Carried => ({
  text: text.replace(KINDS.file.read, (all, before, path) =>
    path in files ? `${before}${KINDS.file.write(files[path]!)}` : all
  ),
  images: images.map((image) => there[image.id] ?? image),
})

/** One thing that cannot go, by its name. */
export class NotCarried extends Error {
  readonly named: string
  constructor(named: string) {
    super(`${named} cannot go along.`)
    this.named = named
  }
}

/** The files `text` names that were dropped on Project `project`: in its
 * data, in a folder of their own each (`bytes.keep`). */
export function keptIn(text: string, project: ProjectId): string[] {
  const own = new RegExp(`[/\\\\]projects[/\\\\]${project}[/\\\\]files[/\\\\]`)
  const paths = [...text.matchAll(KINDS.file.read)].map(([, , path]) => path!)
  return [...new Set(paths.filter((path) => own.test(path)))]
}

/** Attaches in Project `to` every picture of `carried`, and keeps there
 * every file its text names, from `from`, but what was `brought` already.
 * Fails with {@link NotCarried} for the first that cannot go. */
export async function carry(
  { text, images }: Carried,
  from: Place,
  to: Place,
  brought: Brought = { files: {}, images: {} }
): Promise<Brought> {
  const each = <T>(named: string, go: Promise<T>) =>
    go.catch((error: unknown) => {
      console.warn(`banda: ${named} did not go along`, error)
      throw new NotCarried(named)
    })
  const read = fileMint(from.engine, from.project)
  const picture = async ({ id, mime, name }: Image) => {
    const file = await bytesIn(from, id)
    return attachImage(to.engine, to.project, { mime, name, file })
  }
  const file = async (path: string, name: string) => {
    const url = await read?.(path)
    if (!url) throw new Error("its machine does not give it")
    const bytes = await blobAt(url, true)
    if (!bytes) throw new Error("its bytes do not come")
    return keepFile(to.engine, to.project, new File([bytes], name))
  }
  const [pictures, files] = await Promise.all([
    Promise.all(
      images
        .filter(({ id }) => !(id in brought.images))
        .map(async (image) => {
          const there = await each(image.name || UNNAMED, picture(image))
          return [image.id, there] as const
        })
    ),
    Promise.all(
      keptIn(text, from.project)
        .filter((path) => !(path in brought.files))
        .map(async (path) => {
          const name = path.slice(
            Math.max(path.lastIndexOf("/"), path.lastIndexOf("\\")) + 1
          )
          return [path, await each(name, file(path, name))] as const
        })
    ),
  ])
  return {
    files: { ...brought.files, ...Object.fromEntries(files) },
    images: { ...brought.images, ...Object.fromEntries(pictures) },
  }
}

/** The bytes of `image` as its Project's engine has them. */
async function bytesIn({ engine, project }: Place, image: Image["id"]) {
  const got = await readImage(engine, project, image)
  if (got.bytes) return got.bytes
  if (got.data.data === undefined)
    throw new Error("agents.image answered no bytes")
  const bytes = Uint8Array.from(atob(got.data.data), (one) => one.charCodeAt(0))
  return new Blob([bytes])
}
