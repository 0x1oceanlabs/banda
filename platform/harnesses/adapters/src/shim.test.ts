/**
 * Banda's shim of Claude's Agent SDK (`claude-sdk.mjs`), as the carried
 * Claude Code adapter calls it once `build.mjs` has bundled it in the
 * SDK's place: here over a stand-in of the SDK.
 */
import { mkdir, mkdtemp, readdir, readFile, writeFile } from "node:fs/promises"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { afterEach, expect, test, vi } from "vitest"

/** The SDK the shim reaches, as `banda:claude-agent-sdk`: each call
 * answers what it was given. */
const sdk = vi.hoisted(() => ({
  query: vi.fn((params: unknown) => params),
  getSessionMessages: vi.fn((_id: string, options?: unknown) => options),
  resolveSettings: vi.fn((options?: unknown) => options),
  importSessionToStore: vi.fn(),
}))
vi.mock("banda:claude-agent-sdk", () => sdk)

/** The shim as the adapter's process starts with `env`: it reads its
 * environment once, as it loads. */
async function shim(env: Record<string, string>) {
  vi.resetModules()
  for (const [name, value] of Object.entries(env)) vi.stubEnv(name, value)
  return import("../claude-sdk.mjs")
}

afterEach(() => vi.unstubAllEnvs())

type Options = { sessionStore?: unknown; settingSources?: string[] }

test("with the Project's folder named, each call that takes a store gets Banda's, unless it names its own", async () => {
  const folder = await mkdtemp(join(tmpdir(), "banda-sessions-"))
  const { query, getSessionMessages } = await shim({
    BANDA_CLAUDE_SESSIONS: folder,
  })
  const asked = query({ prompt: "hi", options: { cwd: "/p" } }) as {
    options: Options
  }
  const store = asked.options.sessionStore as { append?: unknown }
  expect(typeof store?.append).toBe("function")
  expect(asked.options).toMatchObject({ cwd: "/p" })
  expect(
    (getSessionMessages("1af9c91d-1e0c-41ca-a408-b8cd95a8f4ef") as Options)
      .sessionStore
  ).toBe(store)
  const own = { append: async () => {} }
  const kept = query({ prompt: "hi", options: { sessionStore: own } }) as {
    options: Options
  }
  expect(kept.options.sessionStore).toBe(own)
})

test("a session resumed from the store is resumed in the account's own folder, where its sign-in renews", async () => {
  const folder = await mkdtemp(join(tmpdir(), "banda-sessions-"))
  const account = await mkdtemp(join(tmpdir(), "banda-account-"))
  const session = "1af9c91d-1e0c-41ca-a408-b8cd95a8f4ef"
  await mkdir(join(folder, "keys", "-p"), { recursive: true })
  await writeFile(join(folder, "keys", "-p", session), "")
  await writeFile(join(folder, `${session}.jsonl`), '{"type":"user"}\n')
  await mkdir(join(folder, session, "subagents"), { recursive: true })
  await writeFile(
    join(folder, session, "subagents%2Fagent-1.jsonl"),
    '{"type":"assistant"}\n{"type":"agent_metadata","agentType":"x"}\n'
  )
  const { query } = await shim({
    BANDA_CLAUDE_SESSIONS: folder,
    CLAUDE_CONFIG_DIR: account,
  })
  const asked = query({
    prompt: "hi",
    options: { resume: session, extraArgs: { "replay-user-messages": "" } },
  }) as { options: Options & { resume?: string; extraArgs?: object } }
  expect(asked.options.resume).toBeUndefined()
  expect(asked.options.extraArgs).toEqual({
    "replay-user-messages": "",
    resume: session,
  })
  expect(typeof asked.options.sessionStore).toBe("object")
  const there = join(account, "projects", "-p", session)
  expect(await readFile(`${there}.jsonl`, "utf8")).toBe('{"type":"user"}\n')
  expect(
    await readFile(join(there, "subagents", "agent-1.jsonl"), "utf8")
  ).toBe('{"type":"assistant"}\n')
  expect(
    JSON.parse(
      await readFile(join(there, "subagents", "agent-1.meta.json"), "utf8")
    )
  ).toEqual({ agentType: "x" })
})

test("a session not in the store yet comes into it from the account's folder, and a copy that ran ahead stays", async () => {
  const folder = await mkdtemp(join(tmpdir(), "banda-sessions-"))
  const account = await mkdtemp(join(tmpdir(), "banda-account-"))
  const session = "2bf9c91d-1e0c-41ca-a408-b8cd95a8f4ef"
  const there = join(account, "projects", "-p", session)
  await mkdir(join(there, "subagents"), { recursive: true })
  await writeFile(`${there}.jsonl`, '{"type":"user"}\n')
  await writeFile(join(there, "subagents", "agent-1.jsonl"), '{"type":"a"}\n')
  await writeFile(
    join(there, "subagents", "agent-1.meta.json"),
    '{"agentType":"x"}'
  )
  const { query } = await shim({
    BANDA_CLAUDE_SESSIONS: folder,
    CLAUDE_CONFIG_DIR: account,
  })
  query({ prompt: "hi", options: { resume: session } })
  expect(await readFile(join(folder, `${session}.jsonl`), "utf8")).toBe(
    '{"type":"user"}\n'
  )
  expect(
    await readFile(join(folder, session, "subagents%2Fagent-1.jsonl"), "utf8")
  ).toBe('{"type":"a"}\n{"agentType":"x","type":"agent_metadata"}\n')
  await readFile(join(folder, "keys", "-p", session), "utf8")
  // The account's copy ran ahead of the store's: it stays.
  await writeFile(`${there}.jsonl`, '{"type":"user"}\n{"type":"assistant"}\n')
  query({ prompt: "hi", options: { resume: session } })
  expect(await readFile(`${there}.jsonl`, "utf8")).toBe(
    '{"type":"user"}\n{"type":"assistant"}\n'
  )
})

test("a session that went on elsewhere is resumed with its turns there, however long the copy the account kept", async () => {
  const folder = await mkdtemp(join(tmpdir(), "banda-sessions-"))
  const account = await mkdtemp(join(tmpdir(), "banda-account-"))
  const session = "3bf9c91d-1e0c-41ca-a408-b8cd95a8f4ef"
  const kept = join(folder, `${session}.jsonl`)
  const there = join(account, "projects", "-p", `${session}.jsonl`)
  const said = (uuid: string) =>
    JSON.stringify({ parentUuid: "e0", uuid, type: "user" }) + "\n"
  // What Claude Code writes on its disk and gives no store, and the lines
  // it closes with, have no ID.
  const own = JSON.stringify({ type: "api-request", body: "x".repeat(999) })
  const closing = '{"type":"cost-state"}\n'
  await mkdir(join(folder, "keys", "-p"), { recursive: true })
  await writeFile(join(folder, "keys", "-p", session), "")
  await mkdir(join(account, "projects", "-p"), { recursive: true })
  const { query } = await shim({
    BANDA_CLAUDE_SESSIONS: folder,
    CLAUDE_CONFIG_DIR: account,
  })
  const resumed = async (store: string, disk: string) => {
    await writeFile(kept, store)
    await writeFile(there, disk)
    query({ prompt: "hi", options: { resume: session } })
    return readFile(there, "utf8")
  }
  const disk = `${said("e1")}${own}\n${closing}`
  // The next turn ran on another machine, or on another account.
  const on = said("e1") + said("e2")
  expect(await resumed(on, disk)).toBe(on)
  // Nothing was said elsewhere, or the last appends are on their way.
  expect(await resumed(said("e1"), disk)).toBe(disk)
  const ahead = `${said("e1")}${own}\n${said("e2")}`
  expect(await resumed(said("e1") + closing, ahead)).toBe(ahead)
  // A side chat opened during the turn wrote over what the turn had said.
  const whole = said("e1") + said("e2") + said("e3")
  expect(await resumed(whole, said("e1") + said("e3"))).toBe(whole)
  // A line cut short keeps nothing from going on.
  const cut = said("e1") + said("e2") + '{"parentUuid":"e2","uu'
  expect(await resumed(cut, disk)).toBe(on)
  // Each has what the other lacks: nothing is lost, and the
  // store's goes on.
  const [b, c] = ["b", "c"].map(
    (uuid) => JSON.stringify({ uuid, text: "a\u2028\u0431" }) + "\n"
  )
  const split = said("e1") + b
  expect(await resumed(split, said("e1") + own + "\n" + c)).toBe(c + split)
  expect(await readdir(join(account, "projects", "-p"))).toHaveLength(1)
  const torn = said("e1") + said("e2").slice(0, -9)
  expect(await resumed(on, torn)).toBe(on)
})

test("without it, the SDK is as it was", async () => {
  const { query } = await shim({ BANDA_CLAUDE_SESSIONS: "" })
  const params = { prompt: "hi", options: { cwd: "/p" } }
  expect(query(params)).toBe(params)
})

test("in a Project not trusted, the adapter's own read of the settings takes the Person's alone", async () => {
  const trusted = await shim({ BANDA_UNTRUSTED: "" })
  expect(trusted.resolveSettings({ cwd: "/p" })).toEqual({ cwd: "/p" })
  const not = await shim({ BANDA_UNTRUSTED: "1" })
  expect(not.resolveSettings({ cwd: "/p" })).toEqual({
    cwd: "/p",
    settingSources: ["user"],
  })
})
