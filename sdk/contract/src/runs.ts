/**
 * What a client takes from where it runs (P4-13, ADR 0202, decision 3):
 * a socket to the engine, the checks of a signature and an invitation,
 * random bytes, the origin its sockets come from and its build's version.
 * In a page each is the browser's own, as before; a client with no page,
 * as the phone's frame, says its own by `runsOn` before its first
 * `Engine`. The rest of the contract takes them here and nowhere else.
 */

/** A socket of text frames: as much of a `WebSocket` as a client uses. */
export type Socket = {
  send: (text: string) => void
  close: () => void
  onopen: (() => void) | null
  onmessage: ((message: { data: unknown }) => void) | null
  onclose: (() => void) | null
}

/** What a client takes from where it runs. */
export type Runs = {
  /** Opens a socket to the engine at `url`. */
  socket: (url: string) => Socket
  /** Whether `sig` is the Ed25519 signature of `message` by `publicKey`. */
  verify: (
    publicKey: Uint8Array<ArrayBuffer>,
    message: Uint8Array<ArrayBuffer>,
    sig: Uint8Array<ArrayBuffer>
  ) => Promise<boolean>
  /** The HMAC-SHA-256 of `message` under the 32 bytes of `secret`. */
  hmac: (
    secret: Uint8Array<ArrayBuffer>,
    message: Uint8Array<ArrayBuffer>
  ) => Promise<Uint8Array>
  /** `length` random bytes, as good as a secret's. */
  random: (length: number) => Uint8Array<ArrayBuffer>
  /** The origin the door hears this client's sockets from, which a
   * `hello` and an `ask` sign: the empty text where there is none. */
  origin: () => string
  /** This client's version, as its build says it (`BANDA_VERSION`); none
   * in a build by hand. */
  version: () => string | undefined
}

/** A browser's own: what a page takes, as it took them before. */
const PAGE: Runs = {
  // A `WebSocket` is one: its handlers are given more than these take.
  socket: (url) => new WebSocket(url) as unknown as Socket,
  verify: async (publicKey, message, sig) => {
    const key = await crypto.subtle.importKey(
      "raw",
      publicKey,
      "Ed25519",
      false,
      ["verify"]
    )
    return crypto.subtle.verify("Ed25519", key, sig, message)
  },
  hmac: async (secret, message) => {
    const hash = { name: "HMAC", hash: "SHA-256" }
    const key = await crypto.subtle.importKey("raw", secret, hash, false, [
      "sign",
    ])
    return new Uint8Array(await crypto.subtle.sign("HMAC", key, message))
  },
  random: (length) => crypto.getRandomValues(new Uint8Array(length)),
  origin: () => globalThis.location?.origin ?? "",
  version: () =>
    (import.meta as { env?: { BANDA_VERSION?: string } }).env?.BANDA_VERSION,
}

let runs: Runs = PAGE

/** What this client takes from where it runs now. */
export const here = (): Runs => runs

/**
 * Says what this client takes from where it runs, for each of `given`;
 * the rest stays as it was. A client with no page calls it once, before
 * its first `Engine`; it answers what puts back what was, for a test.
 */
export function runsOn(given: Partial<Runs>): () => void {
  const was = runs
  runs = { ...runs, ...given }
  return () => {
    runs = was
  }
}
