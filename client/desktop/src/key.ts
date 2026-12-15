/**
 * This device's key (ADR 0124, decision 5): what the window proves itself
 * with at an engine's door. An Ed25519 key in a file only its owner reads,
 * in Banda's state, as `engine.json` keeps the owner secret: not the
 * system's keychain yet, which would ask again after every update while
 * the app is signed ad hoc, and needs a secret service on Linux. Main
 * holds it and signs for the page, which never has it.
 *
 * A file that is lost, or cannot be read, is made anew: the window pairs
 * itself with its own machine again (engine.ts), so it is never locked
 * out there.
 */
import {
  createPrivateKey,
  createPublicKey,
  generateKeyPairSync,
  type KeyObject,
  sign,
} from "node:crypto"
import { mkdirSync, readFileSync, renameSync, writeFileSync } from "node:fs"
import { dirname, join } from "node:path"

/** A device's key: its public half, as an engine pairs it, and what
 * signs with the other. Both as base64url. */
export type DeviceKey = {
  readonly public: string
  readonly sign: (message: string) => string
  /** Its seed, as base64url, for this machine's engine alone: it dials
   * another machine by this key, as main speaks no iroh (ADR 0177,
   * decision 4), and holds it in memory only. Never to the page. */
  readonly seed: string
}

/** The origin of Banda's page, which a window pairs from. */
export const ORIGIN = "app://banda"
/** The Vite server's own origin, the page served for development's:
 * `server.port` in client/web's vite.config.ts, and `dev` in
 * client/desktop's package.json. */
export const DEV_ORIGIN = "http://localhost:5173"

/** Whether `message` is the `hello` a page of Banda's signs for the door
 * that proves `hostKey` (`helloMessage` in the contract), from `origin`,
 * Banda's own or the page served for development's (`WindowKey`):
 * nothing else is signed with this device's key, but its own `ask` at a
 * door (`askBy`). */
export function helloTo(
  message: string,
  hostKey: string,
  origin = ORIGIN
): boolean {
  const lines = message.split("\n")
  return (
    lines.length === 5 &&
    lines[0] === "banda-door/hello/1" &&
    lines[2] === hostKey &&
    lines[3] === origin
  )
}

/** Whether `message` is the `ask` a window of Banda's signs at a door, as
 * the device of `key` (`askMessage` in the contract; ADR 0152, decision
 * 1): from Banda's own origin, as a desktop, by this key and no other. An
 * `ask` lets nothing in by itself: the Person allows it there, or holds
 * an invitation. */
export function askBy(message: string, key: string): boolean {
  const lines = message.split("\n")
  return (
    lines.length === 7 &&
    lines[0] === "banda-door/ask/1" &&
    lines[3] === ORIGIN &&
    lines[4] === key &&
    lines[5] === "desktop"
  )
}

/** The key a window pairs by at its own machine's door, and the origin
 * its page signs its hello from. `dev`: the page served for development,
 * a device of its own origin, not this machine's own window (#3577). */
export type WindowKey = DeviceKey & {
  readonly origin: string
  readonly dev: boolean
}

/** The key a window of Banda's is paired by (ADR 0124), kept in Banda's
 * `state`. The page served for development (`dev`), of another origin,
 * pairs by a key of its own as a device of that origin
 * (#3577): it reaches its own engine so, and main reaches no other
 * machine for it. */
export const windowKey = (state: string, dev = false): WindowKey =>
  dev
    ? {
        ...deviceKey(join(state, "dev-page.key")),
        origin: DEV_ORIGIN,
        dev: true,
      }
    : { ...deviceKey(join(state, "device.key")), origin: ORIGIN, dev: false }

/** The key kept in `file`, made there where none can be read. */
export function deviceKey(file: string): DeviceKey {
  const key = kept(file) ?? made(file)
  // An Ed25519 key's JWK names its public half as the 32 bytes, base64url.
  const { x } = createPublicKey(key).export({ format: "jwk" })
  const { d } = key.export({ format: "jwk" })
  if (typeof x !== "string" || typeof d !== "string")
    throw new Error(`${file} holds no Ed25519 key.`)
  return {
    public: x,
    seed: d,
    sign: (message) =>
      sign(null, Buffer.from(message, "utf8"), key).toString("base64url"),
  }
}

function kept(file: string): KeyObject | undefined {
  try {
    const key = createPrivateKey(readFileSync(file))
    return key.asymmetricKeyType === "ed25519" ? key : undefined
  } catch {
    return undefined
  }
}

/** A new key, written whole, for its owner alone. */
function made(file: string): KeyObject {
  const { privateKey } = generateKeyPairSync("ed25519")
  try {
    mkdirSync(dirname(file), { recursive: true })
    writeFileSync(
      `${file}.new`,
      privateKey.export({ format: "pem", type: "pkcs8" }),
      { mode: 0o600 }
    )
    renameSync(`${file}.new`, file)
  } catch (error) {
    // It lasts this run: the next makes another, and pairs again.
    console.error(`banda: this device's key was not kept in ${file}`, error)
  }
  return privateKey
}
