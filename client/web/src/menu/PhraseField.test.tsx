// @vitest-environment happy-dom
/**
 * The recovery phrase's field (ADR 0184, #4239): its words go to the file
 * they open and nowhere else, not into what the page keeps, and not into
 * the field as it opens again.
 */
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, expect, test, vi } from "vitest"
import { PhraseField } from "./rows"

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const roots: Root[] = []

afterEach(async () => {
  for (const root of roots.splice(0)) await act(async () => root.unmount())
  document.body.replaceChildren()
})

const PHRASE = "orbit canal velvet humble ladder spice"

async function shown() {
  const said = { open: vi.fn(), back: vi.fn(), typed: vi.fn() }
  const root = createRoot(
    document.body.appendChild(document.createElement("div"))
  )
  roots.push(root)
  await act(() =>
    root.render(
      <PhraseField onOpen={said.open} onBack={said.back} onType={said.typed} />
    )
  )
  const field = document.querySelector("textarea")!
  return { root, field, said }
}

async function type(field: HTMLTextAreaElement, words: string) {
  const set = Object.getOwnPropertyDescriptor(
    HTMLTextAreaElement.prototype,
    "value"
  )!.set!
  await act(async () => {
    set.call(field, words)
    field.dispatchEvent(new Event("input", { bubbles: true }))
  })
}

async function press(field: HTMLTextAreaElement, key: string) {
  await act(async () => {
    field.dispatchEvent(new KeyboardEvent("keydown", { key, bubbles: true }))
  })
}

test("the phrase opens its file by Enter, and is kept nowhere: not by the page, nor by the field opened again", async () => {
  localStorage.clear()
  sessionStorage.clear()
  const { root, field, said } = await shown()
  expect(field.getAttribute("autocomplete")).toBe("off")
  expect(field.getAttribute("spellcheck")).toBe("false")
  // Enter with no words sends nothing; ⌫ with none goes back.
  await press(field, "Enter")
  expect(said.open).not.toHaveBeenCalled()
  await press(field, "Backspace")
  expect(said.back).toHaveBeenCalledOnce()
  await type(field, ` ${PHRASE} `)
  expect(said.typed).toHaveBeenCalled()
  await press(field, "Enter")
  expect(said.open).toHaveBeenCalledExactlyOnceWith(PHRASE)
  // The menu's foot sends its form.
  await act(async () => field.form!.requestSubmit())
  expect(said.open).toHaveBeenCalledTimes(2)
  const kept = [
    ...Object.values({ ...localStorage }),
    ...Object.values({ ...sessionStorage }),
  ]
  expect(kept.join(" ")).not.toContain("velvet")
  await act(async () => root.unmount())
  roots.splice(0)
  const again = await shown()
  expect(again.field.value).toBe("")
})
