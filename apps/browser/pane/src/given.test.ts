import type { Engine, ProjectId } from "@banda/contract"
import { expect, test, vi } from "vitest"
import { give } from "./given"

vi.mock("@banda/ui/lib/files", () => ({
  dataUrl: (piece: Blob) => Promise.resolve(piece.size),
  base64Of: (size: number) => `${size} bytes`,
}))

test("a file goes to its tab a piece at a time, its last one marked, and none after it is stopped (#3618, #3678)", async () => {
  const stop = new AbortController()
  const put: unknown[] = []
  const engine = {
    commandAt: (_method: string, piece: Record<string, unknown>) => {
      put.push([piece.name, piece.at, piece.data, piece.last])
      if (piece.name === "b.mov") stop.abort()
      return Promise.resolve({})
    },
  } as unknown as Engine
  const half = 512 * 1024
  const file = (name: string, size: number) =>
    new File([new Uint8Array(size)], name)
  const project = "p1" as ProjectId

  const jobs = await give(engine, project, 1, [
    file("a.mov", half + 3),
    file("empty", 0),
  ])
  expect(new Set(jobs).size).toBe(2)
  expect(put.splice(0)).toEqual([
    ["a.mov", 0, `${half} bytes`, false],
    ["a.mov", half, "3 bytes", true],
    ["empty", 0, "0 bytes", true],
  ])

  const stopped = give(
    engine,
    project,
    1,
    [file("b.mov", 3 * half), file("c.mov", 1)],
    stop.signal
  )
  await expect(stopped).rejects.toThrow()
  expect(put).toEqual([["b.mov", 0, `${half} bytes`, false]])
})
