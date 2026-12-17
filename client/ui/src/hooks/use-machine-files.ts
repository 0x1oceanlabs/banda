/**
 * A machine's settings files, as its own engine reads them (ADR 0106,
 * decision 7): the machine's part of each. The one place the page reads
 * them as they change, for Settings and every App (#3345); this device's
 * files the look reads.
 */
import { useEffect, useState } from "react"
import type { Engine } from "@banda/contract"
import type { SettingsRead } from "@banda/contract/settings"

/** Each file by its name, as its machine's engine answered last. */
export type MachineFiles = { readonly [file: string]: SettingsRead }

const NONE: MachineFiles = {}

/**
 * The machine's part of `files` on `engine`, and of no other: its engine
 * tells of each first, on every connection, and again as it changes, and
 * each time this reads the file there; an answer counts till a newer
 * read's came. A file is missing until its first answer, and stays as it
 * was last while its machine is away. No engine, nothing.
 */
export function useMachineFiles(
  engine: Engine | undefined,
  files: readonly string[]
): MachineFiles {
  // What was read belongs to one engine and the files asked of it.
  const [read, setRead] = useState<{
    engine: Engine
    wanted: string
    files: MachineFiles
  }>()
  const wanted = files.join(" ")
  useEffect(() => {
    if (!engine || !wanted) return
    const names = new Set(wanted.split(" "))
    let stopped = false
    let kept = NONE
    // The reads are numbered as they are asked, and each file keeps the
    // number of the one it is from: an older one's answer counts no more.
    let asked = 0
    const from = new Map<string, number>()
    const stop = engine.stream(
      undefined,
      "keys.settings_changed",
      {},
      ({ file }) => {
        if (!names.has(file)) return
        const mine = ++asked
        engine.call("keys.settings_read", { file }).then(
          (answer) => {
            if (stopped || mine < (from.get(file) ?? 0)) return
            from.set(file, mine)
            kept = { ...kept, [file]: answer }
            setRead({ engine, wanted, files: kept })
          },
          // Away or refused: it stays as it was.
          () => undefined
        )
      },
      () => undefined
    )
    return () => {
      stopped = true
      stop()
    }
  }, [engine, wanted])
  return read?.engine === engine && read?.wanted === wanted ? read.files : NONE
}
