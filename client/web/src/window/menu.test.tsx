// @vitest-environment happy-dom
/** A Pane's own action chosen in the Banda menu: where it runs, and when
 * (#865). */
import { useScope } from "@banda/ui/hooks/use-scope"
import type { KeptHosts } from "@banda/core"
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, expect, test, vi } from "vitest"
import type { Shell } from "./actions"
import { useChosen, useMenuOpening } from "./menu"

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

let root: Root
afterEach(async () => {
  await act(async () => root.unmount())
  document.body.replaceChildren()
})

const FIND = "agents.task.find"

/** A Task's Pane, the menu, and its one row, which runs `id`. */
async function opened(id: string, focused = true) {
  const found: string[] = []
  const run = vi.fn()
  const parts = { run } as unknown as Shell
  let opening!: ReturnType<typeof useMenuOpening>
  let chosen!: ReturnType<typeof useChosen>
  function Window() {
    const settings = vi.fn()
    opening = useMenuOpening({} as KeptHosts, [], settings)
    chosen = useChosen(
      parts,
      { get: () => ({}) } as never,
      opening,
      [],
      vi.fn()
    )
    const scope = useScope("task", {
      // Whether the menu still shows as it runs, when it would take the
      // focus back from the field that opens.
      [FIND]: () => {
        found.push(opening.menu ? "over" : "shut")
        return true
      },
    })
    return (
      <>
        <div ref={scope}>
          <input aria-label="task" />
        </div>
        <input aria-label="elsewhere" />
      </>
    )
  }
  root = createRoot(document.body.appendChild(document.createElement("div")))
  await act(async () => root.render(<Window />))
  const name = focused ? "task" : "elsewhere"
  document.querySelector<HTMLElement>(`[aria-label=${name}]`)!.focus()
  await act(async () => opening.toggleMenu("root"))
  // The menu's own field takes the focus.
  document.querySelector<HTMLElement>("[aria-label=elsewhere]")!.focus()
  const scopes = opening.from?.scopes
  await act(async () => {
    opening.closeMenu()
    chosen.choose({
      kind: "found",
      id,
      row: { id, title: id, run: (window) => window.run(id) },
    })
  })
  return { found, run, scopes, opening: () => opening }
}

test("a Pane's own action runs where the focus was, once the menu has shut", async () => {
  const { found, run, scopes, opening } = await opened(FIND)
  expect(scopes).toEqual(["task"])
  expect(found).toEqual(["shut"])
  expect(run).not.toHaveBeenCalled()
  // And once alone: the next opening runs nothing by itself.
  await act(async () => opening().toggleMenu("root"))
  await act(async () => opening().closeMenu())
  expect(found).toEqual(["shut"])
})

test("the window's own runs at once, and the settings' search from outside them opens them there", async () => {
  const own = await opened("sidebar.toggle")
  expect(own.run.mock.calls[0]?.[0]).toBe("sidebar.toggle")
  await act(async () => root.unmount())
  const search = await opened("settings.search", false)
  expect(search.run.mock.calls[0]?.slice(0, 2)).toEqual([
    "settings.open",
    { link: "search" },
  ])
})
