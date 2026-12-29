import { expect, test, vi } from "vitest"
import {
  askAtDoor,
  type Asking,
  doorIn,
  type Engine,
  Refused,
} from "@banda/contract"
import { join, Kept, KeyRefused } from "./join"

const KEY = "h".repeat(43)
const SECRET = "s".repeat(43)

// What main finds at the address: a relay that refuses this device, or a
// machine's door.
const { found, kept } = vi.hoisted(() => ({ found: vi.fn(), kept: vi.fn() }))
vi.mock("../boot", () => ({
  device: { hosts: { door: found, join: kept } },
}))
vi.mock("@banda/contract", async (real) => ({
  ...(await real<typeof import("@banda/contract")>()),
  askAtDoor: vi.fn(),
}))

test("what the Person gave is a door only as an address with no path, and its link's fragment is an invitation or the link is cut (ADR 0152, decision 3)", () => {
  // An ssh address, a name and a path are no door: Connect goes by ssh.
  for (const text of ["arc", "roma@arc", "ssh://roma@arc", "", "https://"])
    expect(doorIn(text)).toBeUndefined()
  expect(doorIn("https://arc.tail1234.ts.net/settings")).toBeUndefined()
  expect(doorIn("https://arc.tail1234.ts.net/?x=1")).toBeUndefined()
  // A door, as it is written and as a browser's address bar has it.
  for (const text of [
    "https://arc.tail1234.ts.net",
    " https://arc.tail1234.ts.net/ ",
    "HTTPS://ARC.tail1234.ts.net/#",
  ])
    expect(doorIn(text)).toEqual({ door: "https://arc.tail1234.ts.net" })
  expect(doorIn("https://arc.tail1234.ts.net:8443")).toEqual({
    door: "https://arc.tail1234.ts.net:8443",
  })
  // An invitation: the host key and the secret, as `network.invite`
  // writes them.
  expect(doorIn(`https://arc.tail1234.ts.net/#${KEY}.${SECRET}`)).toEqual({
    door: "https://arc.tail1234.ts.net",
    invited: { hostKey: KEY, secret: SECRET },
  })
  // Cut short on its way, it is no door to ask at with a code instead.
  for (const hash of [`${KEY}.${SECRET.slice(0, 20)}`, KEY, "go/thread"])
    expect(doorIn(`https://arc.tail1234.ts.net/#${hash}`)).toBe("cut")
})

test("a relay that refuses this device ends the asking in its words, with this device's key to send for its list (ADR 0177, decision 6)", async () => {
  found.mockResolvedValue({
    refused: "relay.banda.so refuses this device",
    key: "ab".repeat(32),
  })
  const said: unknown[] = []
  const { done } = join(
    {
      door: "https://relay.banda.so",
      invited: { hostKey: KEY, secret: SECRET },
    },
    (joining) => said.push(joining)
  )
  const refused = await done.catch((error: unknown) => error)
  expect(refused).toBeInstanceOf(KeyRefused)
  expect(refused).toMatchObject({
    message: "relay.banda.so refuses this device",
    key: "ab".repeat(32),
    relay: "relay.banda.so",
  })
  // Nothing was asked anywhere.
  expect(said).toEqual([])
})

/** server's door answers an asking there so, one after another. */
function answers(...said: Asking[]) {
  found.mockResolvedValue({ hostKey: KEY, name: "server", key: "k" })
  vi.mocked(askAtDoor).mockImplementation((_url, _asker, heard) => {
    queueMicrotask(() => said.forEach(heard))
    return () => {}
  })
}

/** What `join` fails with at server's door as the asking there stands so. */
async function joining(asking: Asking, engine?: Engine): Promise<unknown> {
  answers(asking)
  const door = "https://server.tail1234.ts.net"
  const invited = { hostKey: KEY, secret: SECRET }
  return join({ door, invited }, () => {}, engine).done.catch(
    (error: unknown) => error
  )
}

test("a machine this window could not come in at as its Person says why, and offers to try again only where that may help (#2771)", async () => {
  const unvouched = (error: unknown) =>
    ({ state: "kept", why: "unvouched", error }) as const
  const refused = (code: "forbidden" | "conflict" | "busy") =>
    unvouched(new Refused({ code, message: "The engine's words." }))
  const older = await joining({ state: "kept", why: "older" })
  expect(older).toBeInstanceOf(Kept)
  expect(older).toMatchObject({
    message:
      "Banda on server is too old to know who you are. Once Banda is updated there, use a new invitation.",
    again: false,
  })
  expect(await joining(refused("forbidden"))).toMatchObject({
    message:
      "This computer is not in your Banda network, so server cannot know it is you.",
    again: false,
  })
  expect(await joining(refused("conflict"))).toMatchObject({
    message:
      "Your Banda network has grown too large for server to know you by it. You can still join.",
    again: false,
  })
  // Any other refusal says why itself, and may pass.
  expect(await joining(refused("busy"))).toMatchObject({
    message: "The engine's words.",
    again: true,
  })
  // No answer, an error of no engine's, and a refusal with no words are
  // never shown as they are.
  const wordless = new Refused({ code: "internal", message: " " })
  for (const silent of [new Error("late"), new TypeError("x.y"), "", wordless])
    expect(await joining(unvouched(silent))).toMatchObject({
      message:
        "This computer’s Banda did not answer. Your invitation is still good: try again in a moment. If it stays silent, restart Banda on this computer.",
      again: true,
    })
  // An asking that ends any other way offers none of this.
  const lost = await joining({ state: "lost" })
  expect(lost).toMatchObject({ message: "The connection to server was lost." })
  expect(lost).not.toBeInstanceOf(Kept)
})

test("this window's own engine vouches for it at the door it was invited to, and none does as it joins anyway (#2771)", async () => {
  const call = vi.fn(async () => "vouched")
  const at = { nonce: "n", host_key: KEY }
  const lost = { state: "lost" } as const
  await joining(lost, { call } as unknown as Engine)
  const brings = vi.mocked(askAtDoor).mock.lastCall?.[4]
  expect(await brings?.(at)).toBe("vouched")
  expect(call).toHaveBeenCalledExactlyOnceWith("network.vouch", at, {
    once: true,
  })

  await joining(lost)
  expect(vi.mocked(askAtDoor).mock.lastCall?.[4]).toBeUndefined()
})

test("a code its Person refuses, or lets run out, adds nothing, and the next asking has a code of its own (#4669)", async () => {
  kept.mockResolvedValue({ name: "server", renewed: true })
  const door = "https://server.tail1234.ts.net"
  const codes: (string | undefined)[] = []
  const asks = (code: string, answer: Asking) => {
    answers({ state: "asked", code, until: 0, hostKey: KEY }, answer)
    return join({ door }, (said) => codes.push(said.code)).done
  }
  for (const [code, message] of [
    ["AAAA-1111", "This device was not allowed to join this machine."],
    ["BBBB-2222", "No one allowed this device in time."],
  ] as const) {
    const refusal = { code: "forbidden", message } as const
    await expect(asks(code, { state: "refused", refusal })).rejects.toThrow(
      `server: ${message}`
    )
    expect(kept).not.toHaveBeenCalled()
  }
  await asks("CCCC-3333", { state: "paired", device: "second", hostKey: KEY })
  expect(codes.filter(Boolean)).toEqual(["AAAA-1111", "BBBB-2222", "CCCC-3333"])
  expect(kept).toHaveBeenCalledExactlyOnceWith(
    expect.objectContaining({ door, device: "second", hostKey: KEY })
  )
})
