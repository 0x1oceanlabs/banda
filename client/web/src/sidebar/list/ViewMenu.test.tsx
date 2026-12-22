// @vitest-environment happy-dom
import type { Look } from "@banda/contract/look"
import { DEFAULT_SIDEBAR, type Sidebar } from "@banda/contract/sidebar"
import { takeLook } from "@banda/ui/lib/look"
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, test, vi } from "vitest"
import { onThisDevice } from "../../settings/write"
import { ViewRows } from "./ViewMenu"

vi.mock("../../settings/write", () => ({
  logged: () => undefined,
  onThisDevice: { set: vi.fn(() => Promise.resolve([])) },
}))

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

let root: Root | undefined
let page: HTMLElement

beforeEach(() => {
  page = document.body.appendChild(document.createElement("div"))
})

afterEach(() => {
  act(() => root?.unmount())
  page.remove()
  vi.mocked(onThisDevice.set).mockClear()
})

/** The menu's rows for `sidebar`, as the look has it, in force too. */
function draw(sidebar: Sidebar = DEFAULT_SIDEBAR) {
  takeLook({ sidebar } as Look)
  root = createRoot(page)
  act(() => root?.render(<ViewRows sidebar={sidebar} />))
}

/** The option `name` of the choice `label`. */
const option = (label: string, name: string) =>
  [
    ...page.querySelectorAll(
      `[role=radiogroup][aria-label="${label}"] [role=radio]`
    ),
  ].find((one) => one.textContent === name) as HTMLElement

const picked = (label: string) =>
  [
    ...page.querySelectorAll(
      `[role=radiogroup][aria-label="${label}"] [aria-checked=true]`
    ),
  ].map((one) => one.textContent)

const switchOf = (label: string) =>
  page.querySelector<HTMLElement>(`[role=switch][aria-label="${label}"]`)!

const writes = () => vi.mocked(onThisDevice.set).mock.calls

test("the new window offers Inbox and Projects and one or two lines (Roma, 2026-12-18; #4241)", () => {
  draw({ ...DEFAULT_SIDEBAR, card: 3, bySection: false })
  expect(
    [...page.querySelectorAll("[role=radiogroup], [role=switch]")].map((one) =>
      one.getAttribute("aria-label")
    )
  ).toEqual([
    "Layout",
    "Card lines",
    "Your turn first",
    "Show Arc's Tasks in the sidebar",
  ])
  expect(
    [
      ...page.querySelectorAll(
        '[role=radiogroup][aria-label="Card lines"] [role=radio]'
      ),
    ].map((one) => one.textContent)
  ).toEqual(["1", "2"])
  expect(picked("Card lines")).toEqual(["2"])
  act(() => option("Layout", "Projects").click())
  act(() => option("Card lines", "1").click())
  act(() => switchOf("Show Arc's Tasks in the sidebar").click())
  act(() => option("Your turn first", "Newest").click())
  expect(writes()).toEqual([
    ["sidebar.toml", "group", '"project"'],
    ["sidebar.toml", "card", "1"],
    ["sidebar.toml", "arcs.tasks", "false"],
    ["sidebar.toml", "inbox.order", '"newest"'],
  ])
  expect(
    [...page.querySelectorAll("button")].some(
      (one) => one.textContent === "Edit sidebar.toml"
    )
  ).toBe(false)
})

test("a second choice before the look changes still reaches the writer (#5129)", () => {
  draw()
  expect(writes()).toEqual([])
  for (const [label, first, last] of [
    ["Card lines", "1", "2"],
    ["Layout", "Projects", "Inbox"],
    ["Your turn first", "Newest", "Oldest"],
  ] as const) {
    act(() => option(label, first).click())
    act(() => option(label, last).click())
  }
  expect(writes()).toEqual([
    ["sidebar.toml", "card", "1"],
    ["sidebar.toml", "card", "2"],
    ["sidebar.toml", "group", '"project"'],
    ["sidebar.toml", "group", '"none"'],
    ["sidebar.toml", "inbox.order", '"newest"'],
    ["sidebar.toml", "inbox.order", '"oldest"'],
  ])
})
