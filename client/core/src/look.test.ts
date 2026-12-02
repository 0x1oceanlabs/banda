import { expect, test, vi } from "vitest"
import type { Look, ModuleFile } from "@banda/contract/look"
import { KeptLook } from "./look"

const FILE: ModuleFile<{ size: number }> = {
  name: "sample.toml",
  before: { size: 1 },
}
const lookWith = (files: Look["files"]) => ({ files }) as Look

test("there is no look until one is taken, and then it is the one read", () => {
  const kept = new KeptLook()
  expect(kept.get()).toBeNull()
  const look = lookWith({})
  kept.set(look)
  expect(kept.get()).toBe(look)
})

test("each reader is told once of a new look, and not of the one kept", () => {
  const kept = new KeptLook()
  const heard = vi.fn()
  const stop = kept.subscribe(heard)
  const look = lookWith({})
  kept.set(look)
  expect(heard).toHaveBeenCalledTimes(1)
  kept.set(look)
  expect(heard).toHaveBeenCalledTimes(1)
  stop()
  kept.set(lookWith({}))
  expect(heard).toHaveBeenCalledTimes(1)
})

test("a module's file is read as the look resolves it now, its own before", () => {
  const kept = new KeptLook()
  expect(kept.file(FILE)).toBe(FILE.before)
  kept.set(lookWith({}))
  expect(kept.file(FILE)).toBe(FILE.before)
  const size = { size: 2 }
  kept.set(lookWith({ [FILE.name]: size }))
  expect(kept.file(FILE)).toBe(size)
})
