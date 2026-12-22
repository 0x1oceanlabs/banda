import { describe, expect, test } from "vitest"
import { fitting, widthFor } from "./sizing"

const STEPS = { steps: ["1/3", "1/2", "2/3", "1"], snap: 8, scale: 1000 }

describe("widthFor", () => {
  test("holds at a preset within snap pixels, else is as dragged", () => {
    expect(widthFor(0.505, STEPS)).toBe("1/2")
    expect(widthFor(0.42, STEPS)).toBe("0.42")
    expect(widthFor(0.4204, STEPS)).toBe("0.42")
    expect(widthFor(0.42, { ...STEPS, snap: 0 })).toBe("0.42")
    expect(widthFor(0.5, { ...STEPS, snap: 0 })).toBe("1/2")
    // Nor past the most, where what is beside it keeps its least.
    expect(widthFor(0.9, STEPS, 0.35, 0.7)).toBe("0.7")
    expect(fitting(STEPS.steps, 0.35, 0.7)).toEqual(["1/2", "2/3"])
  })

  test("never under the floor, nor over the whole", () => {
    expect(widthFor(0.1, STEPS, 0.25)).toBe("0.25")
    expect(widthFor(0.1, STEPS, 0.33)).toBe("1/3")
    expect(widthFor(1.4, STEPS)).toBe("1")
    expect(widthFor(0.34, STEPS, 0.4)).toBe("0.4")
  })
})
