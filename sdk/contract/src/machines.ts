/**
 * The machines module's words for TypeScript (ADR 0095): what a machine is
 * called and drawn by, as its engine says it in its welcome
 * (`Status.named`), in `machines.get`, and on `MACHINE_NAMED` as it
 * changes; and when it stays awake, in `machines.get` (ADR 0097). The
 * settings' `set` changes them, in `machine.toml`. Its battery, and why it
 * is held awake now, `MACHINE_POWER` says.
 */
import type { Named as WireName } from "./generated/Named"

export type { Awake } from "./generated/machines/Awake"
export type { AwakeWhy } from "./generated/machines/AwakeWhy"
export type { Battery } from "./generated/machines/Battery"
export type { MachineIcon } from "./generated/MachineIcon"

/** The name and single drawing the window keeps after cleanNamed has
 * resolved the optional Lucide name over the original device icon. */
export type Named = Pick<WireName, "name"> & {
  icon: NonNullable<WireName["lucide"]>
}
export type { Naming } from "./generated/machines/Naming"
export type { Power } from "./generated/machines/Power"
export type { TakeUpdates } from "./generated/machines/TakeUpdates"

/** The stream of this machine's name and icon: a stream of the machine's,
 * which names no Project. Each piece carries the name and icon as in
 * the welcome, including the optional Lucide drawing. */
export const MACHINE_NAMED = "machine.named"

/** The stream of this machine's battery and why it is held awake (ADR
 * 0097): a stream of the machine's, which names no Project. Its first
 * piece is the `Power` it is now, and each after it the `Power` it changed
 * to, as a word of it would change. The engine reads the battery only
 * while one hears it. An engine older than it refuses it. */
export const MACHINE_POWER = "machine.power"
