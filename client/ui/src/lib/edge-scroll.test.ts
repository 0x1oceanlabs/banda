import { describe, expect, test } from "vitest"
import { edgeSpeed, pushed } from "./edge-scroll"

describe("edgeSpeed", () => {
  test("from nothing at the edge's start to the fastest against it", () => {
    expect(edgeSpeed(0)).toBe(0)
    expect(edgeSpeed(96)).toBe(24)
    expect(edgeSpeed(200)).toBe(24)
    expect(edgeSpeed(48)).toBe(6)
  })
})

describe("pushed", () => {
  test("back near the start, on near the end, still between", () => {
    expect(pushed(100, 100, 1000)).toBe(-24)
    expect(pushed(500, 100, 1000)).toBe(0)
    expect(pushed(1100, 100, 1000)).toBe(24)
    expect(pushed(1052, 100, 1000)).toBe(6)
  })
})
