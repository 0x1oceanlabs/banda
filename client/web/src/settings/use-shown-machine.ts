/**
 * Whose parts a section shows (ADR 0106, step 5b): in a section with a
 * part of the machine's, a file's or what its engine keeps, the machine
 * picked, by its engine; the rest is this device's, as the look reads it.
 * Machines shows every machine itself.
 */
import { useContext, useMemo } from "react"
import type { Engine } from "@banda/contract"
import type { Owner } from "@banda/core"
import { HostsContext, useHosts, useShownOf } from "@banda/core/react"
import type { PaneProps } from "@banda/ui/pane"
import type { Section } from "@banda/ui/settings"
import { useMachine } from "@banda/ui/hooks/use-status"
import { usePaneHandles } from "../tiling/mount"
import { switches } from "./sections"
import { useMachineSettings, useMay, writerOf } from "./machine-settings"

/** The machine `section` shows, from the one the Pane's args name, and
 * what the section reads, writes and runs there. */
export function useShownMachine(
  engine: Engine,
  section: Section,
  picked: string | undefined,
  run: PaneProps<unknown>["run"]
) {
  const kept = useContext(HostsContext)
  const hosts = useHosts()
  const switching = hosts.length > 0 && switches(section)
  const on =
    switching && hosts.some((host) => host.name === picked) ? picked : undefined
  const shownOn = useShownOf(on)
  // Another machine is named by its key until the Window knows its name.
  const there = on === undefined ? undefined : (shownOn?.named.name ?? on)
  const machineEngine = useMemo(
    () => (on === undefined ? engine : kept.engine(on)),
    [on, engine, kept]
  )
  // What a section runs, it runs for the machine it shows, by that
  // machine's Host scope's ID once its engine said it (ADR 0106, law 3):
  // the router places it there, or says why not.
  const shownMachine = useMachine(machineEngine)
  const owner = useMemo<Owner>(
    () => (shownMachine ? { machine: shownMachine } : "window"),
    [shownMachine]
  )
  const acts = usePaneHandles(owner, run)
  const files = (section.files ?? []).map((file) => file.name)
  const machine = useMachineSettings(
    on === undefined ? undefined : machineEngine,
    files
  )
  // What of them the Person may not change, by the engines that write them.
  const may = useMay(machineEngine, files)
  // One door for the section, its rows and its Body alike.
  const writer = useMemo(() => writerOf(machineEngine), [machineEngine])
  return {
    kept,
    hosts,
    switching,
    on,
    shownOn,
    machineEngine,
    there,
    acts,
    machine,
    writer,
    may,
  }
}
