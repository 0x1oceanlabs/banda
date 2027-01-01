// @vitest-environment happy-dom
import type { Engine } from "@banda/contract"
import { act } from "react"
import { createRoot } from "react-dom/client"
import { expect, test, vi } from "vitest"
import { useBrowsed } from "./browse"

vi.mock("../boot", () => ({ device: { has: () => false } }))

test("the folders read on one machine are not another's, though both are at ~/", async () => {
  vi.stubGlobal("IS_REACT_ACT_ENVIRONMENT", true)
  const says = (name: string, read: Promise<void>) =>
    ({
      call: async () => {
        await read
        return {
          parent: "/home/ann",
          exists: true,
          entries: [{ name, path: `/home/ann/${name}` }],
        }
      },
    }) as unknown as Engine
  const here = says("code", Promise.resolve())
  let answer = () => {}
  const there = says("site", new Promise<void>((done) => (answer = done)))
  function Names({ engine }: { engine: Engine }) {
    const browsed = useBrowsed(engine, "~/")
    return browsed?.entries.map(({ name }) => name).join() ?? "none"
  }
  const box = document.createElement("div")
  const root = createRoot(box)
  await act(async () => root.render(<Names engine={here} />))
  expect(box.textContent).toBe("code")
  await act(async () => root.render(<Names engine={there} />))
  expect(box.textContent).toBe("none")
  await act(async () => answer())
  expect(box.textContent).toBe("site")
  act(() => root.unmount())
  vi.unstubAllGlobals()
})
