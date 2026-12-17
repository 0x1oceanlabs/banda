// @vitest-environment happy-dom
/**
 * Another machine's settings (ADR 0106, step 5b): whose copy each key is,
 * by its schema, and a machine's part read through its engine and read
 * again as that engine says it changed.
 */
import { act, createElement } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, expect, test, vi } from "vitest"
import { type Engine, Unreachable } from "@banda/contract"
import { classOf } from "@banda/contract/settings"
import { settingsThrough } from "./write"
import {
  hasMachinePart,
  type MachineSettings,
  useMachineSettings,
  writerOf,
} from "./machine-settings"

test("a key is the machine's, shared or the device's by its top-level key's class, the device's in doubt", () => {
  expect(classOf("agents.toml", "start.account")).toBe("machine")
  expect(classOf("agents.toml", "enter")).toBe("shared")
  expect(classOf("sharing.toml", "problems")).toBe("machine")
  expect(classOf("browser.toml", "agents.sites")).toBe("machine")
  expect(classOf("browser.toml", "tabs.side")).toBe("device")
  expect(classOf("look.toml", "notify.on")).toBe("shared")
  expect(classOf("nothing.toml", "x")).toBe("device")
  // keys.toml's lines are every device's; its mod, each device's own.
  expect(classOf("keys.toml", "binds.x")).toBe("shared")
  expect(classOf("keys.toml", "mod")).toBe("device")
  expect(hasMachinePart("sharing.toml")).toBe(true)
  expect(hasMachinePart("terminal.toml")).toBe(false)
  expect(hasMachinePart("look.toml")).toBe(false)
})

/** What a test drew: unmounted after it, as what is left of one would run
 * with the test's page gone (#4030). */
const roots: Root[] = []

afterEach(async () => {
  for (const root of roots.splice(0)) await act(async () => root.unmount())
  vi.unstubAllGlobals()
})

/** An engine that answers `keys.settings_read` with `value` for `file`,
 * and lets the test say a file changed. */
function machine(value: () => string) {
  let told: ((piece: { file: string; rev: string }) => void) | undefined
  const calls: unknown[][] = []
  const engine = {
    command: vi.fn(async (method: string, params: unknown) => {
      calls.push([method, params])
      throw new Unreachable("arc", "arc is away")
    }),
    call: vi.fn(async (method: string, params: { file: string }) => {
      calls.push([method, params])
      if (method !== "keys.settings_read")
        throw new Unreachable("arc", "arc is away")
      return {
        file: params.file,
        path: `/home/roma/.config/banda/${params.file}`,
        keyed: { problems: { value: value(), from: { layer: "file" } } },
        problems: [],
        rev: value(),
      }
    }),
    stream: (
      _: unknown,
      __: string,
      ___: unknown,
      piece: (one: { file: string; rev: string }) => void
    ) => {
      told = piece
      piece({ file: "sharing.toml", rev: "1" })
      return () => (told = undefined)
    },
  } as unknown as Engine
  return { engine, calls, change: (file: string) => told?.({ file, rev: "2" }) }
}

test("a machine's part is read through its engine, again as it says a file changed, and only for files with a part of its", async () => {
  let now = "on"
  const { engine, calls, change } = machine(() => now)
  let seen: MachineSettings | undefined
  function Probe() {
    seen = useMachineSettings(engine, ["sharing.toml", "terminal.toml"])
    return null
  }
  ;(
    globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }
  ).IS_REACT_ACT_ENVIRONMENT = true
  const root = createRoot(document.createElement("div"))
  roots.push(root)
  await act(async () => root.render(createElement(Probe)))
  expect(seen?.keyed["sharing.toml"]?.problems?.value).toBe("on")
  expect(seen?.paths["sharing.toml"]).toBe(
    "/home/roma/.config/banda/sharing.toml"
  )
  now = "off"
  await act(async () => {
    change("terminal.toml")
  })
  expect(seen?.keyed["sharing.toml"]?.problems?.value).toBe("on")
  await act(async () => {
    change("sharing.toml")
  })
  expect(seen?.keyed["sharing.toml"]?.problems?.value).toBe("off")
  expect(
    calls.filter(
      ([, params]) => (params as { file: string }).file !== "sharing.toml"
    )
  ).toEqual([])
})

test("a section writes a key of the machine's through its engine, which says a refusal in words, and the rest to this device's files", async () => {
  const { engine, calls } = machine(() => "on")
  const writer = writerOf(engine)
  expect(await writer.set("sharing.toml", "problems", "true")).toEqual([
    "arc is away: nothing was sent.",
  ])
  await writer.reset("agents.toml", "start.account")
  // This device's: none in a browser, which writes no machine's files;
  // in Banda's app, through the engine its window opened, none before.
  expect(await writer.set("look.toml", "tile.border", "2")).toEqual([
    "Only Banda's app writes the settings.",
  ])
  vi.stubGlobal("window", { ...window, banda: {} })
  expect(await writer.set("look.toml", "tile.border", "2")).toEqual([
    "Banda has not reached this machine's engine yet.",
  ])
  const here = machine(() => "on")
  settingsThrough(here.engine)
  await writer.set("look.toml", "tile.border", "2")
  await writer.set("agents.toml", "enter", '"queue"')
  expect(calls.map(([method, params]) => [method, params])).toEqual([
    [
      "keys.settings_set",
      { file: "sharing.toml", key: "problems", value: "true" },
    ],
    ["keys.settings_reset", { file: "agents.toml", key: "start.account" }],
  ])
  expect(here.calls).toEqual([
    [
      "keys.settings_set",
      { file: "look.toml", key: "tile.border", value: "2" },
    ],
    [
      "keys.settings_set",
      { file: "agents.toml", key: "enter", value: '"queue"' },
    ],
  ])
})
