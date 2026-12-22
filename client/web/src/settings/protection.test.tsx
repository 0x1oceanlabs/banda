// @vitest-environment happy-dom
/**
 * The browser's row of the protection this window's pages miss, in
 * Settings → Browser: with the step to take, once it was taken, where
 * there is none, and not in another machine's settings. Main says it as
 * `BrowserNews`, on a bridge of the test's own.
 */
import { type Engine, type ProjectId, runsOn } from "@banda/contract"
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, expect, test, vi } from "vitest"

// The bridge is there before the browser's part loads, as in the window.
const host = vi.hoisted(() => {
  const heard = new Set<(news: unknown) => void>()
  const host = {
    heard,
    listen: (listener: (news: unknown) => void) => {
      heard.add(listener)
      return () => heard.delete(listener)
    },
    keys: () => {},
    key: () => {},
    swipe: () => {},
    actions: { listen: () => () => {}, state: async () => ({ actions: [] }) },
  }
  Object.assign(globalThis.window, { banda: { browser: host } })
  return host
})
const { modules } = await import("../modules")

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const Foot = modules.find((module) => module.id === "browser")!.settings!.Foot!
const LINE = "banda browser setup --window '/home/person/banda.AppImage'"
const HERE = "p1" as ProjectId

let root: Root | undefined
afterEach(() => {
  act(() => root?.unmount())
  document.body.replaceChildren()
})

const say = (step: unknown) =>
  act(async () => {
    for (const each of host.heard) each({ kind: "unsandboxed", step })
  })

/** The section's foot for a machine with the Projects `projects`. */
async function foot({
  projects = [HERE],
  on,
  version,
}: { projects?: ProjectId[]; on?: string; version?: string } = {}) {
  const run = vi.fn()
  const list = projects.map((id) => ({ id, name: id, path: `/${id}` }))
  const open = { state: "open", machine: "m1", modules: [], version }
  const engine = {
    status: open,
    call: async (method: string) =>
      method === "projects.listed" ? { at: 0, projects: list } : {},
    stream: () => () => {},
    follow: () => () => {},
    watch: (heard: (status: unknown) => void) => {
      heard(open)
      return () => {}
    },
    subscribe: () => () => {},
  } as unknown as Engine
  const pane = document.body.appendChild(document.createElement("div"))
  root = createRoot(pane)
  await act(async () =>
    root!.render(
      <Foot
        engine={engine}
        run={run}
        writer={{ set: async () => [], reset: async () => [] }}
        open={() => {}}
        {...(on && { on })}
      />
    )
  )
  const row = () =>
    document.querySelector<HTMLElement>('[data-key="protection"]')
  const button = (name: string) =>
    [...(row()?.querySelectorAll("button") ?? [])].find(
      (one) => (one.getAttribute("aria-label") ?? one.textContent) === name
    )
  return { row, button, run }
}

test("the row gives the step to take and runs it in a terminal, then says only the restart, and offers nothing where there is no step", async () => {
  const { row, button, run } = await foot()
  expect(row()).toBeNull()
  await say({ state: "needed", line: LINE })
  expect(row()!.textContent).toContain("This browser is missing a protection.")
  expect(row()!.querySelector("code")!.textContent).toBe(LINE)
  expect(button("Copy the command")).toBeDefined()
  await act(async () => button("Run")!.click())
  expect(run).toHaveBeenCalledWith("run.command@1", {
    line: LINE,
    project: HERE,
  })
  await say({ state: "taken", line: LINE, at: 1 })
  expect(row()!.textContent).toBe(
    "This browser is missing a protection.It is allowed now: quit Banda and open it again to turn it on."
  )
  expect(row()!.querySelector("button")).toBeNull()
  await say({ state: "none" })
  expect(row()!.textContent).toContain("Banda has no way to turn it on here.")
  expect(row()!.querySelector("button, code")).toBeNull()
})

test("with no Project here the step is copied, and another machine's settings have no row", async () => {
  await say({ state: "needed", line: LINE })
  const none = await foot({ projects: [] })
  expect(none.button("Run")).toBeUndefined()
  expect(none.button("Copy the command")).toBeDefined()
  act(() => root?.unmount())
  const there = await foot({ on: "arc" })
  expect(there.row()).toBeNull()
})

test("while the engine is older than the window its terminals may not know the step: Banda is opened again first", async () => {
  const back = runsOn({ version: () => "0.6000.0" })
  await say({ state: "needed", line: LINE })
  const old = await foot({ version: "0.5811.0" })
  expect(old.row()!.textContent).toBe(
    "This browser is missing a protection.A web page that attacks it could reach your files.Quit Banda and open it again."
  )
  expect(old.row()!.querySelector("button, code")).toBeNull()
  act(() => root?.unmount())
  const same = await foot({ version: "0.6000.0" })
  expect(same.button("Run")).toBeDefined()
  back()
})
