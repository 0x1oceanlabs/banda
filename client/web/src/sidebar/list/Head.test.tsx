// @vitest-environment happy-dom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, test, vi } from "vitest"
import { Head } from "./Head"

const open = vi.fn()
vi.mock("./open", () => ({ useOpen: () => open }))

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

let root: Root | undefined
let page: HTMLElement

beforeEach(() => {
  page = document.body.appendChild(document.createElement("div"))
  root = createRoot(page)
  act(() => root?.render(<Head />))
})

afterEach(() => {
  act(() => root?.unmount())
  page.remove()
  open.mockClear()
})

const button = (name: string) =>
  page.querySelector<HTMLElement>(`button[aria-label="${name}"]`)!

test("Search opens the Banda menu, the one search", () => {
  act(() => button("Search").click())
  expect(open.mock.calls).toEqual([["menu.open"]])
})

test("+ opens a new Pane, as its key does", () => {
  act(() => button("New Pane").click())
  expect(open.mock.calls).toEqual([["pane.new"]])
})
