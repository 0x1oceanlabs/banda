import { type Engine, Refused } from "@banda/contract"
import { bytesBy, relayBytesFrom } from "@banda/ui/hooks/use-file-url"
import { afterEach, expect, test, vi } from "vitest"
import { bytesOf } from "./upload"

// This device names a URL as a browser does at a door.
bytesBy((token, use, machine) =>
  machine === null
    ? `https://here/${use === "upload" ? "u" : "b"}/${token}`
    : null
)

// A data URL as the page makes one, with no FileReader in Node.
vi.mock("./images", () => ({
  base64Of: (url: string) => url.slice(url.indexOf(",") + 1),
  dataUrl: async (file: Blob) =>
    `data:${file.type};base64,${Buffer.from(await file.arrayBuffer()).toString("base64")}`,
}))

afterEach(() => vi.unstubAllGlobals())

const FILE = new Blob(["a long text"], { type: "text/plain" })
const BASE64 = { data: "YSBsb25nIHRleHQ=" }

/** A session whose engine answers `agents.upload` as `answer` does. */
function session(answer: () => unknown) {
  const call = vi.fn(async () => answer())
  const engine = { call, in: () => engine } as unknown as Engine
  return { engine, call }
}

/** The byte host, answering each PUT `status`. */
function host(status = 204) {
  const sent = vi.fn(async () => new Response(null, { status }))
  vi.stubGlobal("fetch", sent)
  return sent
}

test("bytes go up by a token the engine gives for at most their size, and the command takes the token", async () => {
  const sent = host()
  const { engine, call } = session(() => ({ token: "t1", until: 1 }))
  relayBytesFrom(engine)
  expect(await bytesOf(engine, "p", "keep", FILE)).toEqual({ bytes: "t1" })
  expect(call).toHaveBeenCalledWith(
    "agents.upload",
    { use: "keep", size: FILE.size },
    { project: "p", once: true }
  )
  expect(sent).toHaveBeenCalledWith(
    "https://here/u/t1",
    expect.objectContaining({ method: "PUT", body: FILE })
  )
})

test("an engine before agents.upload, and a session this device does not read, take base64", async () => {
  const sent = host()
  // As an engine names it, and as a newer window says it.
  for (const refusal of [
    {
      code: "invalid",
      message: 'There is no method "agents.upload".',
      unknown: "agents.upload",
    },
    { code: "invalid", message: "Update Banda.", unknown: "agents.upload" },
  ] as const) {
    const older = session(() => {
      throw new Refused(refusal)
    })
    relayBytesFrom(older.engine)
    expect(await bytesOf(older.engine, "p", "keep", FILE)).toEqual(BASE64)
    // It is not asked again.
    expect(await bytesOf(older.engine, "p", "keep", FILE)).toEqual(BASE64)
    expect(older.call).toHaveBeenCalledTimes(1)
  }

  const unread = session(() => ({ token: "t1", until: 1 }))
  expect(await bytesOf(unread.engine, "p", "keep", FILE)).toEqual(BASE64)
  expect(unread.call).not.toHaveBeenCalled()
  expect(sent).not.toHaveBeenCalled()
})

test("a refusal of the engine's, and bytes the byte host refuses, fail the add", async () => {
  const sent = host(413)
  const large = session(() => {
    throw new Refused({
      code: "invalid",
      message: "A file can be at most 20 MB.",
    })
  })
  relayBytesFrom(large.engine)
  await expect(bytesOf(large.engine, "p", "keep", FILE)).rejects.toThrow(
    "20 MB"
  )

  const given = session(() => ({ token: "t1", until: 1 }))
  relayBytesFrom(given.engine)
  await expect(bytesOf(given.engine, "p", "keep", FILE)).rejects.toThrow("413")
  expect(sent).toHaveBeenCalledTimes(1)
})
