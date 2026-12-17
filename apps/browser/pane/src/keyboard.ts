/**
 * The keyboard of the device for a machine's tab (ADR 0132, slice 3): a
 * field nobody sees takes the focus over the picture, so a phone's
 * keyboard comes up for it, and an input method composes in it. A real
 * key goes to the page as it is pressed; what a phone's keyboard or an
 * input method writes into the field goes as what changed in it, text
 * and Backspaces, and an input method's draft as a draft meanwhile.
 * And how much of the window that keyboard covers, for
 * a Pane that keeps above it.
 */
import type { Input } from "@banda/contract/browser"
import { useSyncExternalStore } from "react"

/**
 * What the field holds while nothing was typed: a phone's keyboard says
 * no Backspace in an empty field, so it is never empty.
 */
export const HELD = "_".repeat(32)

const key = (what: "down" | "up", name: string): Input => ({
  kind: "key",
  what,
  key: name,
  code: name,
  mods: 0,
  repeat: false,
})

const pressed = (name: string): Input[] => [key("down", name), key("up", name)]

/**
 * What the Person typed between the field holding `was` and `now`, as
 * the page takes it: a Backspace for each character gone from the end,
 * then the new text, its line ends as Enter. A keyboard that corrects a
 * word takes it back and writes it again, so the page has it corrected
 * too.
 */
export function typed(was: string, now: string): Input[] {
  let same = 0
  while (same < was.length && same < now.length && was[same] === now[same])
    same += 1
  // Never between the two halves of one character.
  const before = was.charCodeAt(same - 1)
  if (same > 0 && before >= 0xd800 && before <= 0xdbff) same -= 1
  const gone = [...was.slice(same)].length
  const inputs = Array.from({ length: gone }, () => pressed("Backspace")).flat()
  now
    .slice(same)
    .split("\n")
    .forEach((line, at) => {
      if (at > 0) inputs.push(...pressed("Enter"))
      if (line) inputs.push({ kind: "text", text: line })
    })
  return inputs
}

/**
 * The input method's draft `text`, which begins at `from` in the field,
 * as the page takes it: with the field's selection in it, a clause the
 * input method converts or its caret.
 */
export function draftOf(
  text: string,
  from: number,
  field: Pick<HTMLTextAreaElement, "selectionStart" | "selectionEnd">
): Input {
  const within = (place: number) =>
    Math.min(Math.max(place - from, 0), text.length)
  const start = within(field.selectionStart)
  return { kind: "draft", text, start, end: within(field.selectionEnd) }
}

/** Whether a press comes from a keyboard that names no key, as a
 * phone's, or from an input method composing: the field takes it, and
 * says what it wrote. */
export function writes(
  press: Pick<KeyboardEvent, "key" | "keyCode" | "isComposing">
): boolean {
  return (
    press.isComposing ||
    press.keyCode === 229 ||
    press.key === "Unidentified" ||
    press.key === "Process"
  )
}

const follow = (changed: () => void) => {
  const view = window.visualViewport
  if (!view) return () => {}
  view.addEventListener("resize", changed)
  view.addEventListener("scroll", changed)
  return () => {
    view.removeEventListener("resize", changed)
    view.removeEventListener("scroll", changed)
  }
}

/** How much of the window's foot the device's keyboard covers now, in
 * CSS pixels: none where it resizes the window itself, or shows none. */
const covered = () => {
  const view = window.visualViewport
  if (!view) return 0
  return Math.max(
    0,
    Math.round(window.innerHeight - view.height - view.offsetTop)
  )
}

/** How much of the window's foot the keyboard covers, as it changes. */
export const useCovered = (): number =>
  useSyncExternalStore(follow, covered, () => 0)
