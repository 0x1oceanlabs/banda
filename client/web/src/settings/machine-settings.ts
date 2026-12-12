/**
 * Another machine's settings, as Settings shows them for it (ADR 0106,
 * decision 7, step 5b): only the machine's parts of its files, which that
 * machine's engine reads (`keys.settings_read`), follows
 * (`keys.settings_changed`) and writes (`keys.settings_set`, a command). The rest of
 * every file stays this device's, as the look reads it here. Whose copy a
 * key is, its schema says (`x-class`).
 */
import { useEffect, useMemo, useState } from "react"
import type { Engine } from "@banda/contract"
import type { Problem } from "@banda/contract/look"
import { classOf, type Setting, SCHEMAS } from "@banda/contract/settings"
import { useRead } from "@banda/ui/hooks/use-read"
import { problem } from "@banda/ui/lib/words"
import type { SettingsWriter } from "@banda/ui/settings"
import { device } from "../boot"

/** Whether `file` has a part of the machine's. */
export const hasMachinePart = (file: string) =>
  Object.keys(SCHEMAS[file]?.properties ?? {}).some(
    (key) => classOf(file, key) === "machine"
  )

/** This device's files, written through the desktop (`banda settings`). */
export const onThisDevice: SettingsWriter = device.settings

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

/** A machine's files, written through its engine as the Person (ADR 0108,
 * decision 1): a machine away refuses at once, in its words. */
function throughEngine(engine: Engine): SettingsWriter {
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

const NOTHING: MachineSettings = { keyed: {}, problems: [], paths: {} }

/**
 * The machine's parts of `files` on `engine`, that machine's: read, and
 * read again as its engine says one changed. None while there is no
 * engine, and the last read while its machine is away, as of then.
 */
export function useMachineSettings(
  engine: Engine | undefined,
  files: readonly string[]
): MachineSettings {
  const [read, setRead] = useState<{
    engine: Engine
    settings: MachineSettings
  }>()
  const wanted = files.filter(hasMachinePart).join(" ")
  useEffect(() => {
    if (!engine || !wanted) return
    let current = true
    const kept: MachineSettings = { keyed: {}, problems: [], paths: {} }
    const byFile = new Map<string, Problem[]>()
    const readOne = (file: string) =>
      engine.call("keys.settings_read", { file }).then(
        (answer) => {
          if (!current) return
          kept.keyed[file] = answer.keyed
          kept.paths[file] = answer.path
          byFile.set(file, answer.problems)
          setRead({
            engine,
            settings: {
              keyed: { ...kept.keyed },
              paths: { ...kept.paths },
              problems: [...byFile.values()].flat(),
            },
          })
        },
        () => undefined
      )
    const names = new Set(wanted.split(" "))
    const stop = engine.stream(
      undefined,
      "keys.settings_changed",
      {},
      ({ file }) => {
        if (names.has(file)) void readOne(file)
      },
      () => undefined
    )
    return () => {
      current = false
      stop()
    }
  }, [engine, wanted])
  return read && read.engine === engine ? read.settings : NOTHING
}

/**
 * Why the caller may not change `file` on `engine`'s machine, in the
 * words its engine refuses a change with, read while `on`, and again as
 * `members` is read anew, as a role may have changed: none where they
 * may, or until it is read (ADR 0179). A row says these words after its
 * own (`withRefused`) and offers no change.
 */
export function useRefused(
  engine: Engine,
  file: string,
  on: boolean,
  members: unknown
): string | undefined {
  const read = useMemo(
    () => (on ? () => engine.call("keys.settings_read", { file }) : null),
    // A new read of the members reads it again.
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [engine, file, on, members]
  )
  const said = useRead(read)
  return said.state === "ready" ? said.value.refused : undefined
}

/** A row's own words, and why the Person may not change it after them. */
export const withRefused = (about: string | undefined, refused?: string) =>
  [about, refused].filter(Boolean).join(" ")
