// @vitest-environment happy-dom
/**
 * What the Banda menu never chooses by itself (`Action.byHand`): "keys"
 * and Enter must not turn off the Person's own keys (#5863). Through the
 * menu as the Window draws it, with the Window's own action.
 */
import type { Engine } from "@banda/contract"
import type { WindowApi } from "@banda/ui/module"
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, test, vi } from "vitest"
import { ACTIONS } from "../window/actions"
import { BandaMenu } from "./BandaMenu"
import { ActionsInForce } from "../actions/in-force"
import { keySheet } from "../actions/source"
import { openingAt } from "./menu"

vi.mock("../boot", async (real) => {
  const at = await real<typeof import("../boot")>()
  return { ...at, device: { ...at.device, settings: { own: () => false } } }
})
Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const engine = {
  call: () => new Promise(() => {}),
} as unknown as Engine
const named = (id: string) => ACTIONS.find((action) => action.id === id)!
const reset = named("keys.reset")
const sheet = named("menu.keys")

let root: Root

beforeEach(() => localStorage.clear())
afterEach(async () => {
  await act(async () => root.unmount())
  document.body.replaceChildren()
})

/** The menu open `at` its root or its Actions, with `offered` in it. */
async function menu(at: "root" | "actions", offered = [reset, sheet]) {
  const chosen = vi.fn()
  const opening = openingAt(at === "actions" ? keySheet : undefined)
  root = createRoot(document.body.appendChild(document.createElement("div")))
  const offer = (actions: typeof offered) =>
    act(async () =>
      root.render(
        <ActionsInForce.Provider value={{ actions, binds: [] }}>
          <BandaMenu
            opening={opening}
            onClose={() => {}}
            onChoose={(row) =>
              row.kind === "found" &&
              row.row.run?.({ run: chosen } as unknown as WindowApi)
            }
            onAdded={() => {}}
            engine={engine}
            modules={[]}
            projects={[]}
          />
        </ActionsInForce.Provider>
      )
    )
  await offer(offered)
  const field = document.querySelector<HTMLInputElement>("[role=combobox]")!
  return {
    chosen,
    offer,
    type: (words: string) =>
      act(async () => {
        Object.getOwnPropertyDescriptor(
          HTMLInputElement.prototype,
          "value"
        )!.set!.call(field, words)
        field.dispatchEvent(new Event("input", { bubbles: true }))
      }),
    press: (key: string) =>
      act(async () => {
        field.dispatchEvent(
          new KeyboardEvent("keydown", { key, code: key, bubbles: true })
        )
      }),
    row: (title: string) =>
      [...document.querySelectorAll<HTMLElement>("[role=option]")].find((row) =>
        row.textContent.includes(title)
      )!,
    selected: () =>
      document.querySelector("[role=option][aria-selected=true]")?.textContent,
    says: (words: string) => document.body.textContent.includes(words),
  }
}

for (const at of ["root", "actions"] as const) {
  test(`from ${at}, its words and Enter leave the Person's keys; ↓ then Enter, and a click, do not`, async () => {
    const m = await menu(at)
    // "keys" alone finds their settings first, from the root.
    await m.type("own keys")
    expect(m.row(reset.title)).toBeDefined()
    expect(m.selected()).toBeUndefined()
    expect(m.says("Choose")).toBe(true)
    await m.press("Enter")
    await m.press("Tab")
    await m.press("Enter")
    expect(m.chosen).not.toHaveBeenCalled()

    // From no row, ↑ takes the last and ↓ the first.
    await m.press("ArrowUp")
    expect(m.selected()).toBe(
      [...document.querySelectorAll("[role=option]")].at(-1)?.textContent
    )
    await m.type("own keys")
    await m.press("ArrowDown")
    expect(m.selected()).toContain(reset.title)
    await m.press("Enter")
    expect(m.chosen).toHaveBeenLastCalledWith(reset.id)
    await m.type("keys.toml")
    await act(async () => m.row(reset.title).click())
    expect(m.chosen).toHaveBeenCalledTimes(2)
  })
}

test('from the root, "keys" and Enter open their settings', async () => {
  const m = await menu("root")
  await m.type("keys")
  await m.press("Enter")
  expect(m.chosen).toHaveBeenCalledExactlyOnceWith("settings.open", {
    link: "keys",
  })
})

test("the pointer passing over it chooses nothing, and what was chosen stays", async () => {
  const m = await menu("actions")
  const over = (title: string) =>
    act(async () => {
      m.row(title).dispatchEvent(new MouseEvent("mousemove", { bubbles: true }))
    })
  await m.type("key")
  await over(reset.title)
  await over(sheet.title)
  await over(reset.title)
  expect(m.selected()).toContain(sheet.title)
  await m.press("Enter")
  expect(m.chosen).toHaveBeenCalledExactlyOnceWith(sheet.id)
})

test("words typed after it was chosen forget the choice", async () => {
  const m = await menu("actions")
  await m.type("keys")
  await m.press("ArrowDown")
  await m.type("keys.")
  await m.press("Enter")
  expect(m.chosen).not.toHaveBeenCalled()
})

test("its row come where another was takes neither Enter nor the acts Tab listed there", async () => {
  const other = { ...sheet, id: "menu.other", title: "Keys of another" }
  const m = await menu("actions", [other, reset])
  await m.type("keys")
  expect(m.selected()).toContain(other.title)
  await m.press("Tab")
  expect(m.says("Add a key…")).toBe(true)
  // The list stays the other's, and is never this one's.
  await m.offer([reset])
  expect(m.says("Add a key…")).toBe(true)
  await m.press("Enter")
  expect(m.chosen).toHaveBeenCalledExactlyOnceWith(other.id)
  await m.press("Tab")
  expect(m.says("Add a key…")).toBe(false)
  await m.press("Enter")
  expect(m.chosen).toHaveBeenCalledOnce()
  // Nor does the list open by itself over the row chosen next.
  await m.press("ArrowDown")
  expect(m.selected()).toContain(reset.title)
  expect(m.says("Add a key…")).toBe(false)
})
