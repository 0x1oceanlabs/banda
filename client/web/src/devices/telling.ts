/**
 * What the machines the window reaches say to tell the Person of (ADR
 * 0196, decision 3): each decides for its own Tasks, by the devices the
 * Person looks at Banda on and by their Quiet. One that does not say so,
 * as one of an older build, leaves it to the window (decision 4).
 */
import type { Said } from "@banda/contract/notifications"
import type { WindowApi } from "@banda/ui/module"

/** A machine as `Call.host` names it: none for this one. */
type Host = string | undefined

export class Telling {
  /** The machines that decide now. */
  readonly #decide = new Set<Host>()
  readonly #heard = new Set<(said: Said) => void>()

  /** Whether the machine of `host` decides now. */
  readonly decides = (host?: string): boolean => this.#decide.has(host)

  /** Hands `heard` each word as it comes, until the returned stop. */
  readonly hear: WindowApi["telling"]["hear"] = (heard) => {
    this.#heard.add(heard)
    return () => void this.#heard.delete(heard)
  }

  /** What the machine of `host` says now: that it says anything says
   * that it decides. */
  say(host: Host, said: Said): void {
    this.#decide.add(host)
    for (const heard of this.#heard) heard(said)
  }

  /** The machine of `host` is heard no more: what begins to call there before it is
   * again is the window's to tell of. */
  gone(host: Host): void {
    this.#decide.delete(host)
  }
}

/** This window's. */
export const telling = new Telling()
