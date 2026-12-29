import { TerminalIcon } from "lucide-react"
import { renderToStaticMarkup } from "react-dom/server"
import { expect, test } from "vitest"
import { PaneHeader, TileHeader, useNamedByTab } from "./pane-header"

const drawn = (form?: "lead" | "tab") =>
  renderToStaticMarkup(
    <TileHeader value={form ? { form } : {}}>
      <PaneHeader title="bash" icon={TerminalIcon} onClose={() => {}}>
        <h2>bash</h2>
      </PaneHeader>
    </TileHeader>
  )

test("a tile's own header has its icon, a line under it and its close", () => {
  const html = drawn()
  expect(html).toContain('aria-label="Close bash"')
  expect(html).toContain("<svg")
  expect(html).toContain("border-b ")
  expect(html).not.toContain("data-form=")
})

test("what stands first in a header, as the way back to the list, is before the Pane's sign (#5770)", () => {
  const html = renderToStaticMarkup(
    <TileHeader value={{ form: "lead", start: <i>back</i> }}>
      <PaneHeader title="bash" icon={TerminalIcon} onClose={() => {}}>
        <h2>bash</h2>
      </PaneHeader>
    </TileHeader>
  )
  expect(html.indexOf("back")).toBeLessThan(html.indexOf("lucide-terminal"))
})

test("in a card the header has no close and no line under it: its Agent's head keeps its icon, a tab's quiet line has none", () => {
  const lead = drawn("lead")
  expect(lead).toContain('data-form="lead"')
  expect(lead).not.toContain("Close bash")
  expect(lead).toContain("border-b-0")
  expect(lead).toContain("lucide-terminal")
  const tab = drawn("tab")
  expect(tab).toContain('data-form="tab"')
  expect(tab).not.toContain("Close bash")
  expect(tab).not.toContain("lucide-terminal")
})

test("a Pane that draws its own header leaves its name out under its tab, and says it anywhere else", () => {
  function Name() {
    return useNamedByTab() ? null : <h2>Usage</h2>
  }
  const named = (form?: "lead" | "tab") =>
    renderToStaticMarkup(
      <TileHeader value={form ? { form } : {}}>
        <Name />
      </TileHeader>
    )
  expect(named()).toContain("<h2>Usage</h2>")
  expect(named("lead")).toContain("<h2>Usage</h2>")
  expect(named("tab")).not.toContain("<h2>")
})
