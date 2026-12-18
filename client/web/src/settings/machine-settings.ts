/**
 * Another machine's settings, as Settings shows them for it (ADR 0106,
 * decision 7, step 5b): only the machine's parts of its files, which that
 * machine's engine reads (`keys.settings_read`), follows
 * (`keys.settings_changed`) and writes (`keys.settings_set`, a command),
 * and says what of them the Person may change (`settings.may`). The rest
 * of every file stays this device's, as the look reads it here. Whose
 * copy a key is, its schema says (`x-class`).
 */
import { useCallback, useMemo, useState } from "react"
import { type Engine, lacks, Refused } from "@banda/contract"
import type { Problem } from "@banda/contract/look"
import {
  classOf,
  type Setting,
  SCHEMAS,
  tomlOf,
} from "@banda/contract/settings"
import { useMachineFiles } from "@banda/ui/hooks/use-machine-files"
import { useRead } from "@banda/ui/hooks/use-read"
import type { SettingsWriter } from "@banda/ui/settings"
import type { AWAKE_UNTIL } from "../machines/by-hand"
import {
  type AwakeKey,
  awakeOn,
  awakeValue,
  ended,
  failedWords,
  NO_ACTS,
  shownActs,
  shownOn,
  started,
  type Wrote,
} from "./machines"
import { onThisDevice, openedEngine, throughEngine } from "./write"

/** Whether `file` has a part of the machine's. */
export const hasMachinePart = (file: string) =>
  Object.keys(SCHEMAS[file]?.properties ?? {}).some(
    (key) => classOf(file, key) === "machine"
  )

/** How a section writes, its rows and its Body alike: a key of the
 * machine's through `engine`, the machine shown's, as the Person (ADR
 * 0083, ADR 0106), and the rest to this device's files. */
export function writerOf(engine: Engine): SettingsWriter {
  const there = throughEngine(engine)
  const of = (file: string, key: string) =>
    classOf(file, key) === "machine" ? there : onThisDevice
  return {
    set: (file, key, value) => of(file, key).set(file, key, value),
    reset: (file, key) => of(file, key).reset(file, key),
  }
}

/** A machine's part of its files, as its engine read them last. */
export type MachineSettings = {
  /** Each file's keys of the machine's, as `useLookSettings` has them. */
  keyed: { [file: string]: { [key: string]: Setting } }
  problems: Problem[]
  /** Where each file is on that machine. */
  paths: { [file: string]: string }
}

/**
 * The machine's parts of `files` on `engine`, that machine's, as
 * `useMachineFiles` follows them: none while there is no engine, and the
 * last read while its machine is away, as of then.
 */
export function useMachineSettings(
  engine: Engine | undefined,
  files: readonly string[]
): MachineSettings {
  const read = useMachineFiles(engine, files.filter(hasMachinePart))
  return useMemo(() => {
    const reads = Object.values(read)
    return {
      keyed: Object.fromEntries(reads.map((one) => [one.file, one.keyed])),
      paths: Object.fromEntries(reads.map((one) => [one.file, one.path])),
      problems: reads.flatMap((one) => one.problems),
    }
  }, [read])
}

/** `settings.may` of `file` on `engine`: none from an engine from before
 * it, which has no such method; any other refusal is said as it is, and
 * a machine away is asked again (`useRead`). */
const askMay = (engine: Engine, file: string) =>
  engine.call("settings.may", { file }).catch((error: unknown) => {
    if (error instanceof Refused && lacks(error.refusal, "settings.may"))
      return undefined
    throw error
  })

/** Why the caller may not change the machine's part of `file` on
 * `engine`: by `settings.may`, or, from an engine from before it, by the
 * words its read of the file says (`refused`). */
async function machineMay(engine: Engine, file: string) {
  const may = await askMay(engine, file)
  if (may !== undefined) return may.machine
  return (await engine.call("keys.settings_read", { file })).refused
}

/**
 * Why the caller may not change the machine's part of `file` on
 * `engine`'s machine, in the words its engine refuses a change with
 * (`machineMay`), asked while `on`, and again as `members` is read anew,
 * as a role may have changed: none where they may, or until it is read
 * (ADR 0179). A row says these words after its own (`withRefused`) and
 * offers no change.
 */
export function useRefused(
  engine: Engine,
  file: string,
  on: boolean,
  members: unknown
): string | undefined {
  const read = useMemo(
    () => (on ? () => machineMay(engine, file) : null),
    // A new read of the members asks it again.
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [engine, file, on, members]
  )
  const said = useRead(read)
  return said.state === "ready" ? said.value : undefined
}

/**
 * Why the caller may not change a key of `files`, in the words the engine
 * that writes it refuses a change with (#4198): a key of the machine's,
 * the machine shown's on `engine`; the rest, the engine the window opened
 * (`writerOf`). None where they may, until it is read, and where an
 * engine answers it not: the row offers the change, and the engine says
 * no. With no `engine`, as before the window opened one, none.
 */
export function useMay(
  engine: Engine | undefined,
  files: readonly string[]
): (file: string, key: string) => string | undefined {
  const named = files.join(" ")
  const here = openedEngine() ?? engine
  const read = useMemo(
    () =>
      engine && here
        ? () =>
            Promise.all(
              files.map(async (file) => {
                // One engine for both, or each where it writes a key.
                if (here === engine) {
                  const both = await askMay(engine, file)
                  return [file, { there: both, mine: both }] as const
                }
                const [there, mine] = await Promise.all([
                  hasMachinePart(file) ? askMay(engine, file) : undefined,
                  askMay(here, file),
                ])
                return [file, { there, mine }] as const
              })
            ).then((each) => new Map(each))
        : null,
    // The files by their names.
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [engine, here, named]
  )
  const said = useRead(read)
  const mays = said.state === "ready" ? said.value : undefined
  return useCallback(
    (file: string, key: string) => {
      const may = mays?.get(file)
      const of = classOf(file, key)
      return of === "machine" ? may?.there?.machine : may?.mine?.[of]
    },
    [mays]
  )
}

/** A row's own words, and why the Person may not change it after them. */
export const withRefused = (about: string | undefined, refused?: string) =>
  [about, refused].filter(Boolean).join(" ")

/** A machine's own settings file. */
export const FILE = "machine.toml"

/** Writes `key` of `engine`'s machine's `machine.toml`, as the Person;
 * none takes it out, and Banda finds it again, or its own is back.
 * Settings → Machines and the cup on the Bar write it so. */
export const writeMachine = (
  engine: Engine,
  key: "name" | "icon" | AwakeKey | typeof AWAKE_UNTIL | "serve-door",
  value: string | boolean | null
) =>
  value === null
    ? engine.command("keys.settings_reset", { file: FILE, key })
    : engine.command("keys.settings_set", {
        file: FILE,
        key,
        value: tomlOf(value),
      })

/** Runs the Person's acts, which may overlap, as Enter in a field while
 * a Test runs: busy until every one has ended, with what the latest
 * still running is doing in words (`doing`), and what went wrong in
 * Banda's words (`failedWords`) until the next starts. One that ends
 * first leaves the others busy, their words shown. */
export function useAsk() {
  const [acts, setActs] = useState(NO_ACTS)
  const ask = useCallback(
    async <T>(
      run: () => Promise<T>,
      words = "Working…"
    ): Promise<T | undefined> => {
      const act = { words }
      setActs((now) => started(now, act))
      let failed: string | undefined
      try {
        return await run()
      } catch (error) {
        failed = failedWords(error)
        return undefined
      } finally {
        setActs((now) => ended(now, act, failed))
      }
    },
    []
  )
  return { ...shownActs(acts), ask }
}

/**
 * This machine's two switches of when it stays awake (ADR 0097), as its
 * `machine.toml` says them (`keyed`, as the look reads it; else
 * `naming`, its `machines.get`), and as the Person last set each until
 * the file is heard again (`shownOn`). `turn` writes one through
 * `engine` by `ask`.
 */
export function useAwakeSwitches(
  engine: Engine,
  keyed: Readonly<Record<string, Setting>> | undefined,
  naming: unknown,
  ask: ReturnType<typeof useAsk>["ask"]
) {
  // What the Person last set each switch to, over the look's line it was
  // set against: the look heard again says the file afresh.
  const [wrote, setWrote] = useState<Partial<Record<AwakeKey, Wrote>>>({})
  const on = (key: AwakeKey) =>
    shownOn(awakeOn(key, keyed, naming), keyed?.[key], wrote[key])
  const turn = (key: AwakeKey, to: boolean) => {
    const heard = keyed?.[key]
    const was = awakeOn(key, keyed, naming)
    void ask(async () => {
      await writeMachine(engine, key, awakeValue(key, to))
      setWrote((now) => ({ ...now, [key]: { to: heard, was, on: to } }))
    })
  }
  return { on, turn }
}
