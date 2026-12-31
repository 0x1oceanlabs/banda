import type { Shown } from "@banda/core/react"
import type { WindowApi } from "@banda/ui/module"
import { expect, test, vi } from "vitest"
import { machineRows } from "./source"

const hosts = [
  { name: "h1", named: { name: "Arc", icon: "server" } },
  { name: "h2", named: { name: "devbox", icon: "server" } },
] as unknown as Shown[]

test("a machine is found by its name alone, and opens its settings", () => {
  expect(machineRows(hosts, "")).toEqual([])
  expect(machineRows(hosts, "settings")).toEqual([])
  const [arc, ...rest] = machineRows(hosts, "arc")
  expect(rest).toEqual([])
  expect(arc).toMatchObject({ id: "machines.h1", title: "Arc" })
  const run = vi.fn()
  arc.run?.({ run } as unknown as WindowApi)
  expect(run).toHaveBeenCalledWith("settings.open", { link: "machines/h1" })
})
