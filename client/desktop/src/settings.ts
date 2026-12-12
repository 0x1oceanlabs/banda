/**
 * The desktop's side of the settings (ADR 0016): main writes a key, as
 * the browser does for its file, through this machine's engine, the one
 * road every caller takes (P1-4, #3093), and opens a file where the Person
 * edits it. The look brings each change back, so the page never reads or
 * writes a file itself.
 */
import { existsSync } from "node:fs"
import { dirname, join } from "node:path"
import { Refused as Refusal } from "@banda/contract"
import { tomlOf } from "@banda/contract/settings"
import {
  type Answers,
  Broke,
  Engine,
  Look,
  Refused,
  Settings,
  text,
} from "@banda/desktop-kit"
import { Effect, Layer } from "effect"
import { shell } from "electron"
import type { BRIDGE } from "./bridge"
import { Editors } from "./editors"

/** The settings' layer: see `Settings` (@banda/desktop-kit). */
export const settingsLayer = Layer.effect(Settings)(
  Effect.gen(function* () {
    const engine = yield* Engine
    const editors = yield* Editors

    return {
      write: (file, key, value) =>
        Effect.flatMap(engine.client, (client) =>
          Effect.tryPromise({
            try: () =>
              client.command("keys.settings_set", {
                file,
                key,
                value: tomlOf(value),
              }),
            // The engine's refusal is the Person's to read; anything
            // else, as a connection lost, broke.
            catch: (error) =>
              error instanceof Refusal
                ? new Refused({ message: error.message })
                : new Broke({ message: String(error) }),
          })
        ).pipe(Effect.asVoid),
      reveal: (config, file) =>
        Effect.gen(function* () {
          if (file && !/^[a-z-]+\.toml$/.test(file))
            return yield* new Refused({ message: `${file} is not one.` })
          const path = join(config, file)
          // A file opens where the Person edits text; its folder, or the
          // config folder, in the system's file manager.
          const there = existsSync(path)
          if (file && there) return yield* editors.edit(path)
          const failed = yield* Effect.promise(() =>
            shell.openPath(there ? path : dirname(path))
          )
          if (failed) return yield* new Refused({ message: failed })
        }),
    }
  })
)

/** Main's answer to the page's channel of `settings`. */
export const settingsAnswers: Answers<typeof BRIDGE.settings, Settings | Look> =
  {
    reveal: [
      text,
      ([file]) =>
        Effect.flatMap(Look.part("config", "The config folder"), (config) =>
          Settings.use((settings) => settings.reveal(config, file))
        ),
    ],
  }
