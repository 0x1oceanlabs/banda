import { type Engine, Lost, type Status } from "@banda/contract"
import { renderToStaticMarkup } from "react-dom/server"
import { afterEach, expect, test, vi } from "vitest"
import {
  bytesBy,
  fileMint,
  onRestart,
  readsTokensOf,
  relayBytesFrom,
  renewing,
  useFileUrl,
} from "./use-file-url"

afterEach(() => void vi.useRealTimers())

// This device names a URL as the desktop does, on its own hosts.
bytesBy(
  (token, use, machine) =>
    `app://${use === "page" ? "preview" : "files"}/${machine === null ? "" : `${machine}/`}${token}`
)

/** A session whose engine gives `token` for any path but one that ends in
 * `.secret`, and says each status it is `said` to. */
function session(token = "a5e") {
  const watchers = new Set<(status: Status) => void>()
  let status: Status = { state: "connecting" }
  const call = vi.fn<
    (method: string, params: { path: string }, at: object) => Promise<object>
  >(async (_method, params) => {
    if (params.path.endsWith(".secret")) throw new Error("refused")
    return { token, until: 0 }
  })
  const engine: Engine = {
    call,
    in: (copy: string | undefined) =>
      copy === undefined
        ? engine
        : {
            ...engine,
            call: (method: string, params: { path: string }, at: object) =>
              call(method, params, { ...at, copy }),
          },
    get status() {
      return status
    },
    watch: (watcher: (status: Status) => void) => {
      watchers.add(watcher)
      watcher(status)
      return () => watchers.delete(watcher)
    },
  } as unknown as Engine
  const said = (now: Status) => {
    status = now
    for (const watcher of watchers) watcher(now)
  }
  return { engine, call, said }
}

/** What a Pane on `engine` gets for `path`, drawn as text. */
function Url({ engine, path }: { engine: Engine; path: string | null }) {
  return <>{String(useFileUrl(engine, "p", path))}</>
}
const urlOf = (engine: Engine, path: string | null) =>
  renderToStaticMarkup(<Url engine={engine} path={path} />)

test("a session this device does not read gets no URL and asks its engine nothing, as with no desktop", () => {
  const { engine, call } = session()
  expect(fileMint(engine, "p")).toBeNull()
  expect(urlOf(engine, "/tmp/shot.png")).toBe("null")
  expect(urlOf(engine, "notes.md")).toBe("null")
  expect(call).not.toHaveBeenCalled()
})

test("the window's own session asks its engine for a token in the Pane's Project, and the URL names it on the host its use is served by", async () => {
  const { engine, call } = session()
  relayBytesFrom(engine)
  const file = fileMint(engine, "p")!
  expect(await file("notes.md")).toBe("app://files/a5e")
  expect(call).toHaveBeenLastCalledWith(
    "bytes.issue",
    { path: "notes.md", use: "file" },
    { project: "p" }
  )
  expect(await fileMint(engine, "q", "page")!("/site/index.html")).toBe(
    "app://preview/a5e"
  )
  expect(call).toHaveBeenLastCalledWith(
    "bytes.issue",
    { path: "/site/index.html", use: "page" },
    { project: "q" }
  )
  expect(await fileMint(engine, "p", "media")!("clip.webm")).toBe(
    "app://files/a5e"
  )
  // A refusal is no URL.
  expect(await file("keys.secret")).toBeNull()
  // Asked for while drawn; nothing for no file.
  expect(urlOf(engine, "/tmp/shot.png")).toBe("undefined")
  expect(urlOf(engine, null)).toBe("null")
})

test("another machine's session asks its own engine, and the URL names that machine for the desktop to relay to (ADR 0106, step 4c)", async () => {
  const { engine, call } = session()
  relayBytesFrom(engine, "arc")
  expect(await fileMint(engine, "p", "media")!("shot.png")).toBe(
    "app://files/arc/a5e"
  )
  expect(call).toHaveBeenLastCalledWith(
    "bytes.issue",
    { path: "shot.png", use: "media" },
    { project: "p" }
  )
  expect(await fileMint(engine, "p", "page")!("index.html")).toBe(
    "app://preview/arc/a5e"
  )
})

test("a Copy's view is its session: the URL names that machine, and the engine is asked in the Copy (#3349)", async () => {
  const { engine, call } = session()
  const there = engine.in("quiet-sounds-3f2a")
  expect(fileMint(there, "p", "media")).toBeNull()
  relayBytesFrom(engine, "arc")
  expect(await fileMint(there, "p", "media")!("shot.png")).toBe(
    "app://files/arc/a5e"
  )
  expect(call).toHaveBeenLastCalledWith(
    "bytes.issue",
    { path: "shot.png", use: "media" },
    { project: "p", copy: "quiet-sounds-3f2a" }
  )
  expect(readsTokensOf(there)).toBe(true)
})

test("a restart of the engine is heard once its boot changes, not as it first opens or comes back from a break", () => {
  const { engine, said } = session()
  const heard = vi.fn()
  const stop = onRestart(engine, heard)
  const open = (boot: string): Status => ({
    state: "open",
    engine: "banda",
    modules: [],
    boot,
  })
  said(open("one"))
  said({ state: "lost", retryIn: 100 })
  said(open("one"))
  expect(heard).not.toHaveBeenCalled()
  said({ state: "lost", retryIn: 100 })
  said(open("two"))
  expect(heard).toHaveBeenCalledTimes(1)
  stop()
  said(open("three"))
  expect(heard).toHaveBeenCalledTimes(1)
})

test("an address is asked for again before its hour ends, and soon after a sleep that outlived it, in which no timer ran (#3856)", () => {
  const MINUTE = 60_000
  vi.useFakeTimers()
  const ask = vi.fn(async () => {})
  const stop = renewing(ask)
  expect(ask).toHaveBeenCalledTimes(1)
  vi.advanceTimersByTime(49 * MINUTE)
  expect(ask).toHaveBeenCalledTimes(1)
  vi.advanceTimersByTime(MINUTE)
  expect(ask).toHaveBeenCalledTimes(2)
  // Asleep for the night: the clock goes on, the timers do not.
  vi.setSystemTime(Date.now() + 8 * 60 * MINUTE)
  expect(ask).toHaveBeenCalledTimes(2)
  vi.advanceTimersByTime(MINUTE / 2)
  expect(ask).toHaveBeenCalledTimes(3)
  stop()
  vi.advanceTimersByTime(120 * MINUTE)
  expect(ask).toHaveBeenCalledTimes(3)
})

test("an ask with no answer, as just after a sleep, is asked again at the next look; so is one once the clock was set back", async () => {
  vi.useFakeTimers()
  const ask = vi.fn(async () => {})
  ask.mockRejectedValueOnce(new Lost())
  const stop = renewing(ask)
  await vi.advanceTimersByTimeAsync(30_000)
  expect(ask).toHaveBeenCalledTimes(2)
  await vi.advanceTimersByTimeAsync(30_000)
  expect(ask).toHaveBeenCalledTimes(2)
  vi.setSystemTime(Date.now() - 3 * 60 * 60_000)
  await vi.advanceTimersByTimeAsync(30_000)
  expect(ask).toHaveBeenCalledTimes(3)
  stop()
})

test("a link that ends is no refusal of the file", async () => {
  const { engine, call } = session()
  relayBytesFrom(engine)
  call.mockRejectedValueOnce(new Lost())
  await expect(fileMint(engine, "p")!("notes.md")).rejects.toThrow(Lost)
})
