/** This machine kept awake, as the Banda menu's row turns it. */
import { type Engine, Refused } from "@banda/contract"
import { afterEach, expect, test, vi } from "vitest"
import { awakeRow } from "./row"

const command = vi.fn(async () => ({}))
const engine = { command } as unknown as Engine
const picked = vi.fn()
afterEach(() => vi.clearAllMocks())
const key = { file: "machine.toml", key: "awake-until" }

test("off, it is kept awake until turned off; on, the line goes, and each says so", async () => {
  const off = awakeRow(engine, "arc", false, picked)
  expect(off).toMatchObject({ title: "Keep arc awake", on: false })
  expect(await off.here?.()).toBe("arc stays awake until you turn it off")
  expect(command).toHaveBeenLastCalledWith("keys.settings_set", {
    ...key,
    value: '"turned-off"',
  })
  expect(picked).toHaveBeenLastCalledWith("turned-off")

  const on = awakeRow(engine, "arc", true, picked, "Until 18:00")
  expect(on).toMatchObject({ on: true, aside: "Until 18:00" })
  expect(await on.here?.()).toBe("arc sleeps by itself when idle")
  expect(command).toHaveBeenLastCalledWith("keys.settings_reset", key)
  expect(picked).toHaveBeenLastCalledWith("off")
})

test("refused, it fails in the engine's words, and stands as it was", async () => {
  const no = new Refused({ code: "invalid", message: "Only its owner may." })
  command.mockRejectedValueOnce(no)
  const row = awakeRow(engine, "arc", false, picked)
  await expect(row.here?.()).rejects.toBe(no)
  expect(picked).not.toHaveBeenCalled()
})
