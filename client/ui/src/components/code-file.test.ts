import { VirtualizedFile, VirtualizedFileDiff } from "@pierre/diffs"
import { expect, test, vi } from "vitest"

/** Where a render is stopped once it chose the layout it draws on. */
const DRAWS = new Error("draws")

/** The sequence of #2666, at the render that threw: `a` was drawn with
 * its colours; the view was given `b`, and its layout was prepared for
 * `a` while `b`'s colours were in a worker; then a render comes before
 * the layout's next pass. `next` is what its renderer draws now: still
 * `a`, or `b` once its colours came. Returns whether that render
 * prepares the layout again, as it must when it would draw `b`. */
function file(next: "a" | "b"): boolean {
  const [a, b] = [
    { name: "util.ts", contents: "one", cacheKey: "a" },
    { name: "util.ts", contents: "two", cacheKey: "b" },
  ]
  const view = Object.create(VirtualizedFile.prototype)
  const prepared = vi.fn(() => {
    throw DRAWS
  })
  Object.assign(view, {
    getInputFile: () => b,
    getWorkingFile: () => undefined,
    pendingRender: { workingFile: b, file: a },
    fileRenderer: { getFileForNextRender: () => (next === "a" ? a : b) },
    syncLineAnnotations: () => false,
    updatePendingRender: prepared,
    getOrCreateFileContainerNode: () => {
      throw DRAWS
    },
  })
  expect(() => view.render({ file: b })).toThrow(DRAWS)
  return prepared.mock.calls.length > 0
}

/** The same of a diff's view. */
function diff(next: "a" | "b"): boolean {
  const [a, b] = [{ cacheKey: "a" }, { cacheKey: "b" }]
  const view = Object.create(VirtualizedFileDiff.prototype)
  const prepared = vi.fn(() => {
    throw DRAWS
  })
  Object.assign(view, {
    getInputDiff: () => b,
    getWorkingDiff: () => undefined,
    getOrCreateFileContainer: () => ({}),
    pendingRender: { workingDiff: b, diff: a },
    hunksRenderer: { getDiffForNextRender: () => (next === "a" ? a : b) },
    syncLineAnnotations: () => false,
    updatePendingRender: prepared,
    isSetup: false,
    computeApproximateSize: () => {
      throw DRAWS
    },
  })
  expect(() => view.render({ fileDiff: b })).toThrow(DRAWS)
  return prepared.mock.calls.length > 0
}

// Patched (client/ui/patches/@pierre__diffs@1.6.2.patch): the layout
// prepared for the file drawn before holds only while that is still the
// file the view would draw; once the new one's colours came, it is
// prepared again, or the view throws "rendered a different file than its
// prepared layout" and draws no line.
test("a virtualised file prepares its layout again once the file it would draw changed (#2666)", () => {
  expect(file("a")).toBe(false)
  expect(file("b")).toBe(true)
})

test("so does a virtualised diff (#2666)", () => {
  expect(diff("a")).toBe(false)
  expect(diff("b")).toBe(true)
})
