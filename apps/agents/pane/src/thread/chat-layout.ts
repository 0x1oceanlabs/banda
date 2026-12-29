/** The transcript, its end button and the composer share a column.
 * Thread Details may shift it left. A sub-agent's own dock stays centred.
 * Only the scrolling viewport has to account for a scrollbar. */
import { DETAILS_SPACE } from "@banda/ui/components/thread-details"

const width = "max-w-(--chat-column)"
const place = "mr-auto ml-(--chat-left,auto)"
const body = `${width} w-full px-(--chat-gutter)`
const dock = `${body} flex flex-col gap-1.5`
const column = `${place} ${body} pb-6`

export const CHAT = {
  question: `${place} ${body} flex max-h-1/3 shrink-0 flex-col pt-[calc(--spacing(2)+var(--under-top))]`,
  // Centre on the space before the card. Measure the Thread itself,
  // including any room the scrollbar takes from the transcript.
  beside: {
    "--details-space": `${DETAILS_SPACE}px`,
    "--chat-left":
      "max(0px, (100cqw - var(--details-space) - var(--chat-column)) / 2)",
  },
  // Under a place's own controls, as the phone's bar, the log scrolls
  // under them and its first line clears them, as the composer's last
  // does below (#4512).
  log: `${column} gap-5 pt-[calc(--spacing(4)+var(--under-top))]`,
  // What waits below, under no controls (`WhenBack`).
  waits: `${column} pt-4`,
  end: `${place} ${width} absolute inset-x-0 bottom-0`,
  composer: `${place} ${dock} min-h-0 pb-[calc(--spacing(4)+var(--under-bottom))]`,
  // What stands over and under the box in New (ADR 0231).
  start: `mx-auto shrink-0 ${body}`,
  subagent: `mx-auto ${dock} pb-4`,
}
