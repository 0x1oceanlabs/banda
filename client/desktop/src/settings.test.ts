import { expect, it } from "@effect/vitest"
import { Effect, Layer } from "effect"
import { type Engine as Client, Refused } from "@banda/contract"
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
        throw new Refused({
          code: "invalid",
          message: "browser.toml:1: tabs is top or left",
        })
      if (params.value === '"lost"') throw new Error("the engine went away")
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
  "main writes a key through this machine's engine, as TOML, and a refusal fails in its words, and a lost engine broke",
  () => {
    const { asked, layer } = fakeEngine()
    return Effect.gen(function* () {
      yield* Settings.use((s) => s.write("browser.toml", "tabs", "left"))
      yield* Settings.use((s) => s.write("browser.toml", "pinned", ["a", "b"]))
      const refused = yield* Effect.flip(
        Settings.use((s) => s.write("browser.toml", "tabs", "bad"))
      )
      expect(refused).toMatchObject({
        _tag: "Refused",
        message: "browser.toml:1: tabs is top or left",
      })
      const lost = yield* Effect.flip(
        Settings.use((s) => s.write("browser.toml", "tabs", "lost"))
      )
      expect(lost._tag).toBe("Broke")
      expect(asked).toEqual([
        [
          "keys.settings_set",
          { file: "browser.toml", key: "tabs", value: '"left"' },
        ],
        [
          "keys.settings_set",
          { file: "browser.toml", key: "pinned", value: '["a", "b"]' },
        ],
        [
          "keys.settings_set",
          { file: "browser.toml", key: "tabs", value: '"bad"' },
        ],
        [
          "keys.settings_set",
          { file: "browser.toml", key: "tabs", value: '"lost"' },
        ],
      ])
    }).pipe(Effect.provide(layer))
  }
)
