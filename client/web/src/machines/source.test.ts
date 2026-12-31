import type { Named } from "@banda/contract/machines"
import type { Shown } from "@banda/core/react"
import type { WindowApi } from "@banda/ui/module"
import { expect, test, vi } from "vitest"
import { Store } from "@banda/core/react"
import { type KeptUpdates } from "../bar/update/heard"
import { factsOf, machineActs } from "./look-in"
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
    inside: { label: "Arc" },
  })
  expect(machineRows(hosts)).toHaveLength(2)
})

const kept: KeptUpdates = {
  heard: new Store(new Map()),
  opened: new Store({ n: 0 }),
}
const titles = (rows: { title: string }[]) => rows.map(({ title }) => title)

test("inside, its settings open at it, and an update that is ready leads to the bar's widget", () => {
  const run = vi.fn()
  const window = { run } as unknown as WindowApi
  const [settings, ...none] = machineActs(named("Arc"), { kept }, "h1")
  expect([settings!.title, none]).toEqual(["Settings of Arc", []])
  settings!.run?.(window)
  expect(run).toHaveBeenLastCalledWith("settings.open", {
    link: "machines/h1",
  })
  machineActs(named("mac"), { kept })[0]!.run?.(window)
  expect(run).toHaveBeenLastCalledWith("settings.open", { link: "machines" })

  const row = { kind: "ready", from: "6272", to: "6333" } as const
  const [update] = machineActs(named("Arc"), { kept, row }, "h1")
  expect(update).toMatchObject({
    title: "Update Banda",
    detail: "6333 is ready",
  })
  update!.run?.(window)
  expect(kept.opened.get()).toEqual({ host: "h1", n: 1 })
  const taking = { kind: "taking", to: "6333" } as const
  expect(titles(machineActs(named("Arc"), { kept, row: taking }))).toEqual([
    "Settings of Arc",
  ])
})

test("Banda is started where it is stopped", async () => {
  const start = vi.fn()
  const [first] = machineActs(named("Arc"), { kept }, "h1", start)
  expect(await first!.here?.()).toBe("Starting Banda on Arc")
  expect(start).toHaveBeenCalledOnce()
})

test("only the facts that are known are said", () => {
  expect(factsOf({})).toEqual([])
  expect(factsOf({ turns: 0, banda: "6272" })).toEqual([
    { name: "Tasks at work", value: "0" },
    { name: "Banda", value: "6272" },
  ])
})
