/**
 * A door's address, as every client reads one: the engine's rule of it
 * (`door_parts`, platform/network) and, beside it, this machine's own
 * loopback, written here once for the window's main process, its page
 * and a browser. One list of addresses holds the
 * two alike: `platform/network/doors.json`, which the engine's test and main's
 * (client/desktop/src/hosts.test.ts) read.
 */

/** A door's address in its parts: its host as it is written, with its
 * port where it says one, then its name and its port, 443 where it says
 * none. `local` is this machine's own loopback over `http`, as a test's
 * door is served, which the engine names no door of a machine's. */
type DoorParts = {
  readonly host: string
  readonly name: string
  readonly port: number
  readonly local: boolean
}

const PLAIN = /^[A-Za-z0-9-]+$/
const LOOPBACK = "127.0.0.1"

/** `door` in its parts, where it is a door's address: `https://`, a name
 * in plain letters, digits, dots and dashes, a port in digits, and
 * nothing after; or the loopback's, over `http` with its port. */
export function doorParts(door: string): DoorParts | undefined {
  const [, scheme, host, name, digits] =
    /^(https?):\/\/(([^:/]+)(?::(\d+))?)$/.exec(door) ?? []
  if (host === undefined || name === undefined) return undefined
  const local = scheme === "http"
  if (local ? name !== LOOPBACK || digits === undefined : name.length > 253)
    return undefined
  if (!name.split(".").every((part) => PLAIN.test(part))) return undefined
  const port = digits === undefined ? 443 : Number(digits)
  return port > 0 && port <= 65535 ? { host, name, port, local } : undefined
}

/** Where the door at `door` takes a WebSocket: `wss://name[:port]/ws`,
 * and `ws:` at the loopback's; none for what is no door's address. */
export function doorSocket(door: string): string | undefined {
  const at = doorParts(door)
  return at && `${at.local ? "ws" : "wss"}://${at.host}/ws`
}

/** A door's address as a row shows it and a name is made from it: with
 * no scheme. */
export const doorWords = (door: string): string =>
  door.replace(/^https?:\/\//, "")
