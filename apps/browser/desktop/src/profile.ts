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
import { join, parse } from "node:path"
import { fileURLToPath } from "node:url"
import {
  BROWSER_BRIDGE,
  type Download,
  opens,
  PARTITION,
} from "@banda/browser-pane/desktop"
import { type Ask, tellPage, type Window } from "@banda/desktop-kit"
import {
  app,
  type DownloadItem,
  type PermissionRequest,
  type Session,
  type WebContents,
  type WebPreferences,
} from "electron"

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
 * Sets up `profile`, the browser's: what sites may do, and where
 * downloads go. `window` hears of downloads; `confirm` asks the Person;
 * `mine` says whether a page is the Person's alone, no Agent's reach.
 */
export function keepProfile(
  profile: Session,
  window: Window["Service"]["now"],
  confirm: (ask: Ask) => Promise<boolean>,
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
    (_contents, permission, answer, details) => {
      if (GIVEN.has(permission)) return answer(true)
      const what = ASKED[permission]
      if (!what) return answer(false)
      const site = originOf(details.requestingUrl)
      const key = `${site} ${permission}`
      const known = answers.get(key)
      if (known !== undefined) return answer(known)
      void confirm(question(site, what, details)).then((yes) => {
        answers.set(key, yes)
        answer(yes)
      })
    }
  )
  // A download made again comes from no page (`downloadURL`).
  profile.on("will-download", (event, item, from?: WebContents) => {
    const url = item.getURL()
    const file = localFile(url)
    if (passing.delete(url) || !file || !from || !mine(from))
      return keep(window, item)
    // A local file Chromium will not show, from the Person's own tab: its
    // Pane shows it in Banda where it can, and nothing is written; where
    // it cannot, or no Pane answers in time, it is downloaded again and
    // saved (#2763). Chromium may have written a small file whole before
    // a pause, so it is refused here rather than held.
    event.preventDefault()
    const id = randomUUID()
    const answer = (shown: boolean) => {
      clearTimeout(late)
      asked.delete(id)
      if (shown) return
      passing.add(url)
      profile.downloadURL(url)
      // Let through once: a download that never came asks again.
      setTimeout(() => passing.delete(url), ANSWER_IN)
    }
    const late = setTimeout(() => answer(false), ANSWER_IN)
    asked.set(id, answer)
    tellPage(window()?.webContents, BROWSER_BRIDGE.listen, {
      kind: "file",
      from: from.id,
      file,
      download: id,
    })
  })
}

/** The Pane's answer to the download `id` of a local file: whether it
 * showed the file. Nothing for a download that waits no more. */
export function fileShown(id: string, shown: boolean): void {
  asked.get(id)?.(shown)
}

/** The downloads of local files that wait for their Pane's answer. */
const asked = new Map<string, (shown: boolean) => void>()

/** The local files downloaded again, as no Pane showed them: saved as
 * they come. */
const passing = new Set<string>()

/** How long a download of a local file waits for its Pane, in ms. */
const ANSWER_IN = 2000

/** Saves the download `item` in the Person's Downloads: `window` hears
 * how it goes. */
function keep(window: Window["Service"]["now"], item: DownloadItem): void {
  const path = free(join(app.getPath("downloads"), item.getFilename()))
  item.setSavePath(path)
  saved.add(path)
  const id = randomUUID()
  const tell = () =>
    tellPage(window()?.webContents, BROWSER_BRIDGE.listen, {
      kind: "download",
      download: downloadOf(id, path, item),
    })
  // Chromium says it on every piece received: the row hears it at most
  // a few times a second, and always at the end.
  let told = 0
  tell()
  item.on("updated", () => {
    if (Date.now() - told < TELL_EVERY) return
    told = Date.now()
    tell()
  })
  item.once("done", tell)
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

/** Whether Banda saved `path` this run: the only files it shows in their
 * folder. */
export function downloaded(path: string): boolean {
  return saved.has(path)
}

/** How often a running download is told of, in ms. */
const TELL_EVERY = 250

/** What Banda saved this run. */
const saved = new Set<string>()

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
