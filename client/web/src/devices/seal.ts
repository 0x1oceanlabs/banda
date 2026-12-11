/**
 * This device's seal key (ADR 0184, decision 5): a Project's file is
 * sealed to it, beside the Person's recovery phrase, so this device opens
 * the files of every machine it reaches. It is an X25519 key made here
 * for that alone, never the key the device is known by at a door, and its
 * private half never leaves the WebCrypto store of the page that is the
 * device. The page says its public half to each machine it reaches, as
 * it first reaches it, with `network.seal_key`; the machine keeps it in
 * the network's log, which carries it to the Person's other machines.
 */
import { base64url, type Engine, Refused } from "@banda/contract"
import { inBrowser, type Kept } from "../boot/browser"

const SEAL_KEY = "seal"

/** The key's public half, read or made once a page. */
let mine: Promise<string> | undefined

/** This device's seal key, made on the first ask and kept for good: the
 * public half as base64url, as a machine reads it. Two pages that ask at
 * once on a first start make one key: the browser's lock holds the one
 * that makes it, where the browser has locks. */
export function sealKey(kept: Kept): Promise<string> {
  const readOrMake = async () => {
    let pair = await kept.get<CryptoKeyPair>(SEAL_KEY)
    if (!pair) {
      pair = (await crypto.subtle.generateKey({ name: "X25519" }, false, [
        "deriveBits",
      ])) as CryptoKeyPair
      await kept.set(SEAL_KEY, pair)
    }
    const raw = await crypto.subtle.exportKey("raw", pair.publicKey)
    return base64url(new Uint8Array(raw))
  }
  const locks = globalThis.navigator?.locks
  return (mine ??= locks
    ? locks.request("banda.seal-key", readOrMake)
    : readOrMake())
}

/** The machines told this page, or being told now. */
let told = new WeakSet<Engine>()

/** Says this device's seal key to each of `engines` not told yet this
 * page. A machine's answer, a refusal too, as its own window's machine
 * gives one that is not at a door, is its last word for the page; one
 * that was not reached is told as the page next reaches it. */
export async function sayTo(
  engines: readonly Engine[],
  kept: Kept = inBrowser()
): Promise<void> {
  const fresh = engines.filter((engine) => !told.has(engine))
  if (fresh.length === 0) return
  for (const engine of fresh) told.add(engine)
  const seal = await sealKey(kept)
  const heard = await Promise.allSettled(
    fresh.map((engine) => engine.command("network.seal_key", { seal }))
  )
  heard.forEach((one, i) => {
    if (one.status === "rejected" && !(one.reason instanceof Refused))
      told.delete(fresh[i]!)
  })
}

/** Forgets the key read and the machines told: for a test. */
export function forget(): void {
  mine = undefined
  told = new WeakSet()
}
