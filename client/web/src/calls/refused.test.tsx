// @vitest-environment happy-dom
import { type Engine, type ProjectId, Refused } from "@banda/contract"
import type { Report } from "@banda/ui/pane"
import { act } from "react"
import { createRoot } from "react-dom/client"
import { expect, test } from "vitest"
import { modules } from "../modules"

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

// Until a Watch spoke, its rows of a machine stand as last heard: refused
// for good, it says none, so they go. This machine's says nothing: a
// Project with no Task loses its workspace.
test("the Agents' Watch says no Tasks where another machine refuses its list, and nothing where this one does", async () => {
  const { Watch } = modules.find(({ id }) => id === "agents")!.watches[0]!
  const engine = {
    call: () =>
      Promise.reject(new Refused({ code: "forbidden", message: "No." })),
    stream: () => () => undefined,
    watch: () => () => undefined,
    follow: () => () => undefined,
  } as unknown as Engine
  const said = async (host?: string) => {
    const reports: Report[] = []
    const root = createRoot(document.createElement("div"))
    await act(async () =>
      root.render(
        <Watch
          engine={engine}
          project={"p" as ProjectId}
          host={host}
          report={(report) => reports.push(report)}
        />
      )
    )
    await act(() => root.unmount())
    return reports
  }
  expect(await said("arc")).toEqual([{ listed: [] }])
  expect(await said()).toEqual([])
})
