import { Refused, type Engine } from "@banda/contract"
import { expect, test, vi } from "vitest"
import { askStartsOn } from "./use-starts-on"

const NOW = { at: 1 }

test("an engine that takes no picked model is asked without it", async () => {
  const refuses = (code: "invalid" | "busy") =>
    vi.fn<(_: string, asked: object, how?: object) => Promise<object>>(
      (_, asked) =>
        "picked" in asked
          ? Promise.reject(new Refused({ code, message: "No." }))
          : Promise.resolve(NOW)
    )
  const ask = (call: ReturnType<typeof refuses>) =>
    askStartsOn({ call } as unknown as Engine, "claude", "fable", true)
  const older = refuses("invalid")
  expect(await ask(older)).toBe(NOW)
  expect(older.mock.calls.map(([, asked]) => asked)).toEqual([
    { picked: { harness: "claude", model: "fable" } },
    {},
  ])
  // Neither waits for a machine that is away.
  expect(older.mock.calls.map(([, , how]) => how)).toEqual([
    { once: true },
    { once: true },
  ])
  // Any other refusal is its answer.
  const busy = refuses("busy")
  await expect(ask(busy)).rejects.toThrow("No.")
  expect(busy).toHaveBeenCalledTimes(1)
})
