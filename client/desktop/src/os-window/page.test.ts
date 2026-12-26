import { vi } from "vitest"

/** Electron, as the page's server uses it: what handles a scheme, who
 * answers a permission, and the files fetched. */
const electron = vi.hoisted(() => {
  let ready = () => {}
  const whenReady = new Promise<void>((resolve) => {
    ready = resolve
  })
  return {
    ready,
    whenReady,
    handlers: new Map<string, (request: Request) => Promise<Response>>(),
    permission: null as
      | null
      | ((
          contents: unknown,
          permission: string,
          answer: (granted: boolean) => void
        ) => void),
    fetched: [] as string[],
    sockets: null as
      | null
      | ((
          details: { url: string; frame: { url: string } | null },
          answer: (said: { cancel?: boolean }) => void
        ) => void),
  }
})
vi.mock("electron", () => ({
  app: { isPackaged: true, whenReady: () => electron.whenReady },
  net: {
    fetch: async (url: string) => {
      electron.fetched.push(url)
      return new Response(`the bytes of ${url}`, {
        headers: { "Content-Type": "text/html" },
      })
    },
  },
  protocol: {
    handle: (
      scheme: string,
      handler: (request: Request) => Promise<Response>
    ) => electron.handlers.set(scheme, handler),
    unhandle: (scheme: string) => electron.handlers.delete(scheme),
  },
  session: {
    defaultSession: {
      setPermissionRequestHandler: (handler: typeof electron.permission) => {
        electron.permission = handler
      },
      webRequest: {
        onBeforeRequest: (
          ...given: [unknown, typeof electron.sockets] | [null]
        ) => {
          electron.sockets = given[0] === null ? null : (given[1] ?? null)
        },
      },
    },
  },
}))
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { join, sep } from "node:path"
import { pathToFileURL } from "node:url"
import { expect, it } from "@effect/vitest"
import type { Look as LookValue } from "@banda/contract/look"
import { Engine, Look } from "@banda/desktop-kit"
import { Effect, Fiber, Layer, Stream } from "effect"
import { Hosts } from "../hosts"
import { windowKey } from "../key"
import {
  cspOf,
  devPage,
  fileFor,
  fileOf,
  fromPage,
  PAGE,
  pageLayer,
  pictureOf,
  reaches,
} from "./page"

const FOLDER = join(sep, "app", "web", "dist")
const fileUrl = (path: string) => pathToFileURL(path).toString()

it("the page is the built page's folder, its index for the root, and nothing outside it", () => {
  expect(fileOf(FOLDER, "app://banda/")).toBe(join(FOLDER, "index.html"))
  expect(fileOf(FOLDER, "app://banda/index.html?x=1")).toBe(
    join(FOLDER, "index.html")
  )
  expect(fileOf(FOLDER, "app://banda/assets/a%20b.js")).toBe(
    join(FOLDER, "assets", "a b.js")
  )
  expect(fileOf(FOLDER, "app://banda/..%2F..%2Fetc/passwd")).toBeNull()
  expect(fileOf(FOLDER, "app://banda/%2e%2e%2fdist-other/x")).toBeNull()
  expect(fileOf(FOLDER, "app://other/index.html")).toBeNull()
})

it("a view of the build that ran before the app was replaced comes from that build's copy, and nothing else does", () => {
  const root = mkdtempSync(join(tmpdir(), "banda-page-copies-"))
  try {
    const write = (...path: string[]) => {
      const file = join(root, ...path)
      mkdirSync(join(file, ".."), { recursive: true })
      writeFileSync(file, "")
      return file
    }
    const folder = join(root, "app", "web", "dist")
    const copies = join(root, "engine")
    const old = ["engine", "0.4030.0", "web", "dist"]
    write("app", "web", "dist", "index.html")
    const both = write("app", "web", "dist", "assets", "both.js")
    write(...old, "assets", "both.js")
    const spend = write(...old, "assets", "Spend-old.js")
    write(...old, "old.html")
    write("engine", ".0.4031.0-x1", "web", "dist", "assets", "half.js")
    const file = (path: string) =>
      fileFor(folder, copies, `app://banda/${path}`)

    expect(file("assets/Spend-old.js")).toBe(spend)
    // The page's own goes first.
    expect(file("assets/both.js")).toBe(both)
    // What no name of its content tells apart, what no copy has, and what
    // a copy still being made has: as the page's folder says.
    for (const path of ["old.html", "assets/none.js", "assets/half.js"])
      expect(file(path)).toBe(join(folder, path))
    expect(file("assets/..%2F..%2F..%2Fsecret")).toBeNull()
    // With no copies, or none made yet.
    for (const at of [undefined, join(root, "none")])
      expect(fileFor(folder, at, "app://banda/assets/Spend-old.js")).toBe(
        join(folder, "assets", "Spend-old.js")
      )
  } finally {
    rmSync(root, { recursive: true, force: true })
  }
})

it("the glass's picture is the look's wallpaper, its dark one when asked, and no other file", () => {
  const desk = {
    wallpaper: { path: "/pictures/day.jpg" },
    wallpaper_dark: { path: "/pictures/night.jpg" },
  } as LookValue["desk"]
  const at = (of?: string) =>
    `app://banda/desk/wallpaper${of ? `?of=${encodeURIComponent(of)}` : ""}`
  expect(pictureOf(desk, at())).toBe("/pictures/day.jpg")
  expect(pictureOf(desk, at("/pictures/night.jpg"))).toBe("/pictures/night.jpg")
  expect(pictureOf(desk, at("/etc/passwd"))).toBe("/pictures/day.jpg")
  expect(pictureOf({} as LookValue["desk"], at("/etc/passwd"))).toBeUndefined()
  expect(pictureOf(undefined, at())).toBeUndefined()
})

it("only Banda's own page is the page, and a packed app loads no other", () => {
  expect(PAGE).toBe("app://banda/index.html")
  expect(fromPage("app://banda")).toBe(true)
  expect(fromPage("app://banda/index.html#pane/p1")).toBe(true)
  expect(fromPage("app://banda.evil/index.html")).toBe(false)
  expect(fromPage("app://preview/x")).toBe(false)
  expect(fromPage("https://example.com/")).toBe(false)
})

it("only the Vite server's own page, in a window that is not packaged, is served for development: a packaged window ignores every variable", () => {
  const vite = "http://localhost:5173/"
  expect(devPage(false, vite)).toBe(vite)
  // Packaged, whatever the variable says: Banda's own page, and a key.
  expect(devPage(true, vite)).toBeUndefined()
  expect(devPage(true, "http://localhost:5174/")).toBeUndefined()
  // Another origin, though on this machine: none.
  expect(devPage(false, "http://localhost:5174/")).toBeUndefined()
  expect(devPage(false, "http://127.0.0.1:5173/")).toBeUndefined()
  expect(devPage(false, "https://localhost:5173/")).toBeUndefined()
  expect(devPage(false, "not a page")).toBeUndefined()
  expect(devPage(false, undefined)).toBeUndefined()
})

it("a packaged window pairs by its own key from Banda's own origin, whatever the variables say; the page served for development, by a key of its own from its own origin, and never by the secret", () => {
  const state = mkdtempSync(join(tmpdir(), "banda-page-key-"))
  try {
    const vite = "http://localhost:5173/"
    const packaged = windowKey(state, devPage(true, vite) !== undefined)
    expect([packaged.dev, packaged.origin]).toEqual([false, "app://banda"])
    const dev = windowKey(state, devPage(false, vite) !== undefined)
    expect([dev.dev, dev.origin]).toEqual([true, "http://localhost:5173"])
    // Another device: its own key, kept apart from the window's.
    expect(dev.public).not.toBe(packaged.public)
    expect(windowKey(state, true).public).toBe(dev.public)
  } finally {
    rmSync(state, { recursive: true, force: true })
  }
})

it("the page reaches the doors this device joined, each by its host and port, and no other", () => {
  const doors = ["arc.example.ts.net", "devbox.example.com:8443"]
  expect(reaches("wss://arc.example.ts.net/ws", doors)).toBe(true)
  expect(reaches("wss://devbox.example.com:8443/ws", doors)).toBe(true)
  expect(reaches("wss://Arc.example.ts.net:443/ws", doors)).toBe(true)
  // Another port, another name, or one under a door's name, is no door.
  expect(reaches("wss://devbox.example.com/ws", doors)).toBe(false)
  expect(reaches("wss://example.com/ws", doors)).toBe(false)
  expect(reaches("wss://x.arc.example.ts.net/ws", doors)).toBe(false)
  expect(reaches("wss://arc.example.ts.net/ws", [])).toBe(false)
  expect(reaches("not a url", doors)).toBe(false)
})

it("the page's policy frames the hosts it is given and no other", () => {
  const policy = cspOf(["app://preview"])
  expect(policy).toContain("frame-src app://preview;")
  expect(policy).toContain("default-src 'self'")
  expect(policy).toContain("frame-ancestors 'none'")
})

/** Whether the doors the page may reach fail to be read. */
let doorsFail = false

/** A look with `wallpaper`, and no engine or other machine to ask. */
const services = (wallpaper: string | null) =>
  Layer.mergeAll(
    Layer.succeed(Look)({
      current: Effect.succeed(
        wallpaper === null
          ? null
          : ({ desk: { wallpaper: { path: wallpaper } } } as LookValue)
      ),
      changes: Stream.empty,
    }),
    Layer.succeed(Engine)({} as Engine["Service"]),
    Layer.succeed(Hosts)({
      doors: Effect.suspend(() =>
        doorsFail
          ? Effect.die("no list")
          : Effect.succeed(["arc.example.ts.net"])
      ),
    } as unknown as Hosts["Service"])
  )

const ask = (url: string) => {
  const handler = electron.handlers.get("app")
  if (!handler) throw new Error("nothing answers app://")
  return Effect.promise(() => handler(new Request(url)))
}

it.live(
  "app:// is answered once the app is ready, and until main's runtime is disposed",
  () =>
    Effect.gen(function* () {
      const layer = pageLayer(FOLDER).pipe(
        Layer.provide(services("/pictures/day.jpg"))
      )
      const built = yield* Effect.forkChild(
        Effect.gen(function* () {
          // The page, under its policy, never sniffed.
          const page = yield* ask("app://banda/index.html")
          expect(yield* Effect.promise(() => page.text())).toBe(
            `the bytes of ${fileUrl(join(FOLDER, "index.html"))}`
          )
          expect(page.headers.get("X-Content-Type-Options")).toBe("nosniff")
          expect(page.headers.get("Content-Security-Policy")).toContain(
            "frame-src app://preview;"
          )
          // Nothing outside its folder.
          const outside = yield* ask("app://banda/..%2F..%2Fetc/passwd")
          expect(outside.status).toBe(404)
          // The wallpaper, with no policy of the page's.
          const picture = yield* ask(
            "app://banda/desk/wallpaper?of=%2Fetc%2Fpasswd"
          )
          expect(yield* Effect.promise(() => picture.text())).toBe(
            `the bytes of ${fileUrl("/pictures/day.jpg")}`
          )
          expect(picture.headers.get("X-Content-Type-Options")).toBe("nosniff")
          expect(picture.headers.get("Content-Security-Policy")).toBeNull()
          // The page may write to the clipboard, and nothing else.
          const granted = (permission: string) => {
            let said: boolean | undefined
            electron.permission?.(null, permission, (yes) => {
              said = yes
            })
            return said
          }
          expect(granted("clipboard-sanitized-write")).toBe(true)
          expect(granted("clipboard-read")).toBe(false)
          expect(granted("notifications")).toBe(false)
          expect(granted("media")).toBe(false)
          // The page's sockets reach the doors joined and no other; a
          // sandboxed page's frame answers to its own policy.
          const cancelled = (url: string, frame: string | null) =>
            Effect.promise(
              () =>
                new Promise<boolean | undefined>((said) =>
                  electron.sockets?.(
                    { url, frame: frame === null ? null : { url: frame } },
                    ({ cancel }) => said(cancel)
                  )
                )
            )
          const atPage = "app://banda/index.html"
          expect(yield* cancelled("wss://arc.example.ts.net/ws", atPage)).toBe(
            false
          )
          expect(yield* cancelled("wss://example.com/ws", atPage)).toBe(true)
          // A socket of no frame, as a worker's, is the page's too; and
          // so is one of a frame the page makes at about:blank.
          expect(yield* cancelled("wss://example.com/ws", null)).toBe(true)
          expect(yield* cancelled("wss://example.com/ws", "about:blank")).toBe(
            true
          )
          // With no list to read, nothing is reached.
          doorsFail = true
          expect(yield* cancelled("wss://arc.example.ts.net/ws", atPage)).toBe(
            true
          )
          doorsFail = false
          expect(
            yield* cancelled("wss://example.com/ws", "app://preview/t0k3n")
          ).toBeUndefined()
        }).pipe(Effect.provide(layer))
      )
      // Electron takes a handler only once the app is ready.
      yield* Effect.sleep("20 millis")
      expect(electron.handlers.has("app")).toBe(false)
      expect(electron.permission).toBeNull()
      expect(electron.sockets).toBeNull()
      electron.ready()
      yield* Fiber.join(built)
      expect(electron.handlers.has("app")).toBe(false)
      expect(electron.permission).toBeNull()
      expect(electron.sockets).toBeNull()
      expect(electron.fetched).toEqual([
        fileUrl(join(FOLDER, "index.html")),
        fileUrl("/pictures/day.jpg"),
      ])
    })
)

it.live("before the first look there is no wallpaper", () =>
  Effect.gen(function* () {
    const picture = yield* ask("app://banda/desk/wallpaper")
    expect(picture.status).toBe(404)
  }).pipe(Effect.provide(pageLayer(FOLDER).pipe(Layer.provide(services(null)))))
)
