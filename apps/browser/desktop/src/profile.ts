/**
 * The browser's profile (ADR 0013, decision 8): the Person's, where every
 * page the window shows loads. An Agent's tabs are the machine's, in its
 * Project's own profile there (ADR 0132, slice 4), and none loads here.
 * A page attaches only in it, sandboxed, with no Node and no preload but
 * the browser's own (`preload.ts`), at an address it loads. Sites see
 * Chrome; a site asks the Person before it uses the camera, the location
 * or another program, and the answer holds until Banda restarts;
 * downloads go to the Person's Downloads.
 */
import { randomUUID } from "node:crypto"
import { existsSync } from "node:fs"
import { readdir, rm } from "node:fs/promises"
import { join, parse } from "node:path"
import { fileURLToPath } from "node:url"
import {
  BROWSER_BRIDGE,
  type BrowserNews,
  type Download,
  opens,
  PARTITION,
} from "@banda/browser-pane/desktop"
import { type Ask, tellPage } from "@banda/desktop-kit"
import { Effect } from "effect"
import {
  app,
  type DownloadItem,
  type PermissionRequest,
  type Session,
  type WebContents,
  type WebPreferences,
} from "electron"
import { windowOf } from "./tabs"

/** What a site asks for, in the words of the question; the rest is no. */
const ASKED: Partial<Record<string, string>> = {
  media: "use your camera or microphone",
  geolocation: "know your location",
  notifications: "show notifications",
  "clipboard-read": "read your clipboard",
  "display-capture": "see your screen",
  midiSysex: "use your MIDI devices",
  openExternal: "open another program",
}

/** What every site may do without asking. */
const GIVEN = new Set([
  "fullscreen",
  "clipboard-sanitized-write",
  "pointerLock",
  "keyboardLock",
])

/**
 * Whether the page Banda's page attaches, as its `params` say, is the
 * browser's: in its profile, at an address it loads. `prefs` are then
 * made the browser's own; any other page does not attach.
 */
export function attaching(
  prefs: WebPreferences,
  params: Record<string, string>
): boolean {
  if (params.partition !== PARTITION || !opens(params.src ?? "")) return false
  prefs.preload = fileURLToPath(
    new URL("./browser-preload.cjs", import.meta.url)
  )
  prefs.nodeIntegration = false
  prefs.nodeIntegrationInSubFrames = false
  prefs.contextIsolation = true
  prefs.sandbox = true
  prefs.webSecurity = true
  // A page paints its own canvas, as in a browser: white unless it asks
  // for dark (#194). Transparent, it showed Banda's background under
  // black text.
  prefs.transparent = false
  return true
}

/**
 * The folder of a Project's Agents' profile, which the window kept before
 * an Agent's tabs were the machine's (ADR 0132, slice 4): Electron's for
 * `persist:agents-<project>`, the Project's id as the engine writes it.
 */
const OLD_AGENTS =
  /^agents-[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/

/**
 * Removes the Agents' profiles this window kept in its own `userData`
 * before slice 4 (#2068). No page attaches in one now and nothing makes
 * one, so each found is old. Only a folder of that exact name right in
 * `Partitions` goes, never a link; one that cannot go is said and left.
 */
export const forgetAgents = (userData: string): Effect.Effect<void> =>
  Effect.gen(function* () {
    const partitions = join(userData, "Partitions")
    const found = yield* Effect.promise(() =>
      readdir(partitions, { withFileTypes: true }).catch(() => [])
    )
    for (const each of found) {
      if (!each.isDirectory() || !OLD_AGENTS.test(each.name)) continue
      const folder = join(partitions, each.name)
      yield* Effect.tryPromise(() => rm(folder, { recursive: true })).pipe(
        Effect.catch((error) =>
          Effect.logWarning(
            `Banda did not remove an old profile of Agents at ${folder}`,
            error
          )
        )
      )
    }
  })

/**
 * Sets up `profile`, the browser's: what sites may do, and where
 * downloads go. `tell` tells every window of the downloads; `confirm`
 * asks the Person what a page would do, over the window it is in, and
 * says none where that window closed before they answered; `mine`
 * says whether a page is the Person's alone, no Agent's reach.
 */
export function keepProfile(
  profile: Session,
  tell: (news: BrowserNews) => void,
  confirm: (ask: Ask, page: WebContents) => Promise<boolean | undefined>,
  mine: (page: WebContents) => boolean
): void {
  // Sites see Chrome: some, as Google's sign-in, refuse what says Electron.
  const agent = profile.getUserAgent()
  const platform = /^Mozilla\/5\.0 \([^)]*\)/.exec(agent)?.[0]
  const chrome = /Chrome\/\S+/.exec(agent)?.[0]
  if (platform && chrome) {
    profile.setUserAgent(
      `${platform} AppleWebKit/537.36 (KHTML, like Gecko) ${chrome} Safari/537.36`
    )
  }
  // The Person's answers, by site and what it asked, until Banda restarts.
  const answers = new Map<string, boolean>()
  profile.setPermissionCheckHandler(
    (_contents, permission, origin) =>
      GIVEN.has(permission) || answers.get(`${origin} ${permission}`) === true
  )
  profile.setPermissionRequestHandler(
    (contents, permission, answer, details) => {
      if (GIVEN.has(permission)) return answer(true)
      const what = ASKED[permission]
      if (!what) return answer(false)
      const site = originOf(details.requestingUrl)
      const key = `${site} ${permission}`
      const known = answers.get(key)
      if (known !== undefined) return answer(known)
      void confirm(question(site, what, details), contents).then((yes) => {
        // None, as its window closed, is no answer of the Person's: the
        // site asks again.
        if (yes !== undefined) answers.set(key, yes)
        answer(yes ?? false)
      })
    }
  )
  profile.on("will-download", (event, item, from) => {
    const url = item.getURL()
    const file = localFile(url)
    const page = mine(from) && windowOf(from)
    if (!page) return keep(tell, item)
    // The tab's Pane could not show it, and downloads it again: saved.
    const again = `${from.id} ${url}`
    const now = Date.now()
    const until = told.get(again) ?? 0
    told.delete(again)
    if (!file || until > now) {
      // A download of the Person's own tab, by the address it was asked
      // at: where the tab was given that address, its Pane puts the tab
      // back to what it showed, so Banda's next start loads it no more
      // (#3366).
      const asked = item.getURLChain()[0] ?? url
      tellPage(page, BROWSER_BRIDGE.listen, {
        kind: "downloading",
        from: from.id,
        url: asked,
      })
      return keep(tell, item)
    }
    // A local file Chromium will not show, from the Person's own tab: its
    // Pane shows it in Banda where it can, and nothing is written; where
    // it cannot, it downloads it again from the tab (#2763). Chromium may
    // have written a small file whole before a pause, so it is refused
    // here rather than held.
    event.preventDefault()
    for (const [each, by] of told) if (by <= now) told.delete(each)
    told.set(again, now + AGAIN_IN)
    tellPage(page, BROWSER_BRIDGE.listen, {
      kind: "file",
      from: from.id,
      file,
      url,
    })
  })
}

/** The local files the Person's tabs were told of, each by its tab and
 * address, until when: downloaded again from that tab by then, it is
 * saved. */
const told = new Map<string, number>()

/** How long a tab may download a local file again once it was told of
 * it, in ms. */
const AGAIN_IN = 2000

/** Saves the download `item` in the Person's Downloads: `tell` says how
 * it goes. */
function keep(tell: (news: BrowserNews) => void, item: DownloadItem): void {
  const path = free(join(app.getPath("downloads"), item.getFilename()))
  item.setSavePath(path)
  const id = randomUUID()
  const at = kept.length
  const now = () => {
    kept[at] = downloadOf(id, path, item)
    tell({ kind: "downloads", downloads: kept })
  }
  // Chromium says it on every piece received: the row hears it at most
  // a few times a second, and always at the end.
  let last = 0
  now()
  item.on("updated", () => {
    if (Date.now() - last < TELL_EVERY) return
    last = Date.now()
    now()
  })
  item.once("done", now)
}

/** The path of a `file:` address; none for any other. */
function localFile(url: string): string | undefined {
  if (!url.startsWith("file:")) return undefined
  try {
    return fileURLToPath(url)
  } catch {
    return undefined
  }
}

/** This run's downloads, the latest last: the one list, which each window
 * shows, and whose files alone Banda shows in their folder. */
export const downloads = (): readonly Download[] => kept
const kept: Download[] = []

/** How often a running download is told of, in ms. */
const TELL_EVERY = 250

function downloadOf(id: string, path: string, item: DownloadItem): Download {
  const state = item.getState()
  return {
    id,
    name: parse(path).base,
    path,
    received: item.getReceivedBytes(),
    total: item.getTotalBytes(),
    state:
      state === "completed"
        ? "done"
        : state === "progressing"
          ? "running"
          : "failed",
  }
}

/** What a site's request asks the Person. */
function question(site: string, what: string, details: PermissionRequest): Ask {
  const external =
    "externalURL" in details ? String(details.externalURL ?? "") : ""
  return {
    message: `${site} wants to ${what}.`,
    detail: external,
    yes: "Allow",
    no: "Block",
  }
}

function originOf(url: string): string {
  try {
    return new URL(url).origin
  } catch {
    return url
  }
}

/** `path`, or `name (2).ext` and on, for a file not there yet. */
function free(path: string): string {
  const { dir, name, ext } = parse(path)
  let candidate = path
  for (let n = 2; existsSync(candidate); n++) {
    candidate = join(dir, `${name} (${n})${ext}`)
  }
  return candidate
}
