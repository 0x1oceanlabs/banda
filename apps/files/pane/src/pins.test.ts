import type { Engine, ProjectId } from "@banda/contract"
import { expect, test } from "vitest"
import { pinOn } from "./pins"

const HOME = "/home/roma"
const PROJECT = "p" as ProjectId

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
      // Parts of an act: they do not wait for a machine to come back.
      expect(options).toMatchObject({ once: true })
      await reach()
      if (method === "files.places") return { home: HOME }
      expect(method).toBe("keys.settings_read")
      expect(params).toEqual({ file: "files.toml" })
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

test("a folder pinned on a machine joins the pins that machine keeps, and one unpinned leaves the rest", async () => {
  const { engine, state } = machine("~/code", "~/docs")
  await pinOn(engine, PROJECT, `${HOME}/new`, true)
  expect(state.pinned).toEqual(["~/code", "~/docs", "~/new"])
  await pinOn(engine, PROJECT, `${HOME}/code`, false)
  expect(state.pinned).toEqual(["~/docs", "~/new"])
  // Pinned already, it goes last, once.
  await pinOn(engine, PROJECT, `${HOME}/docs`, true)
  expect(state.pinned).toEqual(["~/new", "~/docs"])
})

test("a folder the file spells another way is the same folder: unpinned, and pinned once", async () => {
  const { engine, state } = machine("/home/roma/code", "~/code/", "/srv")
  await pinOn(engine, PROJECT, `${HOME}/code`, false)
  expect(state.pinned).toEqual(["/srv"])
  await pinOn(engine, PROJECT, "/srv", true)
  expect(state.pinned).toEqual(["/srv"])
  // A space is the name's: another folder.
  await pinOn(engine, PROJECT, `${HOME}/dir `, true)
  await pinOn(engine, PROJECT, `${HOME}/dir`, true)
  expect(state.pinned).toEqual(["/srv", "~/dir ", "~/dir"])
})

test("two folders pinned at once both stay", async () => {
  const { engine, state } = machine()
  await Promise.all([
    pinOn(engine, PROJECT, `${HOME}/a`, true),
    pinOn(engine, PROJECT, `${HOME}/b`, true),
  ])
  expect(state.pinned).toEqual(["~/a", "~/b"])
})

test("a pin waits for none of another machine's", async () => {
  const arc = machine()
  arc.state.stalled = true
  void pinOn(arc.engine, PROJECT, `${HOME}/a`, true)
  const mac = machine()
  await pinOn(mac.engine, PROJECT, `${HOME}/b`, true)
  expect(mac.state.pinned).toEqual(["~/b"])
})

test("a machine away refuses the pin with nothing written, and the next one goes", async () => {
  const { engine, state } = machine("~/code")
  state.away = true
  await expect(pinOn(engine, PROJECT, `${HOME}/a`, true)).rejects.toThrow(
    "arc is away"
  )
  expect(state.writes).toBe(0)
  state.away = false
  await pinOn(engine, PROJECT, `${HOME}/b`, true)
  expect(state.pinned).toEqual(["~/code", "~/b"])
})
