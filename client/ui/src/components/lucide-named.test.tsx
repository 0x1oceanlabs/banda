// @vitest-environment happy-dom
import { MonitorIcon } from "lucide-react"
import { dynamicIconImports } from "lucide-react/dynamic"
import { act } from "react"
import { createRoot } from "react-dom/client"
import { afterEach, expect, test, vi } from "vitest"
import { LucideNamed } from "./lucide-named"

afterEach(() => {
  document.body.replaceChildren()
  vi.restoreAllMocks()
})

function drawn() {
  const at = document.createElement("div")
  document.body.append(at)
  const root = createRoot(at)
  return {
    at,
    draw: (all: React.ReactNode) => act(async () => root.render(all)),
  }
}

test("an icon keeps its room while it is read, draws in every place that waits for it, and at once in the next", async () => {
  const { at, draw } = drawn()
  const read = vi.spyOn(dynamicIconImports, "sailboat")
  const both = (
    <>
      <LucideNamed name="sailboat" size={12} />
      <LucideNamed name="sailboat" size={20} />
    </>
  )
  await draw(both)
  await vi.waitFor(() => expect(at.querySelectorAll("svg")).toHaveLength(2))
  const reads = read.mock.calls.length
  const next = drawn()
  await next.draw(<LucideNamed name="sailboat" size={14} />)
  expect(next.at.querySelector("svg")?.getAttribute("width")).toBe("14")
  expect(read).toHaveBeenCalledTimes(reads)
})

test("an icon that cannot be read draws its fallback, and is read again where it is drawn next", async () => {
  vi.spyOn(console, "error").mockImplementation(() => {})
  vi.spyOn(dynamicIconImports, "tractor").mockRejectedValueOnce(
    new Error("the page has no way there")
  )
  const { at, draw } = drawn()
  await draw(<LucideNamed name="tractor" size={12} fallback={MonitorIcon} />)
  await vi.waitFor(() =>
    expect(at.querySelector("svg.lucide-monitor")).not.toBeNull()
  )
  const next = drawn()
  await next.draw(<LucideNamed name="tractor" size={12} />)
  await vi.waitFor(() => expect(next.at.querySelector("svg")).not.toBeNull())
})
