import { vi } from "vitest"
// Electron's app says where downloads go.
vi.mock("electron", async () => {
  const { EventEmitter } = await import("node:events")
  const app = Object.assign(new EventEmitter(), {
    getPath: () => "/home/person/Downloads",
  })
  return { app, ipcMain: new EventEmitter() }
})
import { EventEmitter } from "node:events"
import { type BrowserNews, PARTITION } from "@banda/browser-pane/desktop"
import type { Ask } from "@banda/desktop-kit"
import type {
  BrowserWindow,
  DownloadItem,
  Session,
  WebPreferences,
} from "electron"
import { afterEach, expect, it } from "vitest"
import { attaching, downloaded, fileShown, keepProfile } from "./profile"

type Answer = (granted: boolean) => void
type Request = (
  contents: unknown,
  permission: string,
  answer: Answer,
  details: { requestingUrl: string }
) => void

/** A profile as Electron's session is, in short: what is set up in it. */
function fakeProfile() {
  let agent =
    "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) banda/0.0.0 Chrome/140.0.7339.41 Electron/45.1.0 Safari/537.36"
  const handled = new Map<string, () => Response>()
  const events = new EventEmitter()
  const set: { check?: (...args: unknown[]) => boolean; request?: Request } = {}
  const profile = {
    getUserAgent: () => agent,
    setUserAgent: (next: string) => {
      agent = next
    },
    protocol: {
      handle: (scheme: string, handler: () => Response) =>
        handled.set(scheme, handler),
    },
    setPermissionCheckHandler: (check: (...args: unknown[]) => boolean) => {
      set.check = check
    },
    setPermissionRequestHandler: (request: Request) => {
      set.request = request
    },
    on: (event: string, listener: (...args: unknown[]) => void) =>
      events.on(event, listener),
  }
  return {
    profile: profile as unknown as Session,
    agent: () => agent,
    handled,
    events,
    set,
  }
}

/** A site's request of `permission` in `fake`, answered as `asked` says. */
const ask = (
  fake: ReturnType<typeof fakeProfile>,
  permission: string,
  site = "https://a.test/page"
) =>
  new Promise<boolean>((done) =>
    fake.set.request!({}, permission, done, { requestingUrl: site })
  )

it("the browser's profile says Chrome, asks the Person once a site, and saves to their Downloads", async () => {
  const fake = fakeProfile()
  const asks: Ask[] = []
  keepProfile(
    fake.profile,
    () => null,
    async (asked) => {
      asks.push(asked)
      return true
    },
    () => true
  )

  // Sites see Chrome.
  expect(fake.agent()).toBe(
    "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0.7339.41 Safari/537.36"
  )
  // What every site may do, what none may, and what the Person is
  // asked, once a site.
  expect(await ask(fake, "fullscreen")).toBe(true)
  expect(await ask(fake, "hid")).toBe(false)
  expect(await ask(fake, "media")).toBe(true)
  expect(await ask(fake, "media")).toBe(true)
  expect(asks).toEqual([
    {
      message: "https://a.test wants to use your camera or microphone.",
      detail: "",
      yes: "Allow",
      no: "Block",
    },
  ])
  expect(fake.set.check!({}, "media", "https://a.test")).toBe(true)
  expect(fake.set.check!({}, "media", "https://b.test")).toBe(false)

  // Downloads go to the Person's Downloads.
  const item = fakeItem("https://a.test/notes.bin")
  fake.events.emit("will-download", {}, item, { id: 7 })
  expect(item.saved).toBe("/home/person/Downloads/notes.bin")
  expect(downloaded(item.saved)).toBe(true)

  // It loads the Person's files: no scheme is taken from it.
  expect(fake.handled.size).toBe(0)
})

/** A download of `url`, as Electron's item is, in short: where it was
 * saved, and what was done to it. */
function fakeItem(url: string) {
  const done: string[] = []
  const item = Object.assign(new EventEmitter(), {
    saved: "",
    done,
    getURL: () => url,
    getFilename: () => url.split("/").at(-1)!,
    setSavePath: (path: string) => (item.saved = path),
    getState: () => "progressing",
    getReceivedBytes: () => 0,
    getTotalBytes: () => 0,
    pause: () => done.push("pause"),
    resume: () => done.push("resume"),
    cancel: () => done.push("cancel"),
  })
  return item as typeof item & DownloadItem
}

/** A profile kept with `mine` as the Person's own pages, and what Banda's
 * page hears of its downloads. */
function keptWith(mine: (page: { id: number }) => boolean) {
  const fake = fakeProfile()
  const heard: BrowserNews[] = []
  const window = {
    webContents: { send: (_: string, news: BrowserNews) => heard.push(news) },
  } as unknown as BrowserWindow
  keepProfile(
    fake.profile,
    () => window,
    async () => false,
    mine
  )
  const download = (url: string, page = 7) => {
    const item = fakeItem(url)
    fake.events.emit("will-download", {}, item, { id: page })
    return item
  }
  return { heard, download }
}

/** The download the first news heard says waits for its Pane. */
const waiting = ([news]: BrowserNews[]) =>
  news?.kind === "file" ? news.download : ""

afterEach(() => {
  vi.useRealTimers()
})

it("a local file the Person's own tab downloads waits for its Pane: shown, it is not saved; not shown, it is", () => {
  const { heard, download } = keptWith(() => true)

  const shown = download("file:///home/person/code/main.ts")
  expect(shown.done).toEqual(["pause"])
  expect(heard).toEqual([
    {
      kind: "file",
      from: 7,
      file: "/home/person/code/main.ts",
      download: expect.any(String),
    },
  ])
  fileShown(waiting(heard), true)
  expect(shown.done).toEqual(["pause", "cancel"])
  // Answered once: a second answer finds it waits no more.
  fileShown(waiting(heard), false)
  expect(shown.done).toEqual(["pause", "cancel"])
  expect(heard).toHaveLength(1)

  heard.length = 0
  const kept = download("file:///home/person/code/notes.ts")
  fileShown(waiting(heard), false)
  expect(kept.done).toEqual(["pause", "resume"])
  expect(heard.map((news) => news.kind)).toEqual(["file", "download"])
  expect(downloaded(kept.saved)).toBe(true)
})

it("a local file no Pane answers for is saved, once a moment passed", () => {
  vi.useFakeTimers()
  const { heard, download } = keptWith(() => true)
  const item = download("file:///home/person/code/late.ts")
  expect(item.done).toEqual(["pause"])
  vi.advanceTimersByTime(2000)
  expect(item.done).toEqual(["pause", "resume"])
  expect(heard.map((news) => news.kind)).toEqual(["file", "download"])
})

it("no Agent's reach and no site's download asks to show a file: each is saved as it comes", () => {
  // A tab lent to a Thread, or one Banda's hands drive, is not the
  // Person's alone.
  const { heard, download } = keptWith((page) => page.id === 7)
  const lent = download("file:///home/person/code/main.ts", 8)
  // A site's download, from the Person's own tab.
  const site = download("https://a.test/main.ts")
  for (const item of [lent, site]) {
    expect(item.done).toEqual([])
    expect(downloaded(item.saved)).toBe(true)
  }
  expect(heard.map((news) => news.kind)).toEqual(["download", "download"])
})

it("a page attaches only in the browser's profile, at what it loads, kept apart from Banda", () => {
  const attach = (partition: string, src: string) => {
    const prefs: WebPreferences = { nodeIntegration: true }
    return { attached: attaching(prefs, { partition, src }), prefs }
  }
  const kept = {
    nodeIntegration: false,
    nodeIntegrationInSubFrames: false,
    contextIsolation: true,
    sandbox: true,
    webSecurity: true,
    transparent: false,
    preload: expect.stringMatching(/\/browser-preload\.cjs$/),
  }
  for (const src of [
    "https://a.test/",
    "about:blank",
    "file:///home/person/notes.html",
  ]) {
    const page = attach(PARTITION, src)
    expect(page.attached, src).toBe(true)
    expect(page.prefs).toEqual(kept)
  }
  // No other profile, and none an Agent's tab had in the window before
  // the machine had its tabs (ADR 0132, slice 4).
  for (const [partition, src] of [
    [PARTITION, "chrome://settings"],
    ["persist:other", "https://a.test/"],
    ["", "https://a.test/"],
    ["persist:agents-0199a3c4-0000-7000-8000-000000000001", "https://a.test/"],
  ] as const) {
    const refused = attach(partition, src)
    expect(refused.attached, `${partition} ${src}`).toBe(false)
    expect(refused.prefs).toEqual({ nodeIntegration: true })
  }
})
