// @vitest-environment happy-dom
/** Where the focus was, remembered for an action run later (#865). */
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, test, vi } from "vitest"
import { focusedNow, useScope } from "./use-scope"

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

let root: Root
beforeEach(() => {
  root = createRoot(document.body.appendChild(document.createElement("div")))
})
afterEach(async () => {
  await act(async () => root.unmount())
  document.body.replaceChildren()
})

function Pane({
  scope,
  ran,
  picked,
}: {
  scope: string
  ran: (scope: string, args?: unknown) => void
  picked?: string | null
}) {
  const ref = useScope(
    scope,
    {
      [`${scope}.go`]: (args) => {
        ran(scope, args)
        return true
      },
    },
    { picked: () => (picked === undefined ? "" : picked) }
  )
  return (
    <div ref={ref}>
      <input aria-label={scope} />
    </div>
  )
}

const shown = (panes: React.ReactNode) => act(async () => root.render(panes))
const focus = (name: string) =>
  document.querySelector<HTMLElement>(`[aria-label=${name}]`)!.focus()

test("an action runs in the Pane the focus was in, wherever it is by then", async () => {
  const ran = vi.fn()
  await shown(
    <>
      <Pane scope="one" ran={ran} />
      <Pane scope="two" ran={ran} />
    </>
  )
  focus("one")
  const was = focusedNow()
  focus("two")
  expect(was.scopes).toEqual(["one"])
  expect(was.act("one", "one.go", { n: 1 })).toBe(true)
  expect(was.act("two", "two.go")).toBe(false)
  expect(ran).toHaveBeenCalledExactlyOnceWith("one", { n: 1 })
})

test("nothing runs once that Pane has gone, or has something else picked", async () => {
  const ran = vi.fn()
  await shown(<Pane scope="one" ran={ran} picked="a" />)
  focus("one")
  const was = focusedNow()
  await shown(<Pane scope="one" ran={ran} picked="b" />)
  expect(was.act("one", "one.go")).toBe(false)
  await shown(<Pane scope="one" ran={ran} picked="a" />)
  expect(was.act("one", "one.go")).toBe(true)
  await shown(<Pane key="another" scope="one" ran={ran} picked="a" />)
  expect(was.act("one", "one.go")).toBe(false)
  expect(ran).toHaveBeenCalledOnce()
  // Where its actions take nothing from the focus, they have no scope.
  await shown(<Pane scope="one" ran={ran} picked={null} />)
  focus("one")
  expect(focusedNow().scopes).toEqual([])
})
