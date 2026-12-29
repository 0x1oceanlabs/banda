/**
 * The message box as its first message is sent (ADR 0231, decision 6): it
 * goes from the middle of New to the foot of its talk in one move. The
 * Task may be drawn by the same Pane or, where its Project was made for
 * it, by another in its place, so where the box stood is kept by the Task
 * till it is drawn there.
 */
import { slideOf } from "@banda/ui/lib/ease"
import { type RefObject, useLayoutEffect } from "react"

/** How long the move takes. */
const MOVE = 320

const BOX = "[data-slot=composer-box]"
const left = new Map<string, number>()

/** The draft under key `draft` started as `task`: its box leaves from
 * where it is drawn now. */
export function leavesFrom(draft: string, task: string) {
  const box = document.querySelector(`[data-draft="${draft}"] ${BOX}`)
  if (box) left.set(task, box.getBoundingClientRect().top)
}

/** Moves the box in `root` to its place as `thread` is first drawn there,
 * from where its draft had it. */
export function useToFoot(
  root: RefObject<HTMLElement | null>,
  thread: string | null
) {
  useLayoutEffect(() => {
    const from = thread === null ? undefined : left.get(thread)
    if (from === undefined) return
    left.delete(thread!)
    const box = root.current?.querySelector<HTMLElement>(BOX)
    const slide = box && slideOf(box)
    if (!box || !slide) return
    const by = from - box.getBoundingClientRect().top
    if (by === 0) return
    box.animate([{ transform: `translateY(${by}px)` }, { transform: "none" }], {
      ...slide,
      duration: MOVE,
    })
  }, [root, thread])
}
