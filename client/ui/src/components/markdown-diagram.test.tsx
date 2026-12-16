// @vitest-environment happy-dom
import { act } from "react"
import { createRoot } from "react-dom/client"
import { afterEach, beforeEach, expect, test, vi } from "vitest"
import type { ProjectId } from "@banda/contract"
import { controls } from "./markdown"
import {
  DIAGRAM_MOST,
  familyOf,
  grounded,
  sized,
  MarkdownDiagram,
  MarkdownDiagrams,
  type ShowDiagram,
  showDiagram,
} from "./markdown-diagram"

const flags = globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }
let root: ReturnType<typeof createRoot> | undefined
beforeEach(() => {
  flags.IS_REACT_ACT_ENVIRONMENT = true
})
afterEach(() => {
  act(() => root?.unmount())
  document.body.replaceChildren()
})

async function drawn(source: string, show: ShowDiagram | null) {
  const host = document.body.appendChild(document.createElement("div"))
  root = createRoot(host)
  await act(async () => {
    root!.render(
      <MarkdownDiagrams show={show}>
        <MarkdownDiagram source={source}>
          <svg />
        </MarkdownDiagram>
      </MarkdownDiagrams>
    )
  })
  return host
}

const button = (host: HTMLElement, name: string) =>
  host.querySelector<HTMLButtonElement>(`[aria-label="${name}"]`)

test("Streamdown draws none of its own controls: a diagram opens no fullscreen of its own (#3636)", () => {
  expect(controls).toEqual({ table: false, mermaid: false })
})

test("a diagram's buttons above it open it larger by its source, in Quick Look or as a Pane, and Copy it (#3636)", async () => {
  const show = vi.fn()
  const host = await drawn("graph TD; A-->B", show)
  act(() => button(host, "Quick Look")!.click())
  act(() => button(host, "Open as Pane")!.click())
  expect(show.mock.calls).toEqual([
    ["graph TD; A-->B", undefined],
    ["graph TD; A-->B", true],
  ])
  expect(button(host, "Copy diagram")).not.toBeNull()
})

test("with no host, or past Mermaid's bound, a diagram offers Copy alone", async () => {
  const none = await drawn("graph TD; A-->B", null)
  expect(button(none, "Quick Look")).toBeNull()
  expect(button(none, "Open as Pane")).toBeNull()
  expect(button(none, "Copy diagram")).not.toBeNull()
  act(() => root?.unmount())

  const long = await drawn("x".repeat(DIAGRAM_MOST + 1), vi.fn())
  expect(button(long, "Quick Look")).toBeNull()
  expect(button(long, "Copy diagram")).not.toBeNull()
})

test("a host asks show.diagram@1: in Quick Look, over the whole window from a chat (#3671), or kept as a Pane", () => {
  const run = vi.fn()
  const show = showDiagram(run, "r1" as ProjectId)
  show("graph TD; A-->B")
  show("graph TD; A-->B", true)
  showDiagram(run, "r1" as ProjectId, true)("graph TD; A-->B")
  expect(run.mock.calls).toEqual([
    [
      "show.diagram@1",
      { source: "graph TD; A-->B", project: "r1", peek: true, whole: false },
    ],
    ["show.diagram@1", { source: "graph TD; A-->B", project: "r1" }],
    [
      "show.diagram@1",
      { source: "graph TD; A-->B", project: "r1", peek: true, whole: true },
    ],
  ])
})

test("a diagram's picture is laid on the look's ground, its own style kept", () => {
  expect(
    grounded('<svg id="d" style="max-width: 80px;"><g/></svg>', "#fafafa")
  ).toBe(
    '<svg id="d" style="background-color: #fafafa; max-width: 80px;"><g/></svg>'
  )
  expect(grounded('<svg id="d"><g style="x"/></svg>', "#000")).toBe(
    '<svg style="background-color: #000" id="d"><g style="x"/></svg>'
  )
})

test("a diagram's picture carries the faces of its font, which a picture cannot load", () => {
  expect(
    grounded('<svg id="d" style="x"><g/></svg>', "#fff", "@font-face{}")
  ).toBe(
    '<svg id="d" style="background-color: #fff; x"><style>@font-face{}</style><g/></svg>'
  )
  expect(familyOf('"Inter Variable", ui-sans-serif, sans-serif')).toBe(
    "Inter Variable"
  )
  expect(familyOf("system-ui")).toBe("system-ui")
})

test("a diagram's picture has the size of its drawing, with air round it, so a large one is not drawn small", () => {
  expect(
    sized(
      '<svg id="d" width="100%" style="max-width: 900.5px;" viewBox="-8 0 900.5 70" role="img"><g stroke-width="1"/></svg>'
    )
  ).toBe(
    '<svg id="d" style="" width="948.5" height="118" viewBox="-32 -24 948.5 118" role="img"><g stroke-width="1"/></svg>'
  )
  // One with no box of its own stays as it is.
  expect(sized('<svg id="d"><g/></svg>')).toBe('<svg id="d"><g/></svg>')
})
