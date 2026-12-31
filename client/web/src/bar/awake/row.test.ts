/** This machine kept awake, as the Banda menu's row turns it. */
import { afterEach, expect, test, vi } from "vitest"
import { onThisDevice } from "../../settings/write"
import { awakeRow } from "./row"

const set = vi.spyOn(onThisDevice, "set").mockResolvedValue([])
const reset = vi.spyOn(onThisDevice, "reset").mockResolvedValue([])
afterEach(() => vi.clearAllMocks())

test("off, it is kept awake until turned off; on, the line goes, and each says so", async () => {
  const off = awakeRow("arc", false)
  expect(off).toMatchObject({ title: "Keep arc awake", on: false })
  expect(await off.here?.()).toBe("arc stays awake until you turn it off")
  expect(set).toHaveBeenCalledExactlyOnceWith(
    "machine.toml",
    "awake-until",
    '"turned-off"'
  )
  expect(reset).not.toHaveBeenCalled()

  const on = awakeRow("arc", true, "Until 18:00")
  expect(on).toMatchObject({ on: true, aside: "Until 18:00" })
  expect(await on.here?.()).toBe("arc sleeps by itself when idle")
  expect(reset).toHaveBeenCalledExactlyOnceWith("machine.toml", "awake-until")
})

test("refused, it fails in the engine's words", async () => {
  set.mockResolvedValueOnce(["Only its owner may change it."])
  await expect(awakeRow("arc", false).here?.()).rejects.toMatchObject({
    refusal: { message: "Only its owner may change it." },
  })
})
