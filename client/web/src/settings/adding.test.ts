import { expect, test, vi } from "vitest"
import type { Engine, Status } from "@banda/contract"
import type { Named } from "@banda/contract/machines"
import type { HostTest, KeptHosts, Shown } from "@banda/core"
import { preview, settleAdded } from "./adding"

const cloud = { name: "Cloud", icon: "server" } as const
const build = { build: "abc", version: "0.1.0-dev.421" }
const found = {
  address: "arc",
  test: {
    state: "found",
    system: "Arch Linux",
    named: cloud,
    banda: build,
    own: build,
    engine: null,
  } satisfies HostTest,
}
const welcome = {
  state: "open",
  named: cloud,
  engine: "arc",
  modules: [],
  boot: "one",
} satisfies Status
const host = (key: string, name: string) =>
  ({ name: key, named: { ...cloud, name }, state: { ssh: key } }) as Shown

/** Connect may find the machine long before its first welcome. */
function adding(first: Status, here: Named = cloud, hosts: Shown[] = []) {
  const stop = vi.fn()
  const command = vi.fn(async () => ({}))
  let hear: (status: Status) => void = () => {}
  const engine = {
    command,
    watch(watcher: typeof hear) {
      hear = watcher
      watcher(first)
      return stop
    },
  } as unknown as Engine
  const get = vi.fn(() => hosts)
  const hereNow = vi.fn(() => here)
  const kept = { get, hereNamed: { get: hereNow } } as unknown as KeptHosts
  const result = settleAdded(engine, "arc", kept)
  return { result, hear, stop, command, get, hereNow }
}

test("a late welcome settles beside the current machines, without counting itself (#5063)", async () => {
  const before = { name: "desk", icon: "desktop" } as const
  expect(preview(found, before, []).settled).toEqual({ named: cloud })
  const add = adding({ state: "connecting" }, before)
  // Settings has closed. This machine is now Cloud and a second one arrived.
  const second = host("box", "Cloud 2")
  add.hereNow.mockReturnValue(cloud)
  add.get.mockReturnValue([host("arc", "Cloud 3"), second])
  add.hear(welcome)
  add.hear(welcome)
  const { settled } = preview(found, cloud, [second])
  expect(await add.result).toEqual({ settled })
  expect(add.command.mock.calls).toEqual([
    [
      "keys.settings_set",
      { file: "machine.toml", key: "name", value: '"Cloud 3"' },
    ],
    [
      "keys.settings_set",
      { file: "machine.toml", key: "icon", value: '"anchor"' },
    ],
  ])
  expect(add.stop).toHaveBeenCalledTimes(1)
})

test("a machine removed after Connect stops occupying its name and icon", async () => {
  expect(
    preview(found, undefined, [host("box", "Cloud")]).settled?.sameName
  ).toBe("Cloud")
  const add = adding(
    { state: "connecting" },
    { name: "desk", icon: "laptop" },
    [host("box", "Cloud")]
  )
  add.get.mockReturnValue([host("arc", "Cloud")])
  add.hear(welcome)
  expect(await add.result).toEqual({ settled: { named: cloud } })
  expect(add.command).not.toHaveBeenCalled()
})

test("Connect and the first welcome leave an unknown icon alone, even when desktop is taken", async () => {
  const here = { name: "desk", icon: "desktop" } as const
  const named = {
    name: "Cloud",
    icon: "desktop",
    lucide: "toaster-9000",
  } as const
  const { settled } = preview(
    { ...found, test: { ...found.test, named } },
    here,
    []
  )
  const add = adding({ ...welcome, named }, here)
  expect(settled).toEqual({ named: { name: "Cloud", icon: "desktop" } })
  expect(await add.result).toEqual({ settled })
  expect(add.stop).toHaveBeenCalledTimes(1)
  expect(add.command).not.toHaveBeenCalled()
})
