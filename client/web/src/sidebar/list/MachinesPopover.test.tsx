// @vitest-environment happy-dom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, expect, test, vi } from "vitest"
import type { Shown } from "@banda/core/react"
import { MachinesPopover } from "./MachinesPopover"

let hosts: Shown[] = []
vi.mock("@banda/core/react", async (original) => ({
  ...(await original<typeof import("@banda/core/react")>()),
  useHosts: () => hosts,
  useHereNamed: () => ({ name: "mac", icon: "laptop" }),
}))
vi.mock("./open", () => ({ useOpen: () => vi.fn() }))
vi.mock("../../bar/update/heard", () => ({ useOpenUpdates: () => vi.fn() }))
vi.mock("../../calls/battery", () => ({ useTurnsOn: () => undefined }))

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

let root: Root | undefined
let page: HTMLElement | undefined

afterEach(() => {
  act(() => root?.unmount())
  page?.remove()
})

const LIVE = {
  state: "live",
  build: null,
  version: null,
  own: { build: null, version: null },
}
const host = (name: string, state: object): Shown =>
  ({
    name,
    named: { name, icon: "server" },
    state: { name, ...state },
  }) as Shown

/** The foot's button with machines `shown`. */
function foot(shown: Shown[]): HTMLElement {
  hosts = shown
  page = document.body.appendChild(document.createElement("div"))
  root = createRoot(page)
  act(() => root?.render(<MachinesPopover />))
  return page.querySelector<HTMLElement>("[data-machines]")!
}

test("a machine away is no matter: the dot stays green and says nothing", () => {
  const button = foot([
    host("arc", LIVE),
    host("devbox", { state: "connecting" }),
  ])
  expect(button.dataset.standing).toBe("away")
  expect(button.querySelector("i")!.className).toMatch(/\bbg-added\b/)
  expect(button.textContent).toBe("")
  expect(button.querySelector("svg")).toBeNull()
})

test("one that asks takes a call's colour and its words, and counts the rest that call", () => {
  const button = foot([
    host("arc", { state: "connecting" }),
    host("devbox", { state: "signin", url: "https://login" }),
    host("gpu", { state: "signin", url: "https://login" }),
  ])
  expect(button.dataset.standing).toBe("asks")
  expect(button.querySelector("i")!.className).toMatch(/\bbg-attention\b/)
  expect(button.textContent).toBe("devbox asks +1")
})
