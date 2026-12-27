import type { Look } from "@banda/contract/look"
import { expect, test, vi } from "vitest"
import { palette } from "./look"

vi.mock("react-native", () => ({ StyleSheet: { hairlineWidth: 1 } }))

const light = { "--background": "#fafafa", "--foreground": "#222222" }
const dark = { "--background": "#123456", "--foreground": "#fffeee" }
const machine = (mode: Look["mode"], schemes: object = { light, dark }) =>
  ({ mode, desk: { glass: false }, schemes }) as Look

test("the frame and Task follow a fixed machine scheme even on the opposite system", () => {
  expect(palette(machine("dark"), false)).toMatchObject({
    scheme: "dark",
    background: "#123456",
    foreground: "#fffeee",
  })
  expect(palette(machine("light"), true)).toMatchObject({
    scheme: "light",
    background: "#fafafa",
    foreground: "#222222",
  })
})

test("system follows this phone and a single scheme stays usable", () => {
  expect(palette(machine("system"), false).scheme).toBe("light")
  expect(palette(machine("system"), true).scheme).toBe("dark")
  expect(palette(machine("light", { dark }), false).scheme).toBe("dark")
  expect(palette(machine("dark", { light }), true).scheme).toBe("light")
})

test("unsupported CSS falls back in the chosen scheme", () => {
  const values = { ...dark, "--input": "var(--border)", "--raised": "#12345" }
  const fallback = palette(machine("dark"), false)
  expect(palette(machine("dark", { dark: values }), false)).toEqual(fallback)
})
