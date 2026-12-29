import { describe, expect, it } from "vitest"
import { dragged, kept, MAX, MIN, WIDTH, widest } from "./width"

describe("the sidebar's width", () => {
  it("goes as far as the hand, to the pixel, and no width holds it (#5717)", () => {
    expect(dragged(20.1, MAX)).toBe(20.125)
    expect(dragged(16.3, MAX)).toBe(16.3125)
    expect(dragged(15.7, MAX)).toBe(15.6875)
    // Where three set widths held it once: 220, 284 and 340 px.
    expect([13.8, 17.7, 21.2].map((rem) => dragged(rem, MAX))).toEqual([
      13.8125, 17.6875, 21.1875,
    ])
  })

  it("stays between 13rem and the widest the window has room for", () => {
    expect(dragged(4, MAX)).toBe(MIN)
    expect(dragged(40, MAX)).toBe(MAX)
    expect(dragged(30, 24)).toBe(24)
  })

  it("leaves a column and its gaps beside it", () => {
    // 90rem wide, columns of 30rem: up to 32rem.
    expect(widest(90, 30)).toBe(MAX)
    // 55rem wide: 24rem, so the window is not narrow yet.
    expect(widest(55, 30)).toBe(24)
    // Narrower than that, 13rem at least.
    expect(widest(40, 30)).toBe(MIN)
  })

  it("takes what was kept, within its bounds", () => {
    expect(kept(20)).toBe(20)
    expect(kept(100)).toBe(MAX)
    expect(kept(2)).toBe(MIN)
    expect(kept(Number.NaN)).toBe(WIDTH)
    expect(kept(0)).toBe(WIDTH)
  })
})
