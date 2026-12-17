/**
 * The pinned folders (ADR 0106, decision 7, step 5b): `files.toml`'s
 * `pinned` is the machine's, so Files on arc shows arc's pins, read
 * through arc's engine as they change, and this machine's Files its own,
 * as the look reads them here. Every pin goes by one road, through the
 * engine of the machine it is on.
 */
import { useMemo } from "react"
import type { Engine, ProjectId } from "@banda/contract"
import { type SettingsRead, tomlOf } from "@banda/contract/settings"
import { useMachineFiles } from "@banda/ui/hooks/use-machine-files"
import { tilded, untilded } from "./where"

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
 * to draw: what is written goes by that machine's own (`pinOn`). */
export function useMachinePins(engine: Engine | undefined): readonly string[] {
  const read = useMachineFiles(engine, FILES)[FILE]
  return useMemo(() => pinsOf(read), [read])
}

/** The last pin asked of each machine, done or not: the next one there
 * begins once it has ended, so it finds what that one wrote. */
const last = new WeakMap<Engine, Promise<unknown>>()

/** Pins `dir`, whole or from `~`, on `engine`'s machine, this one or
 * another, or unpins it, from the pins and the home folder it says as it
 * is done (#4027, #4036): an act, refused at once while the machine is
 * away, with nothing written. One kept spelled another way is the same
 * folder. */
export function pinOn(
  engine: Engine,
  project: ProjectId,
  dir: string,
  pin: boolean
): Promise<unknown> {
  const act = async () => {
    const [read, { home }] = await Promise.all([
      engine.call("keys.settings_read", { file: FILE }, { once: true }),
      engine.call("files.places", {}, { project, once: true }),
    ])
    const whole = (one: string) => untilded(one, home, "/")
    const folder = whole(dir)
    const others = pinsOf(read).filter((one) => whole(one) !== folder)
    return engine.command("keys.settings_set", {
      file: FILE,
      key: "pinned",
      value: tomlOf(pin ? [...others, tilded(folder, home)] : others),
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
