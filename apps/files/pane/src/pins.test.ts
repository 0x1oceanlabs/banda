import type { Engine } from "@banda/contract"
import { expect, test } from "vitest"
import { pinThere } from "./pins"

/** A machine whose `files.toml` keeps `pinned`, as its engine reads and
 * writes it; away, it refuses what is sent at once. */
function machine(...pinned: string[]) {
  const state = { pinned, away: false, stalled: false, writes: 0 }
  const reach = async () => {
    await Promise.resolve()
    if (state.stalled) await new Promise(() => {})
    if (state.away) throw new Error("arc is away")
  }
  const engine: Engine = {
    in: () => engine,
    call: async (method: string, params: object, options: object) => {
      expect(method).toBe("keys.settings_read")
      expect(params).toEqual({ file: "files.toml" })
      // Part of an act: it does not wait for a machine to come back.
      expect(options).toEqual({ once: true })
      await reach()
      return { keyed: { pinned: { value: [...state.pinned] } } }
    },
    command: async (
      method: string,
      { file, key, value }: { file: string; key: string; value: string }
    ) => {
      expect([method, file, key]).toEqual([
        "keys.settings_set",
        "files.toml",
        "pinned",
      ])
      await reach()
      state.pinned = JSON.parse(value) as string[]
      state.writes += 1
    },
  } as unknown as Engine
  return { engine, state }
}

test("a folder pinned on another machine joins the pins that machine keeps, and one unpinned leaves the rest", async () => {
  const { engine, state } = machine("~/code", "~/docs")
  await pinThere(engine, "~/new", true)
  expect(state.pinned).toEqual(["~/code", "~/docs", "~/new"])
  await pinThere(engine, "~/code", false)
  expect(state.pinned).toEqual(["~/docs", "~/new"])
  // Pinned already, it goes last, once.
  await pinThere(engine, "~/docs", true)
  expect(state.pinned).toEqual(["~/new", "~/docs"])
})

test("two folders pinned at once both stay", async () => {
  const { engine, state } = machine()
  await Promise.all([
    pinThere(engine, "~/a", true),
    pinThere(engine, "~/b", true),
  ])
  expect(state.pinned).toEqual(["~/a", "~/b"])
})

test("a pin waits for none of another machine's", async () => {
  const arc = machine()
  arc.state.stalled = true
  void pinThere(arc.engine, "~/a", true)
  const mac = machine()
  await pinThere(mac.engine, "~/b", true)
  expect(mac.state.pinned).toEqual(["~/b"])
})

test("a machine away refuses the pin with nothing written, and the next one goes", async () => {
  const { engine, state } = machine("~/code")
  state.away = true
  await expect(pinThere(engine, "~/a", true)).rejects.toThrow("arc is away")
  expect(state.writes).toBe(0)
  state.away = false
  await pinThere(engine, "~/b", true)
  expect(state.pinned).toEqual(["~/code", "~/b"])
})
