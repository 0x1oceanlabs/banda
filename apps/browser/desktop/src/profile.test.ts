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
import {
  chmodSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readdirSync,
  rmSync,
  symlinkSync,
  writeFileSync,
} from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { type BrowserNews, PARTITION } from "@banda/browser-pane/desktop"
import type { Ask } from "@banda/desktop-kit"
import type { DownloadItem, Session, WebPreferences } from "electron"
import { Effect } from "effect"
import { afterEach, expect, it } from "vitest"
import {
  attaching,
  forgetAgents,
  downloads as listed,
  keepProfile,
} from "./profile"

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

/** A site's request of `permission` in `fake`, from `page`, answered as
 * `asked` says. */
const ask = (
  fake: ReturnType<typeof fakeProfile>,
  permission: string,
  page: object = {}
) =>
  new Promise<boolean>((done) =>
    fake.set.request!(page, permission, done, {
      requestingUrl: "https://a.test/page",
    })
  )

/** Whether Banda saved `path` this run. */
const downloaded = (path: string) => listed().some((each) => each.path === path)

it("the browser's profile says Chrome, asks the Person once a site, and saves to their Downloads", async () => {
  const fake = fakeProfile()
  const asks: Ask[] = []
  keepProfile(
    fake.profile,
    () => {},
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
  // With no window to show it in, a local file is saved too.
  const local = fakeItem("file:///home/person/code/main.ts")
  fake.events.emit("will-download", { preventDefault: () => {} }, local, {
    id: 7,
  })
  expect(local.saved).toBe("/home/person/Downloads/main.ts")

  // It loads the Person's files: no scheme is taken from it.
  expect(fake.handled.size).toBe(0)
})

/** A download of `url`, as Electron's item is, in short: where it was
 * saved. `first` is the address asked, before any redirect. */
function fakeItem(url: string, first = url) {
  const item = Object.assign(new EventEmitter(), {
    saved: "",
    getURL: () => url,
    getURLChain: () => [first, url],
    getFilename: () => url.split("/").at(-1)!,
    setSavePath: (path: string) => (item.saved = path),
    getState: () => "progressing",
    getReceivedBytes: () => 0,
    getTotalBytes: () => 0,
  })
  return item as typeof item & DownloadItem
}

it("a site's question names the page it comes from, and one its window closed on is asked again (#4902)", async () => {
  const fake = fakeProfile()
  const pages: unknown[] = []
  const said: (boolean | undefined)[] = [undefined, false]
  keepProfile(
    fake.profile,
    () => {},
    async (_, page) => {
      pages.push(page)
      return said.shift()
    },
    () => true
  )
  const from = {}
  expect(await ask(fake, "geolocation", from)).toBe(false)
  expect(await ask(fake, "geolocation", from)).toBe(false)
  expect(await ask(fake, "geolocation")).toBe(false)
  expect(pages).toEqual([from, from])
})

/** A profile kept with `mine` as the Person's own pages; what every window
 * hears of its downloads, and each download of the profile's, refused or
 * saved where. What the page of the window that holds the tabs hears is
 * in `there`, with the rest where that is left out. */
function keptWith(
  mine: (page: { id: number }) => boolean,
  there?: BrowserNews[]
) {
  const fake = fakeProfile()
  const heard: BrowserNews[] = []
  const hostWebContents = {
    isDestroyed: () => false,
    send: (_: string, news: BrowserNews) => (there ?? heard).push(news),
  }
  const downloads: { url: string; refused: boolean; saved: string }[] = []
  const download = (url: string, page = 7, first = url) => {
    const item = fakeItem(url, first)
    let refused = false
    const event = { preventDefault: () => (refused = true) }
    fake.events.emit("will-download", event, item, {
      id: page,
      hostWebContents,
    })
    downloads.push({ url, refused, saved: item.saved })
  }
  keepProfile(
    fake.profile,
    (news) => heard.push(news),
    async () => false,
    mine
  )
  return { heard, downloads, download }
}

afterEach(() => {
  vi.useRealTimers()
})

it("a local file the Person's own tab would download is not saved, and its Pane hears of it; downloaded again from the tab, it is", () => {
  vi.useFakeTimers()
  const { heard, downloads, download } = keptWith(() => true)
  const url = "file:///home/person/code/main.ts"

  download(url)
  expect(downloads).toEqual([{ url, refused: true, saved: "" }])
  expect(heard).toEqual([
    { kind: "file", from: 7, file: "/home/person/code/main.ts", url },
  ])

  // The Pane could not show it, and its page downloads it again: saved.
  download(url)
  expect(downloads[1]).toEqual({
    url,
    refused: false,
    saved: "/home/person/Downloads/main.ts",
  })
  expect(downloaded(downloads[1]!.saved)).toBe(true)
  expect(heard.map((news) => news.kind)).toEqual([
    "file",
    "downloading",
    "downloads",
  ])

  // Once only, and only from that tab, and only soon after.
  download(url)
  download(url, 8)
  expect(downloads.slice(2).map((each) => each.refused)).toEqual([true, true])
  vi.advanceTimersByTime(2000)
  download(url)
  expect(downloads[4]!.refused).toBe(true)
})

it("a tab in a Pane's own window hears there of the file it asked for and of its download (#4887)", () => {
  const there: BrowserNews[] = []
  const { heard, download } = keptWith(() => true, there)
  download("file:///home/person/code/own.ts")
  download("https://a.test/site.zip")
  expect(there.map((news) => news.kind)).toEqual(["file", "downloading"])
  // Every window lists the download.
  expect(heard.map((news) => news.kind)).toEqual(["downloads"])
})

it("every window hears this run's downloads whole, those before it too, as one goes on and ends (#4902)", () => {
  vi.useFakeTimers()
  const fake = fakeProfile()
  const heard: BrowserNews[] = []
  keepProfile(
    fake.profile,
    // As it is sent: the list itself goes on.
    (news) => heard.push(structuredClone(news)),
    async () => false,
    () => false
  )
  const before = listed().length
  const save = (name: string) => {
    let state = "progressing"
    const item = Object.assign(fakeItem(`https://a.test/${name}`), {
      getState: () => state,
    })
    fake.events.emit("will-download", {}, item, { id: 7 })
    return { item, ends: () => (state = "completed") }
  }
  const now = () => {
    const news = heard.at(-1)
    return news?.kind === "downloads"
      ? news.downloads.slice(before).map(({ name, state }) => [name, state])
      : []
  }
  const first = save("one.zip")
  save("two.zip")
  expect(now()).toEqual([
    ["one.zip", "running"],
    ["two.zip", "running"],
  ])
  first.ends()
  first.item.emit("done")
  expect(now()).toEqual([
    ["one.zip", "done"],
    ["two.zip", "running"],
  ])
  // What a window that opens now reads.
  expect(heard.at(-1)).toEqual({ kind: "downloads", downloads: listed() })
})

it("no Agent's reach and no site's download is held back to show a file: each is saved as it comes, and the Person's tab hears of its own (#3366)", () => {
  // A tab lent to a Thread, or one Banda's hands drive, is not the
  // Person's alone.
  const { heard, downloads, download } = keptWith((page) => page.id === 7)
  download("file:///home/person/code/lent.ts", 8)
  // A site's download, from the Person's own tab, by its first address.
  download("https://a.test/site.ts", 7, "https://a.test/get")
  expect(downloads).toEqual([
    {
      url: "file:///home/person/code/lent.ts",
      refused: false,
      saved: "/home/person/Downloads/lent.ts",
    },
    {
      url: "https://a.test/site.ts",
      refused: false,
      saved: "/home/person/Downloads/site.ts",
    },
  ])
  expect(heard.map((news) => news.kind)).toEqual([
    "downloads",
    "downloading",
    "downloads",
  ])
  expect(heard[1]).toEqual({
    kind: "downloading",
    from: 7,
    url: "https://a.test/get",
  })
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

/** A window's `userData` with the folders `names` in its `Partitions`,
 * each with a file in it. */
function userData(...names: string[]) {
  const root = mkdtempSync(join(tmpdir(), "banda-partitions-"))
  for (const name of names) {
    mkdirSync(join(root, "Partitions", name), { recursive: true })
    writeFileSync(join(root, "Partitions", name, "Cookies"), "")
  }
  return root
}

const OLD = "agents-0199a3c4-0000-7000-8000-000000000001"

it("the Agents' old profiles go at the start, and nothing beside them", async () => {
  const root = userData(
    "browser",
    OLD,
    "agents-work",
    "agents-0199A3C4-0000-7000-8000-000000000001",
    "agents-0199a3c4-0000-7000-8000-000000000001-x"
  )
  // A link of that name to a folder outside, and a file of that name.
  const outside = userData("kept")
  const linked = "agents-0199a3c4-0000-7000-8000-000000000002"
  symlinkSync(
    join(outside, "Partitions", "kept"),
    join(root, "Partitions", linked)
  )
  writeFileSync(
    join(root, "Partitions", "agents-0199a3c4-0000-7000-8000-000000000003"),
    ""
  )
  try {
    await Effect.runPromise(forgetAgents(root))
    expect(readdirSync(join(root, "Partitions")).sort()).toEqual(
      [
        "agents-0199A3C4-0000-7000-8000-000000000001",
        "agents-0199a3c4-0000-7000-8000-000000000001-x",
        linked,
        "agents-0199a3c4-0000-7000-8000-000000000003",
        "agents-work",
        "browser",
      ].sort()
    )
    // The Person's profile is whole, and so is what the link names.
    expect(existsSync(join(root, "Partitions", "browser", "Cookies"))).toBe(
      true
    )
    expect(existsSync(join(outside, "Partitions", "kept", "Cookies"))).toBe(
      true
    )
  } finally {
    rmSync(root, { recursive: true, force: true })
    rmSync(outside, { recursive: true, force: true })
  }
})

it("with no Partitions folder the start goes on, and one that cannot go stays", async () => {
  const bare = mkdtempSync(join(tmpdir(), "banda-partitions-"))
  await Effect.runPromise(forgetAgents(bare))
  rmSync(bare, { recursive: true })

  // Root removes what it likes: only another account is held so.
  if (process.getuid?.() === 0) return
  const other = "agents-0199a3c4-0000-7000-8000-000000000004"
  const root = userData(OLD, other)
  const held = join(root, "Partitions", OLD, "Local Storage")
  mkdirSync(held)
  writeFileSync(join(held, "leveldb"), "")
  chmodSync(held, 0o500)
  try {
    await Effect.runPromise(forgetAgents(root))
    expect(existsSync(join(held, "leveldb"))).toBe(true)
    expect(existsSync(join(root, "Partitions", other))).toBe(false)
  } finally {
    chmodSync(held, 0o700)
    rmSync(root, { recursive: true, force: true })
  }
})
