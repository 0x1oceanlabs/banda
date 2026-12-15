import type { ProjectId } from "@banda/contract"
import { DIAGRAM_MOST } from "@banda/ui/components/markdown-diagram"
import type { WindowApi } from "@banda/ui/module"
import { expect, test, vi } from "vitest"
import { showDiagram } from "./DiagramPane"

const R1 = "r1" as ProjectId

function windowOf() {
  const [open, peek] = [vi.fn(), vi.fn()]
  return { window: { open, peek } as unknown as WindowApi, open, peek }
}

test("show.diagram@1 is answered by a diagram's Pane: in Quick Look when it peeks, else kept beside (#3636)", () => {
  expect(showDiagram.answers).toBe("show.diagram@1")
  const looked = windowOf()
  showDiagram.run(looked.window, {
    source: "graph TD; A-->B",
    project: R1,
    peek: true,
  })
  expect(looked.open).not.toHaveBeenCalled()
  expect(looked.peek).toHaveBeenCalledWith(
    expect.objectContaining({
      kind: "agents.diagram",
      args: { source: "graph TD; A-->B" },
    }),
    R1,
    { whole: false }
  )

  const kept = windowOf()
  showDiagram.run(kept.window, { source: "graph TD; A-->B", project: R1 })
  expect(kept.peek).not.toHaveBeenCalled()
  expect(kept.open).toHaveBeenCalledWith(
    expect.objectContaining({ kind: "agents.diagram" }),
    R1,
    { again: false }
  )
})

test("a diagram with no source, or past Mermaid's bound, opens nothing", () => {
  const none = windowOf()
  showDiagram.run(none.window, { project: R1, peek: true })
  showDiagram.run(none.window, {
    source: "x".repeat(DIAGRAM_MOST + 1),
    peek: true,
  })
  expect(none.peek).not.toHaveBeenCalled()
  expect(none.open).not.toHaveBeenCalled()
})
