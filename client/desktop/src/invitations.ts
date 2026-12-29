/**
 * A machine joins where the window asked first (ADR 0152, decision 1).
 * Keep that answer until the page returns the device ID it received.
 * Hosts owns the list, and it is checked before a dial, before asking at the
 * door and as the page returns the pairing (#5056).
 */
import { hostname } from "node:os"
import type { Invited } from "@banda/contract"
import {
  type DoorFound,
  type HostEntry,
  type RelayRefused,
  doorSocket,
} from "@banda/core"
import { Refused } from "@banda/desktop-kit"
import { Effect } from "effect"
import {
  cleaned,
  DEVICE,
  type Door,
  HOST_KEY,
  isDoor,
  lineAt,
  type Link,
  RELAY,
  type Run,
} from "./routes"

type Row = HostEntry & { link: Pick<Link, "state">; revokedBy?: string }

export function invitations(
  run: Run,
  /** The host that is the machine at a door or of a host key, as it is
   * kept and as it is handed now. */
  listed: (
    door: string,
    hostKey: string
  ) => Effect.Effect<
    | {
        name: string
        row?: Row
        at?: Door
        /** The key its ssh address proved last, or it was handed with. */
        hostKey?: string
        /** Whether it is a row of `hosts.toml`, not only handed. */
        filed: boolean
      }
    | undefined
  >
) {
  const { key, times } = run
  // A door answers for one machine, a relay for many. Each key
  // found there can join once. One asked by an invitation, or at the
  // door of a machine that removed this device, can renew a row: it
  // remembers which, and how that was handed then.
  type Renewal = { row: Row; was?: Door; filed: boolean }
  type Asked = { invited: boolean; again?: Renewal }
  const found = new Map<
    string,
    { relayed: boolean; keys: Map<string, Asked> }
  >()

  /** Refuse a duplicate before dialling or spending an invitation.
   * A link from the machine of a row that is not reached renews its
   * pairing in that row (#5166): the relay does not say whether that
   * machine removed this device, and one it still has is answered with
   * the ID it has. The row is that machine's by its key, never by its
   * address. Its bare address renews it too where its door proved that it
   * removed this device (#4669): its Person allows the code there. With
   * the `device` it got, `asked` is answered. */
  const adding = (
    door: string,
    hostKey: string,
    asked: Asked,
    device?: string
  ): Effect.Effect<Renewal | undefined, Refused> =>
    Effect.gen(function* () {
      const host = yield* listed(door, hostKey)
      if (!host) return
      const { name, filed } = host
      // What another machine was handed is none of this one's.
      const at = host.at?.hostKey === hostKey ? host.at : undefined
      // The row this very asking renews is known since the door was
      // asked: the list may say less of it as it changes.
      const again = asked.again?.row.name === name ? asked.again : undefined
      const row = host.row ?? again?.row
      // Known by no key for a moment, it is the one it was then.
      const its = host.hostKey ? host.hostKey === hostKey : again !== undefined
      // The list can carry the new pairing before the page returns it:
      // only that very ID can finish this join. A row live by now, or
      // not handed for a moment as this machine's engine starts, takes
      // it too: the invitation is used.
      const was = asked.again?.was
      const takes =
        device === undefined
          ? row &&
            NOT_THERE.has(row.link.state) &&
            (asked.invited || row.revokedBy === hostKey)
          : // Judged as it was asked: its row may be on another go by the
            // time the Person allows the code.
            (asked.invited || asked.again) &&
            (!at || !was || at.device === was.device || at.device === device)
      if (row && its && takes) return { row, was: at ?? was, filed }
      return yield* new Refused({
        message: `That machine is added already: it is ${name}.`,
      })
    })

  return {
    doors: () =>
      [...found]
        .filter(([, at]) => !at.relayed)
        .map(([door]) => doorSocket(door)),
    door: (
      door: string,
      invited?: Invited
    ): Effect.Effect<DoorFound | RelayRefused, Refused> =>
      Effect.gen(function* () {
        const refuse = (message: string) => new Refused({ message })
        if (!key)
          return yield* refuse(
            "A window served for development pairs with no machine."
          )
        // The host key an invitation's link names, where it does.
        const linked =
          invited !== undefined && HOST_KEY.test(invited.hostKey)
            ? invited.hostKey
            : undefined
        if (!isDoor(door) && !(linked && RELAY.test(door)))
          return yield* refuse(
            "Banda reaches a machine at its door, an https address with no path, or through its relay by the link of its invitation."
          )
        // An invitation's link at a relay: this machine's engine
        // dials the key it names there (ADR 0177, decision 5).
        const answered = yield* answering(
          door,
          linked !== undefined,
          times.answer
        )
        let at = door
        let said = answered.line
        const { relayed } = answered
        if (relayed && linked !== undefined) {
          // Asked before the dial, which starts that machine's
          // connection anew, as a go would.
          yield* adding(door, linked, { invited: true })
          // By the pass its secret makes, which this device is
          // let in by before it is paired there (#4960).
          const dialled = yield* run.dial(linked, door, {
            pass: invited?.secret,
          })
          if (dialled === undefined)
            return yield* refuse(
              `This machine's engine did not dial through ${door}.`
            )
          if ("refused" in dialled) {
            if (dialled.invitation) return yield* refuse(dialled.refused)
            // Its words, and this device's key as the relay's list
            // takes it, which the Person sends to whoever keeps it.
            return {
              refused: dialled.refused,
              key: Buffer.from(key, "base64url").toString("hex"),
            }
          }
          at = `http://127.0.0.1:${dialled.port}`
          said = yield* lineAt(at, RELAY_WAIT)
        }
        const [, says, hostKey] = BANDA_LINE.exec(said ?? "") ?? []
        // A new answer at a direct door supersedes the last one
        // even when it fails the invitation's host key check.
        if (!relayed && hostKey !== undefined) found.delete(door)
        if (said === undefined)
          return yield* refuse(`Nothing answers at ${door}.`)
        // Another machine's word, cleaned as a Welcome's name is.
        const name = cleaned(says, 16)
        if (name === null || hostKey === undefined)
          return yield* refuse(
            `What answers at ${door} is not the door of a Banda engine.`
          )
        // What iroh dialled is that key's alone, and an invitation
        // is its machine's: the door must say the key it names.
        if (linked !== undefined && hostKey !== linked)
          return yield* refuse(
            `${name} is not the machine that made this invitation.`
          )
        // Said before this device asks there: an asking allowed, or
        // an invitation used, for a machine that is added already
        // would be spent on nothing.
        const asked = { invited: linked !== undefined }
        const again = yield* adding(door, hostKey, asked)
        let seen = found.get(door)
        if (!relayed || !seen?.relayed) {
          seen = { relayed, keys: new Map() }
          found.set(door, seen)
        }
        seen.keys.set(hostKey, { ...asked, again })
        return {
          name,
          hostKey,
          key,
          device: hostname(),
          ...(relayed ? { at } : {}),
        }
      }),

    /** Ends what `door` asked: what it renews, none for a new machine,
     * and whether that went through a relay. */
    take: (door: string, hostKey: string, device: string) =>
      Effect.gen(function* () {
        const refuse = (message: string) => new Refused({ message })
        if (!HOST_KEY.test(hostKey))
          return yield* refuse("That is no door and host key of Banda's.")
        if (!DEVICE.test(device))
          return yield* refuse("That is no device of a machine's.")
        const asked = found.get(door)?.keys.get(hostKey)
        const now = yield* adding(
          door,
          hostKey,
          asked ?? { invited: false },
          device
        )
        const at = found.get(door)
        if (!at || !asked || at.keys.get(hostKey) !== asked)
          return yield* refuse(
            `Banda joins a machine where it asked first: ask at ${door} again.`
          )
        at.keys.delete(hostKey)
        if (at.keys.size === 0) found.delete(door)
        // A row of the file removed meanwhile stays removed. A machine only
        // handed has none while this machine's engine starts: the one it
        // had as it was asked is renewed.
        const then = asked.again?.filed ? undefined : asked.again
        return { renews: now ?? then, relayed: at.relayed }
      }),
  }
}

/** The states of a row an invitation renews: its machine does not let
 * this device in, or is not reached. One stopped waits for Start. */
const NOT_THERE = new Set<Link["state"]>([
  "away",
  "refused",
  "connecting",
  "signin",
])

/** How long the first answer through a relay may take: the engine dials
 * the machine first. */
const RELAY_WAIT = 15_000

/** A door's line: the name its machine says, and its host key. */
const BANDA_LINE = /^Banda on (.{1,64}) · ([\w-]{43})\s*$/u

/** What answers at `address` within `within` ms: a door, by the line it
 * says; else, where `relay` asks it, an iroh relay, well at `/healthz`
 * as relay.banda.so is (ADR 0177, decision 5), told by what answers and
 * never by a door's not answering. Both are asked at once. */
const answering = (address: string, relay: boolean, within: number) =>
  Effect.map(
    Effect.all(
      [
        isDoor(address) ? lineAt(address, within) : Effect.succeed(undefined),
        relay && RELAY.test(address)
          ? lineAt(address, within, "/healthz")
          : Effect.succeed(undefined),
      ],
      { concurrency: "unbounded" }
    ),
    ([line, health]) => ({
      line,
      relayed: !BANDA_LINE.test(line ?? "") && isWell(health),
    })
  )

/** Whether `health` is an iroh relay's word that it is well. */
const isWell = (health: string | undefined) => {
  try {
    return (JSON.parse(health ?? "") as { status?: unknown }).status === "ok"
  } catch {
    return false
  }
}
