import type { ProjectId } from "@banda/contract"
import type { WindowApi } from "@banda/ui/module"
import { expect, test, vi } from "vitest"
import { showImage } from "./ImagePane"
import { lookThrough } from "./look"

const R1 = "r1" as ProjectId

function windowOf() {
  const [open, peek] = [vi.fn(), vi.fn()]
  return { window: { open, peek } as unknown as WindowApi, open, peek }
}

test("an image of a Thread is looked at in Quick Look, and kept as a Pane only when asked (ADR 0193, decision 1)", () => {
  const looked = windowOf()
  showImage.run(looked.window, {
    image: "i1",
    name: "shot.png",
    mime: "image/png",
    project: R1,
  })
  expect(looked.open).not.toHaveBeenCalled()
  expect(looked.peek).toHaveBeenCalledWith(
    expect.objectContaining({
      kind: "agents.image",
      args: { image: "i1", name: "shot.png", mime: "image/png" },
    }),
    R1,
    { whole: false }
  )

  const kept = windowOf()
  showImage.run(kept.window, {
    image: "i2",
    name: "pasted",
    mime: "image/png",
    project: R1,
    keep: true,
  })
  expect(kept.peek).not.toHaveBeenCalled()
  expect(kept.open).toHaveBeenCalledWith(
    expect.objectContaining({
      kind: "agents.image",
      args: { image: "i2", name: "pasted", mime: "image/png" },
    }),
    R1,
    { again: false }
  )
})

test("an image with no id, name or kind opens nothing", () => {
  const none = windowOf()
  showImage.run(none.window, { name: "a.png" })
  showImage.run(none.window, { image: "i1" })
  showImage.run(none.window, { image: "i1", name: "a.png" })
  expect(none.peek).not.toHaveBeenCalled()
  expect(none.open).not.toHaveBeenCalled()
})

test("a Thread looks at its images through the action, as an Agent or the CLI would (ADR 0193; window rule 3)", () => {
  const run = vi.fn()
  lookThrough(run, R1)!({ image: "i1", name: "a.png", mime: "image/png" })
  expect(run.mock.calls).toEqual([
    [
      "agents.image.show",
      {
        image: "i1",
        name: "a.png",
        mime: "image/png",
        project: R1,
        whole: true,
      },
    ],
  ])
  expect(lookThrough(undefined, R1)).toBeNull()
})
