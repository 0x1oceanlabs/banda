// @vitest-environment happy-dom
/**
 * A module the menu was not written for, through the menu as the Window
 * draws it (ADR 0022, decision 4): its rows among the Actions, found by
 * their words; the source one leads to, gone into and come back from; and
 * nothing drawn of it while the menu is shut.
 */
import type { Engine } from "@banda/contract"
import type { FindProps, MenuRow, Source, WindowApi } from "@banda/ui/module"
import { act, useLayoutEffect } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, test, vi } from "vitest"
import { BandaMenu } from "./BandaMenu"
import { type Opening, openingAt, openingOf } from "./menu"

const drawn = vi.hoisted(() => ({ lamps: 0, bulbs: 0 }))
const ran = vi.hoisted(() => vi.fn())

/** A source that says `rows`, whatever is typed, and counts its drawings. */
const saying = (
  id: keyof typeof drawn,
  label: string,
  rows: readonly MenuRow[]
): Source => ({
  id,
  label,
  sift: 3,
  Find: function Find({ found }: FindProps) {
    useLayoutEffect(() => {
      drawn[id]++
      found(rows)
    }, [found])
    return null
  },
})
const bulbs = saying("bulbs", "Bulbs", [
  { id: "bulbs.warm", title: "Warm", chosen: true, run: () => ran("warm") },
  { id: "bulbs.cold", title: "Cold", words: ["blue"], run: () => ran("cold") },
])
const lamps: Source = {
  ...saying("lamps", "Actions", [
    { id: "lamps.pick", title: "Lamp", aside: "Warm now", inside: bulbs },
  ]),
  route: (route) => (route === "lamps" ? lamps : undefined),
}

vi.mock("../registry", async (real) => ({
  ...(await real<typeof import("../registry")>()),
  get sources() {
    return [{ source: lamps, module: { id: "lamps" } }]
  },
}))
Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const engine = { call: () => new Promise(() => {}) } as unknown as Engine
let root: Root

beforeEach(() => {
  localStorage.clear()
  ran.mockClear()
  Object.assign(drawn, { lamps: 0, bulbs: 0 })
  root = createRoot(document.body.appendChild(document.createElement("div")))
})
afterEach(async () => {
  await act(async () => root.unmount())
  document.body.replaceChildren()
})

const show = (opening: Opening | null) =>
  act(async () =>
    root.render(
      <BandaMenu
        opening={opening}
        onClose={() => {}}
        onChoose={(row) =>
          row.kind === "found" && row.row.run?.({} as WindowApi)
        }
        onAdded={() => {}}
        engine={engine}
        modules={[]}
        projects={[]}
        actions={[]}
        binds={[]}
      />
    )
  )
const field = () => document.querySelector<HTMLInputElement>("[role=combobox]")!
const press = (key: string) =>
  act(async () => {
    field().dispatchEvent(
      new KeyboardEvent("keydown", { key, code: key, bubbles: true })
    )
  })
const type = (words: string) =>
  act(async () => {
    Object.getOwnPropertyDescriptor(
      HTMLInputElement.prototype,
      "value"
    )!.set!.call(field(), words)
    field().dispatchEvent(new Event("input", { bubbles: true }))
  })
const rows = () =>
  [...document.querySelectorAll("[role=option]")].map((row) => row.textContent)

test("its row is found among the Actions, leads inside, and ⌫ comes back", async () => {
  await show(openingAt("root"))
  await type("lam")
  expect(rows()).toEqual(["LampWarm now"])
  await press("Enter")
  expect(rows()).toEqual(["Warm", "Cold"])
  expect(document.body.textContent).toContain("Bulbs")
  // Found by a word it does not show.
  await type("blue")
  expect(rows()).toEqual(["Cold"])
  await press("Enter")
  expect(ran).toHaveBeenCalledExactlyOnceWith("cold")
  await type("")
  await press("Backspace")
  await type("lam")
  expect(rows()).toEqual(["LampWarm now"])
})

test("`banda menu` opens it alone by the route it says; any, by `find.`", async () => {
  await show(openingOf("lamps", [], [lamps]))
  expect(rows()).toEqual(["LampWarm now"])
  // Over a menu that is open already, as an Agent's `banda menu` may be.
  await show(openingAt("root"))
  await show({
    ...openingAt("root"),
    path: [{ kind: "inside", id: "bulbs", source: bulbs }],
  })
  expect(rows()).toEqual(["Warm", "Cold"])
  const waits = { ...lamps, route: undefined }
  expect(openingOf("lamps", [], [waits])).toMatchObject({ words: "lamps" })
  expect(openingOf("find.lamps", [], [waits]).path).toHaveLength(1)
})

test("it is drawn only while the menu is open, and what it leads to only inside it", async () => {
  await show(null)
  expect(drawn).toEqual({ lamps: 0, bulbs: 0 })
  await show(openingAt("root"))
  expect(drawn).toEqual({ lamps: 1, bulbs: 0 })
})
