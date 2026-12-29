import { type Engine, Refused } from "@banda/contract"
import { bytesBy, relayBytesFrom } from "../hooks/use-file-url"
import { afterEach, expect, test, vi } from "vitest"
import { bytesOf, keepFile } from "./upload"

// This device names a URL as a browser does at a door.
bytesBy(
  (token, use, machine) =>
    `https://${machine ?? "here"}/${use === "upload" ? "u" : "b"}/${token}`
)

// A data URL as the page makes one, with no FileReader in Node.
vi.mock("./files", () => ({
  base64Of: (url: string) => url.slice(url.indexOf(",") + 1),
  dataUrl: async (file: Blob) =>
    `data:${file.type};base64,${Buffer.from(await file.arrayBuffer()).toString("base64")}`,
}))

afterEach(() => vi.unstubAllGlobals())

const KEEP = { method: "agents.upload", use: "keep" } as const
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
  expect(await bytesOf(engine, "p", KEEP, FILE)).toEqual({ bytes: "t1" })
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
    expect(await bytesOf(older.engine, "p", KEEP, FILE)).toEqual(BASE64)
    // It is not asked again.
    expect(await bytesOf(older.engine, "p", KEEP, FILE)).toEqual(BASE64)
    expect(older.call).toHaveBeenCalledTimes(1)
  }

  const unread = session(() => ({ token: "t1", until: 1 }))
  expect(await bytesOf(unread.engine, "p", KEEP, FILE)).toEqual(BASE64)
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
  await expect(bytesOf(large.engine, "p", KEEP, FILE)).rejects.toThrow("20 MB")

  const given = session(() => ({ token: "t1", until: 1 }))
  relayBytesFrom(given.engine)
  await expect(bytesOf(given.engine, "p", KEEP, FILE)).rejects.toThrow("413")
  expect(sent).toHaveBeenCalledTimes(1)
})

test("a dropped file is kept by bytes.keep, sent up by bytes.upload's token, and its path answered", async () => {
  const sent = host()
  const call = vi.fn(async () => ({ token: "t2", until: 1 }))
  const command = vi.fn(async () => ({ path: "/data/files/1/a.txt" }))
  const engine = { call, command, in: () => engine } as unknown as Engine
  relayBytesFrom(engine)
  const file = new File(["a long text"], "a.txt")
  expect(await keepFile(engine, "p", file)).toBe("/data/files/1/a.txt")
  expect(call).toHaveBeenCalledWith(
    "bytes.upload",
    { size: file.size },
    { project: "p", once: true }
  )
  expect(sent).toHaveBeenCalledWith(
    "https://here/u/t2",
    expect.objectContaining({ method: "PUT", body: file })
  )
  expect(command).toHaveBeenCalledWith(
    "bytes.keep",
    { name: "a.txt", bytes: "t2" },
    "p"
  )
})

test("an engine before bytes.keep keeps a dropped file by its old name, agents.keep, and sends its bytes once", async () => {
  const sent = host()
  const call = vi.fn(async (method: string) => {
    if (method === "agents.upload") return { token: "t3", until: 1 }
    throw new Refused({
      code: "invalid",
      message: `There is no method "${method}".`,
      unknown: method,
    })
  })
  const command = vi.fn(async () => ({ path: "/data/files/2/b.txt" }))
  const engine = { call, command, in: () => engine } as unknown as Engine
  relayBytesFrom(engine)
  const file = new File(["b"], "b.txt")
  expect(await keepFile(engine, "p", file)).toBe("/data/files/2/b.txt")
  expect(sent).toHaveBeenCalledTimes(1)
  expect(command).toHaveBeenCalledWith(
    "agents.keep",
    { name: "b.txt", bytes: "t3" },
    "p"
  )
})

test("a session this device sends no bytes to, of an engine before bytes.keep, keeps in base64 by agents.keep", async () => {
  const call = vi.fn()
  const command = vi.fn(async (method: string) => {
    if (method === "agents.keep") return { path: "/data/files/3/c.txt" }
    throw new Refused({
      code: "invalid",
      message: `There is no method "${method}".`,
      unknown: method,
    })
  })
  const engine = { call, command, in: () => engine } as unknown as Engine
  const file = new File(["c"], "c.txt")
  expect(await keepFile(engine, "p", file)).toBe("/data/files/3/c.txt")
  expect(call).not.toHaveBeenCalled()
  expect(command).toHaveBeenLastCalledWith(
    "agents.keep",
    { name: "c.txt", data: "Yw==" },
    "p"
  )
})

test("a remote drop sends the original File to its machine and stops on a full disk", async () => {
  const sent = host(507)
  const { engine, call } = session(() => ({ token: "remote", until: 1 }))
  relayBytesFrom(engine, "away")
  const file = new File(["video"], "clip.mp4")
  Object.defineProperty(file, "size", { value: 94_433_671 })
  await expect(keepFile(engine, "p", file)).rejects.toThrow("not enough space")
  expect(call).toHaveBeenCalledWith(
    "bytes.upload",
    { size: 94_433_671 },
    { project: "p", once: true }
  )
  expect(sent).toHaveBeenCalledWith(
    "https://away/u/remote",
    expect.objectContaining({ method: "PUT", body: file })
  )
})
