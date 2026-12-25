/**
 * The URL a player or a frame shows a file from: the first one given for
 * each version of the file, so the URL renewed within the hour does not
 * start it again. A player its URL no longer feeds, as after a long sleep
 * or its engine's restart, takes the newest, and goes on from where it
 * stands (#3858).
 */
import { type SyntheticEvent, useState } from "react"
import type { PreviewFile } from "@banda/ui/module"

type Held = {
  version: string
  url: string
  /** How the URL feeds its player. A dead one leaves it waiting, often
   * with no error; one of a file it cannot play breaks it. */
  is: "enough" | "waits" | "broke"
  /** Where its player stood as it broke: the next one opens there. */
  at?: number
}

/**
 * What to show this version of `file` from, of the URLs `given` for it in
 * turn: undefined while one is asked for, null when it is refused, or
 * broke with none newer. `player` goes on the `<video>` or `<audio>` that
 * plays it, whose key is the file's path: it stays the same one as its URL
 * changes, so its sound and what the Person does meanwhile stay too.
 */
export function useHeldUrl(
  given: string | null | undefined,
  file: Pick<PreviewFile, "path" | "modified">
) {
  const version = `${file.path}\0${file.modified}`
  const [kept, setKept] = useState<Held>()
  const held = kept?.version === version ? kept : undefined
  if (given && (!held || (held.is !== "enough" && held.url !== given)))
    setKept({ version, url: given, is: "enough", at: held?.at })
  const broke = held?.is === "broke" && held.url === given
  const url = given === null || broke ? null : held?.url
  // By what is kept as it runs: two events may come before one draw.
  const feeds = (is: Held["is"], at?: number) =>
    setKept((now) =>
      now?.version === version && now.is !== is ? { ...now, is, at } : now
    )
  return {
    url,
    player: {
      // Its URL comes once it is in the page: React hears no event of a
      // media element before, and a small file breaks sooner.
      ref: (media: HTMLMediaElement | null) => {
        const had = media?.getAttribute("src")
        if (!media || !url || had === url) return
        const { currentTime, paused } = media
        media.src = url
        // Both hold from now, before the file is read.
        media.currentTime = had ? currentTime : (held?.at ?? 0)
        if (had && !paused) media.play().catch(() => {})
      },
      onSeeking: () => feeds("waits"),
      onWaiting: () => feeds("waits"),
      onSeeked: () => feeds("enough"),
      onPlaying: () => feeds("enough"),
      onError: ({ currentTarget: media }: SyntheticEvent<HTMLMediaElement>) =>
        feeds("broke", media.currentTime),
    },
  }
}
