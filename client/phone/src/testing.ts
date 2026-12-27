/**
 * A link with no phone under it, for the frame's tests: Node's own
 * Ed25519 and HMAC stand for the crate's, and a test plays the machine's
 * door by `heard`.
 */
import {
  createHmac,
  createPublicKey,
  generateKeyPairSync,
  type KeyObject,
  randomBytes,
  sign,
  verify,
} from "node:crypto"

import type { Heard, Native } from "./link"

/** An Ed25519 key as the door says one: its public half as base64url. */
export function keyPair(): { key: string; sign: (message: string) => string } {
  const { publicKey, privateKey } = generateKeyPairSync("ed25519")
  return {
    key: String(publicKey.export({ format: "jwk" }).x),
    sign: (message) =>
      sign(null, Buffer.from(message), privateKey).toString("base64url"),
  }
}

const publicOf = (key: string): KeyObject =>
  createPublicKey({
    key: { kty: "OKP", crv: "Ed25519", x: key },
    format: "jwk",
  })

export type Fake = Native & {
  /** Each socket opened, by its number, with what was sent on it. */
  opened: Map<
    number,
    {
      address: string
      invitation: string | null
      sent: string[]
      closed: boolean
    }
  >
  /** What the door says to a socket. */
  heard: (heard: Heard) => void
  /** Called as a socket opens or sends: a test's door answers here. */
  door: (socket: number, sent?: string) => void
}

export function fakeNative(): Fake {
  const device = keyPair()
  const kept = new Map<string, string>()
  const listeners = new Set<(heard: Heard) => void>()
  const fake: Fake = {
    opened: new Map(),
    heard: (heard) => listeners.forEach((listener) => listener(heard)),
    door: () => undefined,
    start: () => device.key,
    machine: (hostKey, relay) => `machine:${hostKey}@${relay}`,
    open: (socket, address, invitation) => {
      if (!address.startsWith("machine:")) throw new Error("no such address")
      fake.opened.set(socket, { address, invitation, sent: [], closed: false })
      queueMicrotask(() => fake.door(socket))
    },
    send: (socket, text) => {
      fake.opened.get(socket)?.sent.push(text)
      queueMicrotask(() => fake.door(socket, text))
    },
    pause: () => Promise.resolve(),
    close: (socket) => {
      const open = fake.opened.get(socket)
      if (open) open.closed = true
    },
    sign: device.sign,
    verify: (key, message, sig) =>
      verify(
        null,
        Buffer.from(message),
        publicOf(key),
        Buffer.from(sig, "base64url")
      ),
    hmac: (secret, message) =>
      createHmac("sha256", Buffer.from(secret, "base64url"))
        .update(message)
        .digest("base64url"),
    random: (length) => randomBytes(length).toString("base64url"),
    read: (name) => kept.get(name) ?? null,
    write: (name, text) => void kept.set(name, text),
    addListener: (_event, listener) => {
      listeners.add(listener)
      return { remove: () => void listeners.delete(listener) }
    },
  }
  return fake
}
