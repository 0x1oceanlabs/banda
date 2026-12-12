import { expect, it } from "@effect/vitest"
import { Effect, Layer } from "effect"
import type { Engine as Client } from "@banda/contract"
import { Engine, Settings } from "@banda/desktop-kit"
import { Editors } from "./editors"
import { settingsLayer } from "./settings"

/** This machine's engine, as main's client of it: what it was asked, and
 * a refusal for the value "bad", in its words. */
function fakeEngine() {
  const asked: unknown[][] = []
  const client = {
    command: async (method: string, params: { value: string }) => {
      asked.push([method, params])
      if (params.value === '"bad"')
        throw new Error("browser.toml:1: tabs is top or left")
      return ""
    },
  } as unknown as Client
  const layer = settingsLayer.pipe(
    Layer.provide(Editors.layer),
    Layer.provide(
      Layer.succeed(Engine, {
        address: Effect.die("unused"),
        client: Effect.succeed(client),
        door: Effect.die("unused"),
      })
    )
  )
  return { asked, layer }
}

it.effect(
  "main writes a key through this machine's engine, as TOML, and a refusal fails in its words",
  () => {
    const { asked, layer } = fakeEngine()
    return Effect.gen(function* () {
      yield* Settings.use((s) => s.write("browser.toml", "tabs", "left"))
      yield* Settings.use((s) => s.write("browser.toml", "pinned", ["a", "b"]))
      const refused = yield* Effect.flip(
        Settings.use((s) => s.write("browser.toml", "tabs", "bad"))
      )
      expect(refused.message).toBe("browser.toml:1: tabs is top or left")
      expect(asked).toEqual([
        [
          "settings.set",
          { file: "browser.toml", key: "tabs", value: '"left"' },
        ],
        [
          "settings.set",
          { file: "browser.toml", key: "pinned", value: '["a", "b"]' },
        ],
        ["settings.set", { file: "browser.toml", key: "tabs", value: '"bad"' }],
      ])
    }).pipe(Effect.provide(layer))
  }
)
