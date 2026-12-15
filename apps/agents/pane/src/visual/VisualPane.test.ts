import { readFileSync } from "node:fs"
import { join } from "node:path"
import type { ProjectId } from "@banda/contract"
import type { VisualId } from "@banda/contract/agents"
import type { WindowApi } from "@banda/ui/module"
import { expect, test, vi } from "vitest"
import { showVisual, visualOpener } from "./VisualPane"

const R1 = "r1" as ProjectId

function windowOf() {
  const [open, peek] = [vi.fn(), vi.fn()]
  return { window: { open, peek } as unknown as WindowApi, open, peek }
}

test("a Visual is looked at in its own Pane, in Quick Look, and kept beside only when asked (#3636)", () => {
  const looked = windowOf()
  showVisual.run(looked.window, {
    visual: "v1",
    title: "Chart",
    height: 300,
    project: R1,
  })
  expect(looked.open).not.toHaveBeenCalled()
  expect(looked.peek).toHaveBeenCalledWith(
    expect.objectContaining({
      kind: "agents.visual",
      args: { visual: "v1", title: "Chart", height: 300, heights: [] },
    }),
    R1,
    { whole: false }
  )

  const kept = windowOf()
  showVisual.run(kept.window, { visual: "v1", title: "Chart", keep: true })
  expect(kept.peek).not.toHaveBeenCalled()
  expect(kept.open).toHaveBeenCalled()

  const none = windowOf()
  showVisual.run(none.window, { title: "Chart" })
  expect(none.peek).not.toHaveBeenCalled()
})

test("the Thread looks at a Visual through agents.visual.show, as an Agent would, and keeps it in its Group", () => {
  const [open, run] = [vi.fn(), vi.fn()]
  const visual = {
    visual: "v1" as VisualId,
    title: "Chart",
    height: 300,
    heights: [{ width: 600, height: 280 }],
  }
  const opens = visualOpener(open, run, R1)
  opens(visual)
  expect(run).toHaveBeenCalledWith("agents.visual.show", {
    visual: "v1",
    title: "Chart",
    height: 300,
    project: R1,
    whole: true,
  })
  expect(open).not.toHaveBeenCalled()
  opens(visual, true)
  expect(open).toHaveBeenCalledWith(
    expect.objectContaining({ kind: "agents.visual", args: visual }),
    "group"
  )
})

test("a Visual opens no Dialog of its own: larger, it is its Pane (#3636)", () => {
  for (const file of ["Visual.tsx", "VisualPane.tsx"])
    expect(readFileSync(join(__dirname, file), "utf8")).not.toMatch(
      /components\/dialog/
    )
})
