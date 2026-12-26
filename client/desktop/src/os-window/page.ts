/**
 * The page's server: what answers `app://` in the window's own session.
 * Banda's page comes from `app://banda`, the built page's folder and
 * nothing outside it, under a policy that lets it reach the engine, its
 * own files and the frames named here; the picture Banda's glass is made
 * of comes from there too (ADR 0023, ADR 0030). Beside it are the hosts a
 * Pane shows: a file's bytes and the pages among them that run scripts,
 * sandboxed (ADR 0073, decision 5), both relayed to the engine that gave
 * their tokens, this machine's or another's (bytes.ts; ADR 0106, decision
 * 6), as a Visual's page is. The page is granted one permission: to write
 * to the clipboard.
 *
 * A part of the device's window (ADR 0089, decision 9): nothing asks it
 * anything, so it is a layer with no service, as the system's is
 * (system.ts).
 */
import { existsSync, readdirSync } from "node:fs"
import { join, resolve, sep } from "node:path"
import { pathToFileURL } from "node:url"
import { type Look as LookValue, WALLPAPER_URL } from "@banda/contract/look"
import { type Engine, HOSTS, Look } from "@banda/desktop-kit"
import { Effect, FiberSet, Layer } from "effect"
import { app, net, protocol, session } from "electron"
import { relayed } from "../bytes"
import { Hosts } from "../hosts"
import { DEV_ORIGIN } from "../key"
import { PAGE_FOLDER } from "../program"

/** The page's origin; the engine lets it in (kernel/src/api.rs, APP_ORIGIN). */
const ORIGIN = "app://banda"

/**
 * The page served for development: `page`, where the window is not
 * packaged and `page` is at the Vite server's own origin; else none, and
 * the window loads Banda's own page. Decided by the build, so a packaged
 * window ignores every variable, and only this page pairs as a device of
 * its own origin (key.ts's `windowKey`, #3577).
 */
export function devPage(
  packaged: boolean,
  page: string | undefined
): string | undefined {
  if (packaged || !page) return undefined
  return URL.parse(page)?.origin === DEV_ORIGIN ? page : undefined
}

export const DEV_PAGE = devPage(app.isPackaged, process.env.BANDA_PAGE)
/** Where the windows load the page from. */
export const PAGE = DEV_PAGE ?? `${ORIGIN}/index.html`

/** Whether `url` is of Banda's own page: only it is answered on the
 * bridge, and only its warnings are logged. */
export function fromPage(url: string): boolean {
  if (DEV_PAGE) return URL.parse(url)?.origin === DEV_ORIGIN
  return url === ORIGIN || url.startsWith(`${ORIGIN}/`)
}

/** Names `app:` to Chromium as a scheme with origins, before the app is
 * ready, as Electron asks. The page reads the byte host's ranges across
 * origins, as its CORS allows (`corsEnabled`). */
export function appScheme(): void {
  protocol.registerSchemesAsPrivileged([
    {
      scheme: "app",
      privileges: {
        standard: true,
        secure: true,
        supportFetchAPI: true,
        corsEnabled: true,
      },
    },
  ])
}

/** The page's policy, which lets it show `framed` in a frame. */
export const cspOf = (framed: readonly string[]) =>
  [
    "default-src 'self'",
    // Ghostty draws terminals from WebAssembly that ships with the page.
    "script-src 'self' 'wasm-unsafe-eval'",
    "style-src 'self' 'unsafe-inline'",
    // An extension's button shows its icon from crx:// (the browser's
    // extensions, @banda/browser-desktop); a message's picture, read
    // whole from the byte host, from its blob: URL (P4-2).
    "img-src 'self' data: blob: crx: app://files",
    "media-src 'self' app://files",
    "font-src 'self' data:",
    // The engine, and another machine's through this machine's loopback,
    // as its relay is dialled (ADR 0177); another machine's door (ADR
    // 0124, decision 4), which main lets the page reach only where this
    // device joined or is joining (`reaches`), as a policy is fixed when
    // the page loads; the page's own files, as Ghostty fetches its
    // WebAssembly; the byte host's ranges, as a PDF is read (ADR 0073,
    // decision 5), and a message's picture whole; and the host bytes go
    // up by (P4-2).
    "connect-src 'self' ws://127.0.0.1:* wss: app://files app://upload",
    // The sandbox host, whose pages a Pane shows in a frame: a Thread's
    // Visuals (ADR 0037) and a file's page, sandboxed.
    `frame-src ${framed.join(" ")}`,
    "object-src 'none'",
    "base-uri 'none'",
    "form-action 'none'",
    "frame-ancestors 'none'",
  ].join("; ")

/** The address of `frame`, none for one gone. */
const urlOf = (frame?: { readonly url: string } | null) => {
  try {
    return frame?.url
  } catch {
    return undefined
  }
}

/** Whether `url` is of a frame on one of `hosts`, as the sandbox host. */
export const framedBy = (url: string | undefined, hosts: readonly string[]) => {
  const at = url === undefined ? undefined : URL.parse(url)
  return at?.protocol === "app:" && hosts.includes(at.host)
}

/** Whether the page may open a socket at `url`: at a door of `doors`,
 * each a host with its port where it has one (`Hosts.doors`), and no
 * other. */
export const reaches = (url: string, doors: readonly string[]) => {
  const host = URL.parse(url)?.host
  return host !== undefined && doors.includes(host)
}

/** The file of the built page in `folder` that `address` asks for, its
 * index for the root; none for another host, or a path outside the
 * folder. */
export function fileOf(folder: string, address: string): string | null {
  const url = new URL(address)
  const path = resolve(folder, `.${decodeURIComponent(url.pathname)}`)
  const file = path === folder ? join(folder, "index.html") : path
  return url.host === "banda" && file.startsWith(folder + sep) ? file : null
}

/**
 * The file `address` asks for, as {@link fileOf} says it, or the same one
 * of a copy of Banda in `copies` where `folder` has it no more: the app was
 * replaced under this window, as brew does, and the page asks for a view of
 * its own build (#1721). Only what a build names by its content, under
 * `assets/`, is the same file in any copy. A copy still being made has a
 * name with a dot first (program.ts).
 */
export function fileFor(
  folder: string,
  copies: string | undefined,
  address: string
): string | null {
  const file = fileOf(folder, address)
  if (!copies || !file?.startsWith(join(folder, "assets") + sep)) return file
  if (existsSync(file) || !existsSync(copies)) return file
  const copy = readdirSync(copies)
    .filter((version) => !version.startsWith("."))
    .map((version) =>
      fileOf(join(copies, version, PAGE_FOLDER, "dist"), address)
    )
    .find((held) => held !== null && existsSync(held))
  return copy ?? file
}

/**
 * The picture Banda's glass is made of: the look's wallpaper, or its dark
 * one when `address` asks for it, and no other file, whatever the address
 * asks (ADR 0023, ADR 0030); none before the first look, or for a look
 * with no picture.
 */
export function pictureOf(
  desk: LookValue["desk"] | undefined,
  address: string
): string | undefined {
  const asked = new URL(address).searchParams.get("of")
  const pictures = [desk?.wallpaper, desk?.wallpaper_dark].flatMap((one) =>
    one ? [one.path] : []
  )
  return pictures.find((path) => path === asked) ?? pictures[0]
}

const missing = () => new Response("Not found", { status: 404 })

/** A file of the machine's, as a page may take it: never sniffed. */
async function served(
  file: string | null | undefined,
  more: Record<string, string> = {}
): Promise<Response> {
  if (!file) return missing()
  const found = await net.fetch(pathToFileURL(file).toString())
  const headers = new Headers(found.headers)
  headers.set("X-Content-Type-Options", "nosniff")
  for (const [name, value] of Object.entries(more)) headers.set(name, value)
  return new Response(found.body, { status: found.status, headers })
}

/**
 * Answers `app://` from the app's start to the end of the layer's scope:
 * the built page in `folder`, or a piece of it in one of `copies`, the
 * look's wallpaper, the byte host and the sandbox host. Electron takes a
 * handler only once the app is ready, so the layer waits for that; it is
 * built before main's first effect has run, so before the first window
 * loads its page (main.ts, `ready`).
 */
export const pageLayer = (folder: string, copies?: string) =>
  Layer.effectDiscard(
    Effect.gen(function* () {
      const look = yield* Look
      const run = yield* FiberSet.makeRuntimePromise<Engine | Hosts>()
      // The host a frame shows: the sandbox host's. The byte host serves
      // any file, so no frame shows one.
      const framedHosts = ["preview"]
      const csp = cspOf(framedHosts.map((host) => `app://${host}`))
      const doors = (yield* Hosts).doors
      const answer = (request: Request) => {
        // The hosts main relays to an engine ask it for no page.
        if (Object.hasOwn(HOSTS, new URL(request.url).host))
          return Effect.promise(() => run(relayed(request)))
        if (request.url.split("?")[0] === WALLPAPER_URL)
          return Effect.flatMap(look.current, (now) =>
            Effect.promise(() => served(pictureOf(now?.desk, request.url)))
          )
        return Effect.promise(() =>
          served(fileFor(folder, copies, request.url), {
            "Content-Security-Policy": csp,
          })
        )
      }
      yield* Effect.promise(() => app.whenReady())
      yield* Effect.acquireRelease(
        Effect.sync(() => {
          protocol.handle("app", (request) => run(answer(request)))
          // The page asks for nothing but to write to the clipboard, as
          // "Copy path" and a terminal's copy do: no camera, no
          // notifications, no location, no reading the clipboard. Its
          // system notifications go through the desktop (the notifications
          // module, `@banda/notifications-desktop`).
          session.defaultSession.setPermissionRequestHandler(
            (_contents, permission, answer) =>
              answer(permission === "clipboard-sanitized-write")
          )
          // The page's sockets at another machine's door; a sandboxed
          // page's frame, on the sandbox host, answers to its own policy. Every
          // other frame, as one the page makes at about:blank, one gone,
          // or a socket of no frame, as a worker's, is held to the list.
          session.defaultSession.webRequest.onBeforeRequest(
            { urls: ["wss://*/*"] },
            ({ url, frame }, answer) => {
              if (framedBy(urlOf(frame), framedHosts)) return answer({})
              void run(doors).then(
                (now) => answer({ cancel: !reaches(url, now) }),
                () => answer({ cancel: true })
              )
            }
          )
        }),
        () =>
          Effect.sync(() => {
            protocol.unhandle("app")
            session.defaultSession.setPermissionRequestHandler(null)
            session.defaultSession.webRequest.onBeforeRequest(null)
          })
      )
    })
  )
