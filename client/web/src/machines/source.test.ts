import type { Named } from "@banda/contract/machines"
import type { Shown } from "@banda/core/react"
import type { WindowApi } from "@banda/ui/module"
import { createElement } from "react"
import { renderToStaticMarkup } from "react-dom/server"
import { expect, test, vi } from "vitest"
import { updateRow } from "../bar/update/row"
import { Facts, settingsOf, startOf } from "./look-in"
import { machineRows } from "./source"

const named = (name: string) => ({ name, icon: "server" }) as Named
const hosts = [
  { name: "h1", named: named("Arc"), state: { state: "away" } },
  { name: "h2", named: named("devbox"), state: { state: "live" } },
] as unknown as Shown[]

test("a machine is found by its name alone, says it is out of reach, and is looked into; this one is first", () => {
  const [mac, arc, devbox] = machineRows(hosts, named("mac"))
  expect(mac).toMatchObject({ title: "mac", detail: "This machine" })
  expect(arc!.aside).toBe("away")
  expect(devbox!.aside).toBeUndefined()
  expect(arc!.words).toBeUndefined()
  expect(arc).toMatchObject({
    id: "machines.h1",
    title: "Arc",
    inside: { label: "Arc", sift: Infinity },
  })
  expect(machineRows(hosts)).toHaveLength(2)
})

test("inside, its settings open at it", () => {
  const run = vi.fn()
  const window = { run } as unknown as WindowApi
  settingsOf(named("Arc"), "h1").run?.(window)
  expect(run).toHaveBeenLastCalledWith("settings.open", {
    link: "machines/h1",
  })
  settingsOf(named("mac")).run?.(window)
  expect(run).toHaveBeenLastCalledWith("settings.open", { link: "machines" })
})

test("an update in place there leads to the bar's widget and says why it waits; one on its way does not", () => {
  const open = vi.fn()
  const row = updateRow({ kind: "ready", to: "6333" }, open)
  expect(row).toMatchObject({ title: "Update Banda", detail: "6333 is ready" })
  row!.run?.({} as WindowApi)
  expect(open).toHaveBeenCalledOnce()
  const why = "Updates when Banda restarts."
  expect(updateRow({ kind: "waits", to: "6333", why }, open)!.detail).toBe(
    "6333 is ready · Updates when Banda restarts."
  )
  expect(updateRow({ kind: "taking", to: "6333" }, open)).toBeUndefined()
  expect(updateRow({ kind: "ok" }, open)).toBeUndefined()
})

test("Banda is started where it is stopped, and the menu stays", async () => {
  const start = vi.fn()
  expect(await startOf(named("Arc"), start).here?.()).toBe(
    "Starting Banda on Arc"
  )
  expect(start).toHaveBeenCalledOnce()
})

test("what is known of it is one quiet line, and three numbers stand side by side", () => {
  const said = (known: Parameters<typeof Facts>[0]) =>
    renderToStaticMarkup(createElement(Facts, known))
      .replace(/<[^>]*>/g, "|")
      .split("|")
      .filter(Boolean)
  const battery = { percent: 80, charging: false, on_power: false }
  expect(said({})).toEqual([])
  expect(said({ turns: 0 })).toEqual(["No Tasks at work"])
  expect(said({ turns: 1, banda: "6272" })).toEqual([
    "1 Task at work · Banda 6272",
  ])
  expect(said({ turns: 2, battery })[0]).toMatch(/^2 Tasks at work · 80%/)
  expect(said({ stands: "stopped" })).toEqual(["stopped"])
  expect(said({ turns: 2, battery, banda: "6272" })).toEqual([
    ...["Battery", "80%", "Tasks at work", "2", "Banda", "6272"],
  ])
})
