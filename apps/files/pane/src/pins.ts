/**
 * Another machine's pinned folders (ADR 0106, decision 7, step 5b):
 * `files.toml`'s `pinned` is the machine's, so Files on arc shows arc's
 * pins, read through arc's engine as they change, and pins there. This
 * machine's Files keeps its own, as the look reads them here.
 */
import { useMemo } from "react"
import type { Engine } from "@banda/contract"
import { type SettingsRead, tomlOf } from "@banda/contract/settings"
import { useMachineFiles } from "@banda/ui/hooks/use-machine-files"

const FILE = "files.toml"
const FILES = [FILE]
const NONE: readonly string[] = []

/** The pins a read of `files.toml` says, as written (`~/code`). */
const pinsOf = (read: SettingsRead | undefined): readonly string[] => {
  const value = read?.keyed.pinned?.value
  return Array.isArray(value)
    ? value.filter((one): one is string => typeof one === "string")
    : NONE
}

/** The pins `engine`'s machine keeps, as written, read again as it says
 * the file changed; none while unread, and none with no engine. They are
 * to draw: what is written goes by that machine's own (`pinThere`). */
export function useMachinePins(engine: Engine | undefined): readonly string[] {
  const read = useMachineFiles(engine, FILES)[FILE]
  return useMemo(() => pinsOf(read), [read])
}

/** The last pin asked of each machine, done or not: the next one there
 * begins once it has ended, so it finds what that one wrote. */
const last = new WeakMap<Engine, Promise<unknown>>()

/** Pins `dir`, as written, on `engine`'s machine, or unpins it, from the
 * pins it keeps as it is done, read there first (#4027): an act, refused
 * at once while it is away, with nothing written. */
export function pinThere(
  engine: Engine,
  dir: string,
  pin: boolean
): Promise<unknown> {
  const act = async () => {
    const read = await engine.call(
      "keys.settings_read",
      { file: FILE },
      { once: true }
    )
    const others = pinsOf(read).filter((one) => one !== dir)
    return engine.command("keys.settings_set", {
      file: FILE,
      key: "pinned",
      value: tomlOf(pin ? [...others, dir] : others),
    })
  }
  // Its own engine, which every Copy's view of it shares.
  const machine = engine.in(undefined)
  const done = (last.get(machine) ?? Promise.resolve()).then(act)
  last.set(
    machine,
    done.catch(() => undefined)
  )
  return done
}
