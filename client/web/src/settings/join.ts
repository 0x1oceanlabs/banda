/**
 * Add a machine by its door (ADR 0152, decisions 1 to 3): what the
 * Person gave, read as a door's address or an invitation's link, and
 * this device asking there. The page asks, as it is the page that comes
 * in at that door afterwards, from Banda's own origin; the desktop signs
 * the `ask` and keeps what the door let in (`device.hosts`).
 */
import { askAtDoor, invitationIn, type Invited } from "@banda/contract"
import type { HostEntry } from "@banda/core"
import { device } from "../boot"
import { Told } from "./machines"

/** The Person stopped the asking: nothing went wrong. */
export class Stopped extends Error {}

/** What the Person gave, as a door: its address, and the invitation its
 * link carries, where it is one. */
export type Door = { door: string; invited?: Invited }

/** `text` as a door: an `http` or `https` address with no path, and in
 * its fragment, where it has one, an invitation, `<host key>.<secret>`
 * (`devices.invite`). None for anything else, as an ssh address; and a
 * fragment that is no invitation is none either, so a link cut short
 * says so. */
export function doorIn(text: string): Door | "cut" | undefined {
  const given = text.trim()
  if (!/^https?:\/\//i.test(given)) return undefined
  let link: URL
  try {
    link = new URL(given)
  } catch {
    return undefined
  }
  if (link.pathname !== "/" || link.search !== "") return undefined
  const door = link.origin
  if (link.hash === "" || link.hash === "#") return { door }
  // Whatever else a door's address has after it was an invitation once.
  const invited = invitationIn(link.hash)
  return typeof invited === "object" ? { door, invited } : "cut"
}

/** How an asking at a door stands for Add: the machine's own name, as
 * its door says it, and the code its Person allows; none with an
 * invitation, which nobody allows. */
export type Joining = { door: string; name: string; code?: string }

/**
 * Asks at `door` for this device to be let in, and adds the machine once
 * it is: `said` hears who answered and the code to allow, and `done` the
 * entry written. It fails with Banda's words for a door that is none,
 * one that proves another key than its line or its invitation says, an
 * asking refused or out of time, and a connection lost. `stop` ends the
 * asking, which the door hears.
 */
export function join(
  { door, invited }: Door,
  said: (joining: Joining) => void
): { done: Promise<{ entry: HostEntry; name: string }>; stop: () => void } {
  let stop = () => {}
  let stopped = false
  const done = (async () => {
    const found = await device.hosts.door(door)
    if (invited && invited.hostKey !== found.hostKey)
      throw new Told(
        `${found.name} is not the machine that made this invitation.`
      )
    const { name } = found
    said({ door, name })
    const at = new URL("/ws", door)
    at.protocol = at.protocol === "https:" ? "wss:" : "ws:"
    const paired = await new Promise<{ device: string; hostKey: string }>(
      (let_in, refused) => {
        if (stopped) return refused(new Stopped())
        const end = askAtDoor(
          at.href,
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
              if (!invited) said({ door, name, code: asking.code })
            } else if (asking.state === "paired") let_in(asking)
            else if (asking.state === "refused")
              refused(new Told(`${name}: ${asking.refusal.message}`))
            else refused(new Told(`The connection to ${name} was lost.`))
          },
          invited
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
    const entry = await device.hosts.join({ door, ...paired })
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
