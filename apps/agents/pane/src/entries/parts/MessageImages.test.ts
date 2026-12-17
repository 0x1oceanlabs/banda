import { type Engine, Refused } from "@banda/contract"
import type { ImageId } from "@banda/contract/agents"
import { bytesBy, relayBytesFrom } from "@banda/ui/hooks/use-file-url"
import { afterEach, expect, test, vi } from "vitest"
import { imageReader } from "./MessageImages"

// This device names a URL as a browser does at a door, and reaches only
// this machine and devbox.
bytesBy((token, _use, machine) =>
  machine === null || machine === "devbox"
    ? `https://${machine ?? "here"}/b/${token}`
    : null
)

afterEach(() => {
  vi.unstubAllGlobals()
  vi.restoreAllMocks()
})

const IMAGE = "01a26f00-0000-7000-8000-000000000001" as ImageId
const PNG = new Uint8Array([0x89, 0x50, 0x4e, 0x47])
const BASE64 = { mime: "image/png", data: "iVBORw0" }
const DATA_URL = "data:image/png;base64,iVBORw0"
/** An engine that gives a token where asked for one, base64 elsewhere. */
const tokened = ({ token }: { token?: boolean }) =>
  token ? { mime: "image/png", token: { token: "t1", until: 1 } } : BASE64

/** A session whose engine answers `agents.image` as `answer` does. */
function session(answer: (params: { token?: boolean }) => unknown) {
  const call = vi.fn(async (_method: string, params: { token?: boolean }) =>
    answer(params)
  )
  const engine = { call, in: () => engine } as unknown as Engine
  return { engine, call }
}

/** The bytes a token's URL serves, read as the page does; the `blob:`
 * URLs made and let go. */
function served() {
  const fetched = vi.fn(
    async () => new Response(PNG, { headers: { "content-type": "image/png" } })
  )
  let n = 0
  vi.stubGlobal("fetch", fetched)
  vi.spyOn(URL, "createObjectURL").mockImplementation(() => `blob:${++n}`)
  const revoked = vi.spyOn(URL, "revokeObjectURL").mockImplementation(() => {})
  return { fetched, revoked }
}

test("a session this device reads gives an image by a token, read whole once and kept while the Pane is open", async () => {
  const { fetched, revoked } = served()
  const tokens = session(tokened)
  relayBytesFrom(tokens.engine, "devbox")
  const reader = imageReader(tokens.engine, "p")
  expect(await reader.read(IMAGE)).toBe("blob:1")
  expect(tokens.call).toHaveBeenLastCalledWith(
    "agents.image",
    { image: IMAGE, token: true },
    { project: "p" }
  )
  expect(fetched).toHaveBeenCalledWith("https://devbox/b/t1", expect.anything())
  // Read again, it is the one read: its token's hour does not end it.
  expect(await reader.read(IMAGE)).toBe("blob:1")
  expect(reader.peek(IMAGE)).toBe("blob:1")
  expect(tokens.call).toHaveBeenCalledTimes(1)
  // Let go of, it may still show elsewhere in the Pane: it is revoked
  // once, as the Pane closes.
  reader.forget(IMAGE)
  expect(revoked).not.toHaveBeenCalled()
  reader.close()
  expect(revoked.mock.calls).toEqual([["blob:1"]])
  expect(reader.peek(IMAGE)).toBeUndefined()
})

test("an engine before tokens, a session this device does not read and a machine it names no URL for give base64", async () => {
  const { fetched } = served()
  const older = session(() => BASE64)
  relayBytesFrom(older.engine)
  expect(await imageReader(older.engine, "p").read(IMAGE)).toBe(DATA_URL)

  // As 0.2697 refuses the parameter it does not take.
  const strict = session(({ token }) => {
    if (!token) return BASE64
    throw new Refused({ code: "invalid", message: "It takes no `token`." })
  })
  relayBytesFrom(strict.engine)
  expect(await imageReader(strict.engine, "p").read(IMAGE)).toBe(DATA_URL)

  const unread = session(() => BASE64)
  expect(await imageReader(unread.engine, "p").read(IMAGE)).toBe(DATA_URL)
  expect(unread.call).toHaveBeenLastCalledWith(
    "agents.image",
    { image: IMAGE },
    { project: "p" }
  )

  const far = session(tokened)
  relayBytesFrom(far.engine, "laptop")
  expect(await imageReader(far.engine, "p").read(IMAGE)).toBe(DATA_URL)
  expect(fetched).not.toHaveBeenCalled()
})

test("bytes the byte host refuses are asked in base64, and bytes read as the Pane closes are let go at once", async () => {
  const { fetched, revoked } = served()
  const tokens = session(tokened)
  relayBytesFrom(tokens.engine)
  fetched.mockResolvedValueOnce(new Response(null, { status: 404 }))
  expect(await imageReader(tokens.engine, "p").read(IMAGE)).toBe(DATA_URL)

  const reader = imageReader(tokens.engine, "p")
  const reading = reader.read(IMAGE)
  reader.close()
  await expect(reading).rejects.toThrow("closed")
  expect(revoked.mock.calls).toEqual([["blob:1"]])
})
