// @vitest-environment happy-dom
import { act } from "react"
import { createRoot } from "react-dom/client"
import { expect, onTestFinished, test } from "vitest"
import { useOnceReady } from "./use-once-ready"

test("what is asked for before it is ready comes once it is, as it is then", async () => {
  const root = createRoot(document.createElement("div"))
  onTestFinished(() => act(() => root.unmount()))
  let ask: () => Promise<string>
  function Part({ ready, value }: { ready: boolean; value: string }) {
    ask = useOnceReady(ready, value)
    return null
  }
  const draw = (ready: boolean, value: string) =>
    act(() => root.render(<Part ready={ready} value={value} />))
  draw(false, "old")
  const came: string[] = []
  const asked = ask!().then((value) => came.push(value))
  draw(false, "newer")
  await Promise.resolve()
  expect(came).toEqual([])
  draw(true, "newest")
  await asked
  expect(came).toEqual(["newest"])
  expect(await ask!()).toBe("newest")
})
