/**
 * The look a client follows (ADR 0007; ADR 0100, decision 1), kept as a
 * store: none until the first comes, and where nothing gives one, so each
 * reader takes Banda's own. Its owner makes it and gives it each new look,
 * from wherever its client hears one; the core makes none itself.
 */
import type { Engine } from "@banda/contract"
import type { Device } from "./device"
import { fileOf, type Look, type ModuleFile } from "@banda/contract/look"
import { Store } from "./store"

export class KeptLook extends Store<Look | null> {
  constructor() {
    super(null)
  }

  /** A module's settings file as the look resolves it now; its `before`
   * till the first look comes. */
  file<T>(file: ModuleFile<T>): T {
    const look = this.get()
    return look ? fileOf(look.files, file) : file.before
  }
}

/** A look with no desk under it, as on a phone or a browser tab (ADR 0146,
 * decision 4): the solid colours, never the glass, and no picture, which
 * is a file on the machine and not this device's to fetch. */
const solid = (look: Look): Look => ({
  ...look,
  desk: {
    glass: false,
    material: look.desk.material,
    sidebar: look.desk.sidebar,
    mac_material: look.desk.mac_material,
  },
})

/**
 * The look a browser or phone shows: that of the machine `engine` is on, which
 * served it the page (ADR 0146, decision 4), as `Device["look"]` has the
 * desktop's. It asks `look.read`, and again each time `look.changed` says
 * another `rev`; the stream is heard again after the connection comes
 * back, and the same `rev` then reads nothing. Light or dark stays this
 * device's: the look carries both while its machine follows the system.
 */
export function machineLook(
  engine: Pick<Engine, "call" | "stream">
): Device["look"] {
  const read = () => engine.call("look.read", {}).then(solid)
  return {
    /** The machine's look now; none where it serves none, as an engine
     * from before it did. */
    current: () => read().catch(() => null),
    /** Calls `listener` with the look each time it reads otherwise,
     * until it is stopped. */
    listen: (listener) => {
      let rev: string | undefined
      const heard = (now: string) => {
        if (now === rev) return
        rev = now
        void read().then(
          // A later change is read by itself: the last one read wins.
          (look) => rev === now && listener(look),
          // Not read: the next time it is said, it is asked again.
          () => {
            if (rev === now) rev = undefined
          }
        )
      }
      return engine.stream(
        undefined,
        "look.changed",
        {},
        (changed) => heard(changed.rev),
        () => undefined
      )
    },
  }
}
