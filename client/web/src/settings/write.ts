import type { Engine } from "@banda/contract"
import type { Listed } from "@banda/contract/look"
import { problem } from "@banda/ui/lib/words"
import type { SettingsWriter } from "@banda/ui/settings"
import type { WindowApi } from "@banda/ui/module"

/** What a write of a settings file came to, to the console where it went
 * wrong: the look brings a change back, so nothing else waits on it. */
export function logged(
  file: string,
  writing: Promise<readonly unknown[]> | undefined
) {
  writing?.then(
    (refused) => {
      if (refused.length > 0) console.error(`banda: ${file} refused`, refused)
    },
    (error: unknown) => console.error(`banda: ${file} was not written`, error)
  )
}

/** How a settings file's key is written: `settings.set`, through the engine. */
export type Write = WindowApi["writeSetting"]

/* Settings have one road, the engine's (P1-4, #3093): this device's files
 * are written, and its themes listed, through the engine the window
 * opened, as another machine's keys are through that machine's. Which
 * device may write them is still the device's to say
 * (`device.settings.writes`). */

/** A writer that also names a key otherwise, as Keys and the mod do. */
export type SettingsRenamer = SettingsWriter & {
  rename: (file: string, key: string, to: string) => Promise<string[]>
}

/** A machine's files, written through its engine as the Person (ADR 0108,
 * decision 1), by the names an engine of an older build knows too (its
 * `was-methods`): a machine away refuses at once, in its words. */
export function throughEngine(engine: Engine): SettingsRenamer {
  const said = (asked: Promise<unknown>) =>
    asked.then(
      (): string[] => [],
      (error: unknown) => problem(error).split("\n")
    )
  return {
    set: (file, key, value) =>
      said(engine.command("keys.settings_set", { file, key, value })),
    reset: (file, key) =>
      said(engine.command("keys.settings_reset", { file, key })),
    rename: (file, key, to) =>
      said(engine.command("keys.settings_rename", { file, key, to })),
  }
}

let opened: Engine | undefined

/** The engine this device's settings go through: the one the window
 * opened, set once as it opens. */
export function settingsThrough(engine: Engine) {
  opened = engine
}

const NOT_YET = ["Banda has not reached this machine's engine yet."]

/** This device's files, through the engine the window opened. */
export const onThisDevice: SettingsRenamer = {
  set: (file, key, value) =>
    opened
      ? throughEngine(opened).set(file, key, value)
      : Promise.resolve(NOT_YET),
  reset: (file, key) =>
    opened ? throughEngine(opened).reset(file, key) : Promise.resolve(NOT_YET),
  rename: (file, key, to) =>
    opened
      ? throughEngine(opened).rename(file, key, to)
      : Promise.resolve(NOT_YET),
}

/** The themes this machine has, as `banda look themes` lists them (ADR
 * 0007); none before the window opened its engine. */
export const themesHere = (): Promise<Listed[]> =>
  opened ? opened.call("look.themes", {}) : Promise.resolve([])
