// @vitest-environment happy-dom
import type { Look } from "@banda/contract/look"
import { DEFAULT_SIDEBAR, type Sidebar } from "@banda/contract/sidebar"
import { takeLook } from "@banda/ui/lib/look"
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, test, vi } from "vitest"
import { device } from "../../boot"
import { onThisDevice } from "../../settings/write"
import { ViewRows } from "./ViewMenu"

vi.mock("../../boot", () => ({
  device: {
    has: () => true,
    sidebar: { edit: vi.fn() },
  },
}))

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
  vi.mocked(device.sidebar.edit).mockClear()
})

/** The menu's rows for `sidebar`, as the look has it, in force too. */
function draw(sidebar: Sidebar = DEFAULT_SIDEBAR, next = false) {
  takeLook({ sidebar } as Look)
  root = createRoot(page)
  act(() => root?.render(<ViewRows sidebar={sidebar} next={next} />))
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

test("the view menu picks how the list is grouped, a card's lines and Your turn's order, each as sidebar.toml has it (ADR 0098, decisions 3, 7 and 9)", () => {
  draw({ ...DEFAULT_SIDEBAR, group: "project", card: 2, bySection: false })
  expect(
    [...page.querySelectorAll("[role=radiogroup]")].map((one) => [
      one.getAttribute("aria-label"),
      [...one.querySelectorAll("[role=radio]")].map((it) => it.textContent),
    ])
  ).toEqual([
    ["Group by", ["None", "Project"]],
    ["Card lines", ["3", "2", "1"]],
    ["Your turn first", ["Oldest", "Newest"]],
  ])
  expect(picked("Group by")).toEqual(["Project"])
  expect(picked("Card lines")).toEqual(["2"])
  expect(picked("Your turn first")).toEqual(["Oldest"])

  act(() => option("Group by", "None").click())
  act(() => option("Card lines", "1").click())
  act(() => option("Your turn first", "Newest").click())
  // The one picked already writes nothing.
  act(() => option("Your turn first", "Oldest").click())
  expect(writes()).toEqual([
    ["sidebar.toml", "group", '"none"'],
    ["sidebar.toml", "card", "1"],
    ["sidebar.toml", "inbox.order", '"newest"'],
  ])
})

test("the old window's 3 is by section: it shows either so, and writes the default back, which the new window draws by place (#4241)", () => {
  draw(DEFAULT_SIDEBAR)
  expect(picked("Card lines")).toEqual(["3"])
  act(() => root?.unmount())
  draw({ ...DEFAULT_SIDEBAR, card: 3, bySection: false })
  expect(picked("Card lines")).toEqual(["3"])
  act(() => root?.unmount())
  draw({ ...DEFAULT_SIDEBAR, card: 1, bySection: false })
  act(() => option("Card lines", "3").click())
  expect(writes()).toEqual([["sidebar.toml", "card", '"section"']])
})

test("the new window's menu has what its list reads: Your turn's order, the Tasks an Arc leads and a card's lines by section, 1 or 2, three standing as two, and no file (Roma, 2026-12-18; #4241)", () => {
  draw({ ...DEFAULT_SIDEBAR, card: 3, bySection: false }, true)
  expect(
    [...page.querySelectorAll("[role=radiogroup], [role=switch]")].map((one) =>
      one.getAttribute("aria-label")
    )
  ).toEqual([
    "Your turn first",
    "Show Arc's Tasks in the sidebar",
    "Card lines",
  ])
  expect(
    [
      ...page.querySelectorAll(
        '[role=radiogroup][aria-label="Card lines"] [role=radio]'
      ),
    ].map((one) => one.textContent)
  ).toEqual(["By section", "1", "2"])
  expect(picked("Card lines")).toEqual(["2"])
  act(() => option("Card lines", "By section").click())
  act(() => switchOf("Show Arc's Tasks in the sidebar").click())
  act(() => option("Your turn first", "Newest").click())
  expect(writes()).toEqual([
    ["sidebar.toml", "card", '"section"'],
    ["sidebar.toml", "arcs.tasks", "false"],
    ["sidebar.toml", "inbox.order", '"newest"'],
  ])
  expect(
    [...page.querySelectorAll("button")].some(
      (one) => one.textContent === "Edit sidebar.toml"
    )
  ).toBe(false)
})

test("its switches show the Inbox's parts as they are, and a click writes the other way", () => {
  draw({
    ...DEFAULT_SIDEBAR,
    inbox: { order: "oldest", open: true, working: false },
  })
  const labels = ["Open in the inbox", "Working shelf in the inbox"]
  expect(
    labels.map((label) => switchOf(label).getAttribute("aria-checked"))
  ).toEqual(["true", "false"])
  for (const label of labels) act(() => switchOf(label).click())
  expect(writes()).toEqual([
    ["sidebar.toml", "inbox.open", "false"],
    ["sidebar.toml", "inbox.working", "true"],
  ])
})

test("Edit sidebar.toml opens the file", () => {
  draw()
  const edit = [...page.querySelectorAll("button")].find(
    (one) => one.textContent === "Edit sidebar.toml"
  )
  act(() => edit?.click())
  expect(device.sidebar.edit).toHaveBeenCalledOnce()
})
