// @vitest-environment happy-dom
/**
 * Another machine's settings (ADR 0106, step 5b): whose copy each key is,
 * by its schema, and a machine's part read through its engine and read
 * again as that engine says it changed.
 */
import { act, createElement } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, expect, test, vi } from "vitest"
import { type Engine, Refused, Unreachable } from "@banda/contract"
import { classOf } from "@banda/contract/settings"
import { settingsThrough } from "./write"
import {
  hasMachinePart,
  type MachineSettings,
  useMachineSettings,
  useMay,
  useRefused,
  writerOf,
} from "./machine-settings"

/** What an engine from before `settings.may` says of it. */
const NO_MAY = {
  code: "invalid" as const,
  message: "There is no method settings.may.",
  unknown: "settings.may",
}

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
  // This device's, in a browser as in Banda's app: through the engine
  // its window opened, which says what the Person may change; none before.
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

test("a row says why it may not be changed in the words of the engine that writes it, by its key's class, and none where an engine from before answers not", async () => {
  const words = { machine: "Only the owner or an admin of arc changes this." }
  const asked: unknown[][] = []
  const shown = {
    call: vi.fn(async (method: string, params: { file: string }) => {
      asked.push([method, params])
      if (params.file === "terminal.toml") throw new Refused(NO_MAY)
      return words
    }),
  } as unknown as Engine
  const here = {
    call: vi.fn(async (_: string, params: { file: string }) => {
      if (params.file === "terminal.toml") throw new Refused(NO_MAY)
      return { device: "Change it in Banda's app there." }
    }),
  } as unknown as Engine
  settingsThrough(here)
  let may: ((file: string, key: string) => string | undefined) | undefined
  function Probe() {
    may = useMay(shown, ["agents.toml", "look.toml", "terminal.toml"])
    return null
  }
  ;(
    globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }
  ).IS_REACT_ACT_ENVIRONMENT = true
  const root = createRoot(document.createElement("div"))
  roots.push(root)
  await act(async () => root.render(createElement(Probe)))
  // The machine shown is asked only of a file with a part of its own.
  expect(asked).toEqual([["settings.may", { file: "agents.toml" }]])
  // The machine's, by the machine shown; the rest, by this device's.
  expect(may?.("agents.toml", "start.account")).toBe(words.machine)
  expect(may?.("agents.toml", "enter")).toBeUndefined()
  expect(may?.("look.toml", "tile.border")).toBe(
    "Change it in Banda's app there."
  )
  // An engine from before: the row offers the change.
  expect(may?.("terminal.toml", "font")).toBeUndefined()
})

test("a machine's own is refused in the words settings.may says, an engine from before it says them in its read, and another refusal offers no change it guessed", async () => {
  const words = "Only the owner or an admin of arc changes this."
  const engine = (may: () => Promise<unknown>) =>
    ({
      call: vi.fn(async (method: string) =>
        method === "settings.may" ? may() : { refused: "As it reads." }
      ),
    }) as unknown as Engine
  const asks = {
    now: engine(async () => ({ machine: words })),
    before: engine(async () => {
      throw new Refused(NO_MAY)
    }),
    away: engine(async () => {
      throw new Refused({ code: "forbidden", message: "Not now." })
    }),
  }
  const said: { [one: string]: string | undefined } = {}
  function Probe() {
    said.now = useRefused(asks.now, "machine.toml", true, undefined)
    said.before = useRefused(asks.before, "machine.toml", true, undefined)
    said.away = useRefused(asks.away, "machine.toml", true, undefined)
    return null
  }
  ;(
    globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }
  ).IS_REACT_ACT_ENVIRONMENT = true
  const root = createRoot(document.createElement("div"))
  roots.push(root)
  await act(async () => root.render(createElement(Probe)))
  expect(said).toEqual({ now: words, before: "As it reads.", away: undefined })
  // A refusal that is no missing method reads nothing else.
  expect(asks.away.call).toHaveBeenCalledTimes(1)
})
