import { bytesOf, type Engine, Refused } from "@banda/contract"
import { beforeEach, describe, expect, it } from "vitest"
import fixture from "./seal.fixture.json"
import { fileKey, forget, sayTo, sealKey } from "./seal"

const keeping = () => {
  const held = new Map<string, unknown>()
  return {
    held,
    get: async <T>(name: string) => held.get(name) as T | undefined,
    set: async (name: string, value: unknown) => void held.set(name, value),
    remove: async (name: string) => void held.delete(name),
  }
}

/** A machine that hears `network.seal_key`; one that refuses it, as a
 * desktop window's own machine does; or one not reached. */
const machine = (answers: "hears" | "refuses" | "away" = "hears") => {
  const said: unknown[] = []
  const engine = {
    command: async (method: string, params: unknown) => {
      said.push([method, params])
      if (answers === "refuses")
        throw new Refused({ code: "invalid", message: "Not at a door." })
      if (answers === "away") throw new Error("The engine went away.")
      return null
    },
  } as unknown as Engine
  return { engine, said }
}

describe("a device's seal key", () => {
  beforeEach(forget)

  it("is an X25519 key made once and kept, its private half not to be handed out", async () => {
    const kept = keeping()
    const made = await sealKey(kept)
    expect(bytesOf(made)).toHaveLength(32)
    expect(made).not.toMatch(/[+/=]/)
    forget()
    expect(await sealKey(kept)).toBe(made)
    const pair = kept.held.get("seal") as CryptoKeyPair
    expect(pair.privateKey.extractable).toBe(false)
    expect(pair.privateKey.algorithm.name).toBe("X25519")
  })

  it("is one key when two ask at once on a first start", async () => {
    const kept = keeping()
    const [one, two] = await Promise.all([sealKey(kept), sealKey(kept)])
    expect(one).toBe(two)
    forget()
    expect(await sealKey(kept)).toBe(one)
  })

  it("is said to each machine once a page, its refusal too, and again to one not reached", async () => {
    const kept = keeping()
    const [arc, own, away] = [machine(), machine("refuses"), machine("away")]
    const all = [arc.engine, own.engine, away.engine]
    // Two at once, as a page's first reaches overlap: each told once.
    await Promise.all([sayTo(all, kept), sayTo(all, kept)])
    await sayTo(all, kept)
    const seal = await sealKey(kept)
    const once = [["network.seal_key", { seal }]]
    expect(arc.said).toEqual(once)
    expect(own.said).toEqual(once)
    expect(away.said).toEqual([...once, ...once])
  })
})

describe("a file this device opens", () => {
  beforeEach(forget)

  /** The fixture's key, kept as the page keeps its own: not to be handed
   * out. */
  const keptAs = async (d: string, x: string) => {
    const key = { kty: "OKP", crv: "X25519", x }
    const privateKey = await crypto.subtle.importKey(
      "jwk",
      { ...key, d },
      { name: "X25519" },
      false,
      ["deriveBits"]
    )
    const pub = await crypto.subtle.importKey(
      "jwk",
      key,
      { name: "X25519" },
      true,
      []
    )
    const kept = keeping()
    kept.held.set("seal", { privateKey, publicKey: pub })
    return kept
  }

  it("gives the key of a file the engine sealed to it, as age opens it there", async () => {
    const kept = await keptAs(fixture.secret, fixture.public)
    expect(await fileKey(fixture.keys, kept)).toBe(fixture.fileKey)
  })

  it("gives none for a file sealed to another device, or with no key kept", async () => {
    const kept = keeping()
    await sealKey(kept)
    expect(await fileKey(fixture.keys, kept)).toBeUndefined()
    expect(await fileKey(fixture.keys, keeping())).toBeUndefined()
  })
})
