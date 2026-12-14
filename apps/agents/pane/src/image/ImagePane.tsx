/**
 * An image of a Thread that is no file, looked at whole (ADR 0193,
 * decision 4): a message's, an attachment's, a tool's answer. It is drawn
 * by the previewer the window has for pictures, Files' own, which fits,
 * zooms at the pointer and pans: the chat draws no viewer of its own. It
 * peeks over the desk (Quick Look) or stays as a Pane.
 */
import { Suspense, useCallback, useMemo } from "react"
import { ImageIcon } from "lucide-react"
import type { ProjectId } from "@banda/contract"
import type { ImageId } from "@banda/contract/agents"
import { Spinner } from "@banda/ui/components/spinner"
import { useDark } from "@banda/ui/hooks/use-dark"
import { useSignal } from "@banda/ui/hooks/use-signal"
import {
  pickPreviewer,
  previewOf,
  readBytes,
  usePreviewers,
} from "@banda/ui/lib/previewers"
import { type Action, takes } from "@banda/ui/module"
import { definePane, type PaneProps, paneOf } from "@banda/ui/pane"
import { useImageReader, useUrl } from "../entries/parts/MessageImages"

/** An image by the id the engine keeps it under, with its name and its
 * kind, by which the picture's previewer is picked. */
export type ImageArgs = { image: ImageId; name: string; mime: string }

export const imagePane = definePane<ImageArgs>({
  kind: "agents.image",
  name: "Image",
  title: (args) => args.name,
  icon: ImageIcon,
  // One Pane per image.
  identity: (args) => args.image,
  // Another machine's Thread's image opens too, read from that machine's
  // engine, as its Visual does.
  elsewhere: true,
  Pane: ImagePane,
})

function ImagePane({ engine, project, args, peek }: PaneProps<ImageArgs>) {
  const reader = useImageReader(engine, project)
  const url = useUrl(reader, args.image)
  const all = usePreviewers()
  const previewer = useMemo(
    () => pickPreviewer(all, { path: args.name, mime: args.mime }),
    [all, args.name, args.mime]
  )
  const theme = useDark() ? "dark" : "light"
  const signal = useSignal(url)
  const bytes = useCallback(
    (range?: { from: number; to?: number }) => readBytes(url, range, signal),
    [url, signal]
  )
  if (url === undefined) return <Busy />
  if (url === null)
    return (
      <p className="m-auto text-meta text-muted-foreground">
        {args.name} could not be shown.
      </p>
    )
  // No picture previewer here, as with Files off: the picture, fitted.
  if (!previewer)
    return (
      <img
        src={url}
        alt={args.name}
        className="m-auto max-h-full max-w-full object-contain p-6"
      />
    )
  return (
    <div className="flex h-full min-h-0 flex-col">
      <Suspense fallback={<Busy />}>
        {previewOf(previewer, {
          file: {
            path: args.name,
            shown: args.name,
            name: args.name,
            mime: args.mime,
            size: null,
            modified: null,
            url,
          },
          read: bytes,
          mode: peek ? "quick" : "pane",
          line: null,
          theme,
          signal,
          engine,
          project,
          kept: NOTHING_KEPT,
          keep: ignore,
        })}
      </Suspense>
    </div>
  )
}

const NOTHING_KEPT = {}

const ignore = () => {}

function Busy() {
  return (
    <div className="m-auto">
      <Spinner />
    </div>
  )
}

/** An image of a Thread whole (ADR 0193): over the desk in Quick Look,
 * or with `keep` as a Pane beside, as ↵ keeps one from Quick Look. */
export const showImage: Action = {
  id: "agents.image.show",
  title: "Show an image of a Task",
  section: "Tasks",
  unlisted: true,
  args: takes(
    {
      image: "the image's id, as the engine keeps it",
      name: "its name",
      mime: "its kind, as image/png",
      project: "the Project of its Task",
      keep: { flag: "true: as a Pane beside, not in Quick Look" },
    },
    ["image", "name", "mime"]
  ),
  run: (window, args = {}) => {
    const { image, name, mime, project, keep } = args
    if (
      typeof image !== "string" ||
      typeof name !== "string" ||
      typeof mime !== "string"
    )
      return
    const pane = paneOf(imagePane, { image, name, mime })
    const where =
      typeof project === "string" ? (project as ProjectId) : undefined
    if (keep === true) window.open(pane, where, { again: false })
    else window.peek(pane, where)
  },
}
