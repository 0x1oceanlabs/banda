import { describe, expect, it } from "vitest"
import { arranged, spotAt, type ZoneBox } from "./zones"

const bar = { top: 0, bottom: 36 }
const zones: ZoneBox[] = [
  { zone: "left", left: 40, right: 100, middles: [], ...bar },
  { zone: "center", left: 500, right: 560, middles: [530], ...bar },
  { zone: "right", left: 800, right: 1000, middles: [820, 900], ...bar },
  {
    zone: "off",
    left: 320,
    right: 740,
    top: 42,
    bottom: 110,
    middles: [350],
  },
]

describe("where a widget carried in Edit bar would stand", () => {
  it("is the nearest part, before the first whose middle is past the pointer", () => {
    expect(spotAt(zones, 10, 18)).toEqual({ zone: "left", at: 0 })
    expect(spotAt(zones, 520, 18)).toEqual({ zone: "center", at: 0 })
    expect(spotAt(zones, 700, 18)).toEqual({ zone: "right", at: 0 })
    expect(spotAt(zones, 850, 18)).toEqual({ zone: "right", at: 1 })
    expect(spotAt(zones, 2000, 18)).toEqual({ zone: "right", at: 2 })
  })

  it("is the tray only once the pointer is as low as it, and there it goes last", () => {
    expect(spotAt(zones, 530, 37)).toEqual({ zone: "center", at: 0 })
    expect(spotAt(zones, 901, 80)).toEqual({ zone: "right", at: 2 })
    expect(spotAt(zones, 330, 80)).toEqual({ zone: "off", at: 1 })
  })

  it("is nowhere away from them all, and with no zone", () => {
    expect(spotAt(zones, 530, 500)).toBeUndefined()
    expect(spotAt(zones, 900, 100)).toBeUndefined()
    expect(spotAt([], 1, 1)).toBeUndefined()
  })
})

describe("what a widget let go leaves", () => {
  const layout = {
    left: [],
    center: ["sidebar.counts"],
    right: ["harnesses.limits", "clock.now"],
  }

  it("is in no list once it is in the tray", () => {
    expect(arranged(layout, "clock.now", { zone: "off", at: 0 })).toEqual({
      ...layout,
      right: ["harnesses.limits"],
    })
  })

  it("is in its part, from another or from the tray", () => {
    expect(arranged(layout, "clock.now", { zone: "left", at: 0 })).toEqual({
      ...layout,
      left: ["clock.now"],
      right: ["harnesses.limits"],
    })
    expect(
      arranged(layout, "terminal.ports", { zone: "right", at: 1 }).right
    ).toEqual(["harnesses.limits", "terminal.ports", "clock.now"])
  })
})
