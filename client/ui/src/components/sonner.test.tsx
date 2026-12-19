// @vitest-environment happy-dom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, expect, test } from "vitest"
import { Toaster, toast } from "./sonner"

const flags = globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }
flags.IS_REACT_ACT_ENVIRONMENT = true

let root: Root | undefined
afterEach(async () => {
  toast.dismiss()
  await act(async () => root?.unmount())
  document.body.replaceChildren()
})

test("a toast is the kit's card: no coloured edge, its kind in its icon, and a × on it (#4436)", async () => {
  const host = document.body.appendChild(document.createElement("div"))
  root = createRoot(host)
  await act(async () => root!.render(<Toaster />))
  // Sonner draws a toast on the next tick.
  await act(async () => {
    toast.error("Could not push", { description: "The remote refused it" })
    await new Promise((done) => setTimeout(done, 10))
  })
  const card = document.querySelector<HTMLElement>("[data-sonner-toast]")
  expect(card).not.toBeNull()
  expect(card!.className).not.toMatch(/\bborder-l/)
  expect(card!.querySelector("[data-icon] svg")?.getAttribute("class")).toMatch(
    /\btext-destructive\b/
  )
  expect(card!.querySelector("[data-close-button]")).not.toBeNull()
})
