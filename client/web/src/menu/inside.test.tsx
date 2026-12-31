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
import { ADD_BRANCH, sourceBranch } from "./add"
import { BandaMenu } from "./BandaMenu"
import { type Opening, openingAt, openingOf } from "./menu"

const drawn = vi.hoisted(() => ({ lamps: 0, bulbs: 0 }))
const ran = vi.hoisted(() => vi.fn())
const shut = vi.hoisted(() => vi.fn())
const took = vi.hoisted(() => vi.fn(async () => "Bound"))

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
  {
    id: "bulbs.warm",
    title: "Warm",
    chosen: true,
    verb: "Use",
    run: () => ran("warm"),
    acts: [{ title: "Bind", takes: { asks: "Press a key", take: took } }],
  },
  { id: "bulbs.cold", title: "Cold", words: ["blue"], run: () => ran("cold") },
])
const lamps: Source = {
  ...saying("lamps", "Actions", [
    {
      id: "lamps.pick",
      title: "Lamp",
      aside: "Warm now",
      inside: bulbs,
      acts: [
        { title: "Brighten", run: () => ran("bright") },
        { title: "Dim it", here: async () => "Dimmed" },
      ],
    },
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

const waits = () => new Promise<unknown>(() => {})
const asked = vi.fn<(method: string) => Promise<unknown>>(waits)
const added = vi.fn(waits)
const engine = { call: asked, command: added } as unknown as Engine
let root: Root

beforeEach(() => {
  localStorage.clear()
  ran.mockClear()
  shut.mockClear()
  asked.mockReset().mockImplementation(waits)
  added.mockClear()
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
        onClose={shut}
        onChoose={(row) =>
          row.kind === "found" && row.row.run?.({} as WindowApi)
        }
        onAdded={() => {}}
        engine={engine}
        modules={[]}
        projects={[]}
      />
    )
  )
const field = () => document.querySelector<HTMLInputElement>("[role=combobox]")!
const press = (key: string, on = field()) =>
  act(async () => {
    on.dispatchEvent(
      new KeyboardEvent("keydown", { key, code: key, bubbles: true })
    )
  })
const type = (words: string, on = field()) =>
  act(async () => {
    Object.getOwnPropertyDescriptor(
      HTMLInputElement.prototype,
      "value"
    )!.set!.call(on, words)
    on.dispatchEvent(new Event("input", { bubbles: true }))
  })
const rows = () =>
  [...document.querySelectorAll("[role=option]")].map((row) => row.textContent)

test("its row is found among the Actions, leads inside, and ⌫ comes back", async () => {
  await show(openingAt())
  await type("lam")
  expect(rows()).toEqual(["LampWarm now"])
  await press("Enter")
  expect(rows()).toEqual(["Warm", "Cold"])
  expect(document.body.textContent).toContain("Bulbs")
  expect(document.body.textContent).toContain("Use")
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

test("→ looks inside from the end of the words, ← comes back; Esc clears the words, goes back, then lets the menu shut", async () => {
  await show(openingAt())
  await type("lam")
  field().setSelectionRange(0, 0)
  await press("ArrowRight")
  expect(rows()).toEqual(["LampWarm now"])
  field().setSelectionRange(3, 3)
  await press("ArrowRight")
  expect(rows()).toEqual(["Warm", "Cold"])
  await press("ArrowLeft")
  await type("lam")
  await press("ArrowRight")
  await type("co")
  await press("Escape")
  expect(field().value).toBe("")
  expect(rows()).toEqual(["Warm", "Cold"])
  expect(shut).not.toHaveBeenCalled()
  await press("Escape")
  await type("lam")
  expect(rows()).toEqual(["LampWarm now"])
  await press("Escape")
  expect(shut).not.toHaveBeenCalled()
  await press("Escape")
  expect(shut).toHaveBeenCalledOnce()
})

test("opened inside a source, Esc shuts it there; ⌫ still goes up", async () => {
  const path = [{ kind: "inside", id: "bulbs", source: bulbs } as const]
  await show({ ...openingAt(), path })
  await press("Escape")
  expect(shut).toHaveBeenCalledOnce()
})

test("Tab's list finds an act by its words, and Enter does it", async () => {
  await show(openingAt())
  await type("lam")
  await press("Tab")
  const find = document.querySelector<HTMLInputElement>(
    "[aria-label='Search actions']"
  )!
  expect(document.activeElement).toBe(find)
  await type("dim", find)
  const acts = document.querySelector("[aria-label=Actions]")!
  expect(acts.textContent).toBe("Dim it")
  await press("Enter", find)
  expect(document.activeElement).toBe(field())
  expect(document.querySelector("[role=status]")?.textContent).toBe("Dimmed")
})

test("the foot says and does what Enter does, in Tab's list too", async () => {
  await show(openingAt())
  await type("lam")
  await press("Tab")
  const find = document.querySelector<HTMLInputElement>(
    "[aria-label='Search actions']"
  )!
  await type("dim", find)
  const foot = () =>
    [...document.querySelectorAll("button")].find((one) =>
      one.textContent?.startsWith("Dim it")
    )
  await act(async () => foot()?.click())
  expect(document.querySelector("[role=status]")?.textContent).toBe("Dimmed")
  expect(foot()).toBeUndefined()
})

test("going back while an act waits for a key stops the wait", async () => {
  await show(openingAt())
  await type("lam")
  await press("Enter")
  await press("Tab")
  await press("Enter", document.activeElement as HTMLInputElement)
  expect(field().placeholder).toBe("Press a key")
  await act(async () =>
    document.querySelector<HTMLElement>("[aria-label^='Back from']")!.click()
  )
  expect(field().placeholder).toBe("Search or do anything")
  await press("k")
  expect(took).not.toHaveBeenCalled()
})

test("Tab with no row to act on opens nothing, and no list later", async () => {
  await show(openingAt())
  await type("zzz")
  await press("Tab")
  await type("lam")
  expect(document.querySelector("[aria-label='Search actions']")).toBeNull()
  expect(document.activeElement).toBe(field())
})

test("Esc while a folder is looked at takes it back: nothing is added and nothing asked", async () => {
  let say!: (foreign: unknown) => void
  asked.mockImplementation((method) =>
    method === "projects.foreign"
      ? new Promise((resolve) => (say = resolve))
      : waits()
  )
  const ways = sourceBranch("folder")
  await show({ ...openingAt(), path: [ADD_BRANCH, ways], words: "~/work" })
  await press("Enter")
  await press("Escape")
  await act(async () => say({ foreign: false, why: [] }))
  expect(added).not.toHaveBeenCalled()
  expect(field().value).toBe("~/")
})

test("`banda menu` opens it alone by the route it says; any, by `find.`", async () => {
  await show(openingOf("lamps", [], [lamps]))
  expect(rows()).toEqual(["LampWarm now"])
  // Over a menu that is open already, as an Agent's `banda menu` may be.
  await show(openingAt())
  await show({
    ...openingAt(),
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
  await show(openingAt())
  expect(drawn).toEqual({ lamps: 1, bulbs: 0 })
})
