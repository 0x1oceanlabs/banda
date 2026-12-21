// @vitest-environment happy-dom
/** Two close questions in a row whose programs end by themselves
 * (#4763). */
import { act, useSyncExternalStore } from "react"
import { createRoot } from "react-dom/client"
import { afterEach, expect, test, vi } from "vitest"
import { hearLabels, sayLabel } from "../registry"
import { Asks } from "./Asks"
import { Closing } from "./closing"

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const stops: (() => void)[] = []
afterEach(() => {
  document.body.replaceChildren()
  for (const stop of stops.splice(0)) stop()
})

const says = (entry: string, ends?: string) =>
  sayLabel(entry, { title: ends ?? "zsh", detail: "~", ends })

/** A Window's questions, drawn as the card draws them. */
function Drawn({ closing }: { closing: Closing }) {
  const asked = useSyncExternalStore(closing.subscribe, closing.get)
  return asked && <Asks asked={asked} closing={closing} />
}

/** Two Panes, each running a program and asked about in turn. */
async function two() {
  const closing = new Closing()
  const closes = [vi.fn(), vi.fn()]
  const root = createRoot(
    document.body.appendChild(document.createElement("div"))
  )
  stops.push(hearLabels("one"), hearLabels("two"))
  says("one", "sleep 1")
  says("two", "sleep 2")
  closing.ask("one", closes[0]!)
  closing.ask("two", closes[1]!)
  await act(async () => root.render(<Drawn closing={closing} />))
  return { closing, closes, end: () => act(async () => root.unmount()) }
}

test("both programs ended by themselves: both questions go, the one that waited too, and nothing closes", async () => {
  const { closing, closes, end } = await two()
  expect(document.body.textContent).toContain("sleep 1 still runs")
  await act(async () => void says("two"))
  await act(async () => void says("one"))
  expect(closing.get()).toBeUndefined()
  expect(closes.map((close) => close.mock.calls.length)).toEqual([0, 0])
  await end()
})
