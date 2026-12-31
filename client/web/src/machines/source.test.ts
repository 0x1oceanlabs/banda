import type { Shown } from "@banda/core/react"
import type { WindowApi } from "@banda/ui/module"
import { expect, test, vi } from "vitest"
import { machineRows } from "./source"

const hosts = [
  {
    name: "h1",
    named: { name: "Arc", icon: "server" },
    state: { state: "away" },
  },
  {
    name: "h2",
    named: { name: "devbox", icon: "server" },
    state: { state: "live" },
  },
] as unknown as Shown[]

test("a machine is found by its name alone, says it is out of reach, and opens its settings", () => {
  const [arc, devbox] = machineRows(hosts)
  expect(arc.aside).toBe("away")
  expect(devbox.aside).toBeUndefined()
  expect(arc.words).toBeUndefined()
  expect(arc).toMatchObject({ id: "machines.h1", title: "Arc" })
  const run = vi.fn()
  arc.run?.({ run } as unknown as WindowApi)
  expect(run).toHaveBeenCalledWith("settings.open", { link: "machines/h1" })
})
