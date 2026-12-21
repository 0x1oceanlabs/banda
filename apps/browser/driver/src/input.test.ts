import { expect, test } from "vitest"
import { editing } from "./input"

test("the Person's edit chord takes its command, as a macOS machine needs; another chord takes none (#2023)", () => {
  const down = (code: string, mods: number) =>
    editing({ what: "down", code, mods })
  expect(down("KeyA", 2)).toBe("selectAll")
  expect(down("KeyC", 2)).toBe("copy")
  expect(down("KeyX", 2)).toBe("cut")
  expect(down("KeyZ", 2)).toBe("undo")
  expect(down("KeyZ", 2 | 8)).toBe("redo")
  expect(editing({ what: "up", code: "KeyA", mods: 2 })).toBe(undefined)
  for (const [code, mods] of [
    ["KeyA", 2 | 1],
    ["KeyA", 2 | 8],
    ["KeyA", 4],
    ["KeyV", 2],
    ["KeyF", 2],
    ["KeyZ", 2 | 1],
  ] as const)
    expect(down(code, mods)).toBe(undefined)
})
