import { type Engine, PIECE, type ProjectId } from "@banda/contract"
import { expect, test, vi } from "vitest"
import { give } from "./given"

vi.mock("@banda/ui/lib/files", () => ({
  dataUrl: (piece: Blob) => Promise.resolve(piece.size),
  base64Of: (size: number) => `${size} bytes`,
}))

test("a file goes to its tab a piece at a time, its last one marked, and none after it is stopped; what came before a refusal or a stop goes back (#3618, #3678)", async () => {
  const stop = new AbortController()
  const put: unknown[] = []
  const taken: unknown[] = []
  const engine = {
    commandAt: (method: string, piece: Record<string, unknown>) => {
      if (method === "browser.take_files") {
        taken.push(piece.jobs)
        return Promise.resolve(0)
      }
      if (piece.name === "bad") return Promise.reject(new Error("refused"))
      put.push([piece.name, piece.at, piece.data, piece.last])
      if (piece.name === "b.mov") stop.abort()
      return Promise.resolve({})
    },
  } as unknown as Engine
  const file = (name: string, size: number) =>
    new File([new Uint8Array(size)], name)
  const project = "p1" as ProjectId

  const jobs = await give(engine, project, 1, [
    file("a.mov", PIECE + 3),
    file("empty", 0),
  ])
  expect(new Set(jobs).size).toBe(2)
  expect(put.splice(0)).toEqual([
    ["a.mov", 0, `${PIECE} bytes`, false],
    ["a.mov", PIECE, "3 bytes", true],
    ["empty", 0, "0 bytes", true],
  ])
  expect(taken).toEqual([])

  // One refused, what came before it goes back, and the refusal is said.
  const refused = give(engine, project, 1, [file("a.mov", 1), file("bad", 1)])
  await expect(refused).rejects.toThrow("refused")
  expect(put.splice(0)).toEqual([["a.mov", 0, "1 bytes", true]])
  expect(taken.splice(0)).toEqual([[expect.any(String), expect.any(String)]])

  const stopped = give(
    engine,
    project,
    1,
    [file("b.mov", 3 * PIECE), file("c.mov", 1)],
    stop.signal
  )
  await expect(stopped).rejects.toThrow()
  expect(put).toEqual([["b.mov", 0, `${PIECE} bytes`, false]])
  // The half given goes back too.
  expect(taken).toEqual([[expect.any(String)]])
})
