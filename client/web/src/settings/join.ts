/**
 * Add a machine by its door (ADR 0152, decisions 1 to 3): what the
 * Person gave, read as a door's address or an invitation's link, and
 * this device asking there. The page asks, as it is the page that comes
 * in at that door afterwards, from Banda's own origin; the desktop signs
 * the `ask` and keeps what the door let in (`device.hosts`).
 */
import {
  askAtDoor,
  type Asking,
  type Door,
  type Engine,
  Refused,
} from "@banda/contract"
import { doorSocket, type Joined } from "@banda/core"
import { device } from "../boot"
import { Told } from "./machines"

/** The Person stopped the asking: nothing went wrong. */
export class Stopped extends Error {}

/** The relay of an invitation's link refuses this device, in its words:
 * `key` is this device's, in the hex the relay's list takes. */
export class KeyRefused extends Told {
  readonly key: string
  readonly relay: string
  constructor(words: string, key: string, relay: string) {
    super(words)
    this.key = key
    this.relay = relay
  }
}

/** This window could not bring its Person's network to the machine `name`
 * it was invited to, so nothing was asked there and the invitation is as
 * it was (#2771): in words for the Person, who may join all the same. A
 * link does not say whether it is for a device of the Person's own, whom
 * that machine knows by it alone, so the words hold for both. */
export class Kept extends Told {
  readonly name: string
  /** The same may work in a moment. */
  readonly again: boolean
  constructor(name: string, words: string, again = false) {
    super(words)
    this.name = name
    this.again = again
  }
}

/** Why nothing was asked of the machine `name`. */
function keptBy(
  asking: Extract<Asking, { state: "kept" }>,
  name: string
): Kept {
  if (asking.why === "older")
    return new Kept(
      name,
      `Banda on ${name} is too old to know who you are. Once Banda is updated there, use a new invitation.`
    )
  const { error } = asking
  const code = error instanceof Refused ? error.refusal.code : undefined
  if (code === "forbidden")
    return new Kept(
      name,
      `This computer is not in your Banda network, so ${name} cannot know it is you.`
    )
  if (code === "conflict")
    return new Kept(
      name,
      `Your Banda network has grown too large for ${name} to know you by it. You can still join.`
    )
  // One with no words is shown as no answer.
  if (error instanceof Refused && error.refusal.message.trim() !== "")
    return new Kept(name, error.refusal.message, true)
  return new Kept(
    name,
    "This computer’s Banda did not answer. Your invitation is still good: try again in a moment. If it stays silent, restart Banda on this computer.",
    true
  )
}

/** How an asking at a door stands for Add: the machine's own name, as
 * its door says it, and the code its Person allows; none with an
 * invitation, which nobody allows. */
export type Joining = {
  door: string
  name: string
  code?: string
  /** It is asked through its relay, not at its door. */
  relayed?: boolean
}

/**
 * Asks at `door` for this device to be let in, and adds the machine once
 * it is: `said` hears who answered and the code to allow, and `done` the
 * entry written. It fails with Banda's words for a door that is none,
 * one that proves another key than its line or its invitation says, an
 * asking refused or out of time, and a connection lost. By an
 * invitation, this window's own `engine` vouches that it is its Person's,
 * so they come in as themselves, or nothing is asked (`Kept`); with none
 * they come in as someone new, or by the invitation as its maker. `stop`
 * ends the asking, which the door hears.
 */
export function join(
  { door, invited }: Door,
  said: (joining: Joining) => void,
  engine?: Engine
): { done: Promise<{ entry: Joined; name: string }>; stop: () => void } {
  let stop = () => {}
  let stopped = false
  const done = (async () => {
    // A link at a relay names the key its machine is dialled by, and
    // its secret the pass the engine dials there by (#4960).
    const found = await device.hosts.door(door, invited)
    if ("refused" in found)
      throw new KeyRefused(found.refused, found.key, new URL(door).host)
    if (invited && invited.hostKey !== found.hostKey)
      throw new Told(
        `${found.name} is not the machine that made this invitation.`
      )
    const at = doorSocket(found.at ?? door)
    if (at === undefined) throw new Told("That is no door's address.")
    const { name } = found
    const relayed = found.at !== undefined
    said({ door, name, relayed })
    const paired = await new Promise<{ device: string; hostKey: string }>(
      (let_in, refused) => {
        if (stopped) return refused(new Stopped())
        const end = askAtDoor(
          at,
          {
            key: found.key,
            sign: device.hosts.ask,
            name: found.device,
            kind: "desktop",
          },
          (asking) => {
            if (asking.state === "asked") {
              // What its line said is what its door must prove.
              if (asking.hostKey !== found.hostKey) {
                end()
                return refused(
                  new Told(`${name}'s door proves another key than it says.`)
                )
              }
              if (!invited) said({ door, name, code: asking.code, relayed })
            } else if (asking.state === "paired") let_in(asking)
            else if (asking.state === "refused")
              refused(new Told(`${name}: ${asking.refusal.message}`))
            else if (asking.state === "kept") refused(keptBy(asking, name))
            else refused(new Told(`The connection to ${name} was lost.`))
          },
          invited,
          engine && ((at) => engine.call("network.vouch", at, { once: true }))
        )
        stop = () => {
          end()
          refused(new Stopped())
        }
      }
    )
    if (paired.hostKey !== found.hostKey)
      throw new Told(`${name}'s door proves another key than it says.`)
    // Stopped as the door answered: nothing is added behind the Person.
    if (stopped) throw new Stopped()
    const entry = await device.hosts.join({ name, door, ...paired })
    return { entry, name }
  })()
  return {
    done,
    stop: () => {
      stopped = true
      stop()
    },
  }
}
