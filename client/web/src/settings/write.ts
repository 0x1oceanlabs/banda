import { type Engine, Refused } from "@banda/contract"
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

/** Waits for a write of a settings file, and fails in its words where it was
 * refused, as a row of the Banda menu says it. */
export async function written(writing: Promise<string[]>): Promise<void> {
  const refused = await writing
  if (refused.length > 0)
    throw new Refused({ code: "invalid", message: refused.join("; ") })
}

/** How a settings file's key is written: `settings.set`, through the engine. */
export type Write = WindowApi["writeSetting"]

/* Settings have one road, the engine's (P1-4, #3093): this device's files
 * are written, and its themes listed, through the engine the window
 * opened, as another machine's keys are through that machine's. What the
 * Person may change there, that engine says (`settings.may`, #4198). */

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

let opened: { engine: Engine; writer: SettingsRenamer } | undefined

/** The engine this device's settings go through: the one the window
 * opened, set once as it opens. */
export function settingsThrough(engine: Engine) {
  opened = { engine, writer: throughEngine(engine) }
}

/** The engine the window opened, once it has. */
export const openedEngine = (): Engine | undefined => opened?.engine

const NOT_YET = ["Banda has not reached this machine's engine yet."]

/** A writer before the window opened its engine: it writes nothing. */
const notYet: SettingsRenamer = {
  set: () => Promise.resolve(NOT_YET),
  reset: () => Promise.resolve(NOT_YET),
  rename: () => Promise.resolve(NOT_YET),
}

/** Where this device's settings go now: through the engine its window
 * opened. */
const here = (): SettingsRenamer => opened?.writer ?? notYet

/** This device's files, through the engine the window opened. */
export const onThisDevice: SettingsRenamer = {
  set: (file, key, value) => here().set(file, key, value),
  reset: (file, key) => here().reset(file, key),
  rename: (file, key, to) => here().rename(file, key, to),
}

/** The themes this machine has, as `banda look themes` lists them (ADR
 * 0007); none before the window opened its engine. */
export const themesHere = (): Promise<Listed[]> =>
  opened ? opened.engine.call("look.themes", {}) : Promise.resolve([])
