import { expect, test, vi } from "vitest"
import { mediaMint } from "./ThreadMedia"

test("a reply's path is asked for where its Task works, and one written whole also in the Project, where the Copy refuses it (#3349)", async () => {
  const there = vi.fn(async (path: string) =>
    path.includes("gone") ? null : `copy:${path}`
  )
  const inProject = vi.fn(async (path: string) => `project:${path}`)
  const mint = mediaMint(there, inProject)

  expect(await mint("./a%20dot.png")).toBe("copy:./a dot.png")
  expect(await mint("/w/dot.png")).toBe("copy:/w/dot.png")
  // One from the folder is the Copy's alone: the Project's file of that
  // name is another file.
  expect(await mint("gone.png")).toBeNull()
  expect(inProject).not.toHaveBeenCalled()
  expect(await mint("/w/gone.png")).toBe("project:/w/gone.png")
  expect(await mint("C:\\w\\gone.png")).toBe("project:C:\\w\\gone.png")

  // A Task in no Copy has no second place, and a session this device does
  // not read none at all.
  expect(await mediaMint(there, null)("/w/gone.png")).toBeNull()
  expect(await mediaMint(null, inProject)("/w/dot.png")).toBeNull()
})
