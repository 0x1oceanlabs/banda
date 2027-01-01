/**
 * Starts the real window on a throwaway machine: its own folders, and the
 * fake agent as the only Harness, so no test reaches a paid model.
 */
import { execFileSync, spawn, spawnSync } from "node:child_process"
import { once } from "node:events"
import {
  copyFileSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readdirSync,
  readFileSync,
  rmSync,
  symlinkSync,
  writeFileSync,
} from "node:fs"
import { createRequire } from "node:module"
import { createServer } from "node:http"
import type { AddressInfo } from "node:net"
import { availableParallelism, loadavg, tmpdir } from "node:os"
import { basename, dirname, join, resolve } from "node:path"
import { DatabaseSync } from "node:sqlite"
import {
  _electron as electron,
  type BrowserContext,
  chromium,
  expect,
  type ElectronApplication,
  type Locator,
  type Page,
  test,
} from "@playwright/test"
import { apart } from "../../../sdk/contract/test/built"

const repository = resolve(import.meta.dirname, "../../..")
const desktop = resolve(import.meta.dirname, "..")

/** Playwright's loader, of the Playwright that runs the tests: it holds
 * the window's `ready` back until Playwright has attached. Playwright
 * puts it first only in an Electron it finds itself. */
const loader = (() => {
  let from = createRequire(import.meta.url).resolve("@playwright/test")
  for (const name of ["playwright", "playwright-core"])
    from = createRequire(from).resolve(`${name}/package.json`)
  return join(dirname(from), "lib/server/electron/loader.js")
})()

/**
 * What `electron.launch` takes to start the window of the checkout at
 * `app`, with `args` and `env`, in a systemd unit of its own, as
 * scripts/local.sh does: so the test's window lives and dies apart from
 * the Agent running the tests (ADR 0086, decision 7). It closes once this
 * test runner has gone, however it went, since nothing else would close
 * it there. Playwright's own args come before the loader then, so main's
 * `process.argv` keeps `-r <loader>` before the app, where Playwright
 * takes out only its own; Banda reads argv only when packaged.
 */
export const inUnit = (
  app: string,
  args: string[],
  env: NodeJS.ProcessEnv
) => ({
  executablePath: join(repository, "scripts/local.sh"),
  cwd: app,
  args: ["-r", loader, app, ...args],
  env: { ...env, BANDA_LOCAL_PARENT: String(process.pid) },
})

/**
 * Whether the window runs in Chromium's sandbox, as Banda does: extensions'
 * workers need it for their APIs. CI's containers cannot give it, so there
 * it runs without, as Playwright does unless asked.
 */
/** tiling.toml in the Flow `free`, for `startWindow`'s files: a new Pane
 * opens right of the one in front, wherever it is, as the tests of the
 * keys, the mouse and the overview were written for; the row's own rules
 * have tests of their own (ADR 0102). */
export const FREE = { "config/tiling.toml": 'flow = "free"\n' }

/** tiling.toml with `widths`, the lines of its `[columns]`, for
 * `startWindow`'s files; in the Flow `free` with `flow`. */
export const widths = (widths: string, flow?: "free") => ({
  "config/tiling.toml": `${flow ? 'flow = "free"\n' : ""}[columns]\n${widths}\n`,
})

/** Whether the window runs in Chromium's sandbox: not in CI, nor where
 * the machine turns it off (devbox's env.sh sets ELECTRON_DISABLE_SANDBOX),
 * as a spec that waits for what only the sandbox gives must know (#1857). */
export const SANDBOXED =
  !process.env.CI && !process.env.ELECTRON_DISABLE_SANDBOX

/** How long a window's first `banda` call waits for its engine to say
 * where it listens, in ms: a busy runner starts it late. */
const ENGINE_UP_WITHIN = 30_000

/** How long an Agent's tool call waits for the fake agent's mcp.json, in
 * ms: its session starts a moment after its Task runs. */
const MCP_WRITTEN_WITHIN = 10_000

/** Where the editor of `composer` has its caret, in its paragraph: tiptap
 * keeps the editor on its element. Keys move the page's caret at once and
 * the editor's on the selection's news, a task later: a test polls this
 * before a key that reads the editor's caret (issue #728). */
export const editorCaret = (composer: Locator) =>
  composer.evaluate(
    (
      el: HTMLElement & {
        editor?: { state: { selection: { $head: { parentOffset: number } } } }
      }
    ) => el.editor?.state.selection.$head.parentOffset
  )

/** Whether this test's page is a browser's at a door, with no desktop. */
export const atDoor = () => test.info().project.metadata.door === true

/** The file host (`b`) or the sandbox host (`p`) main relays, or at a
 * door the door's own road of that name: where a Pane's bytes come from. */
export const hostOf = (road: "b" | "p") =>
  atDoor()
    ? new RegExp(`^http://127\\.0\\.0\\.1:\\d+/${road}/`)
    : new RegExp(`^app://${road === "b" ? "files" : "preview"}/`)

export type Window = {
  app: ElectronApplication
  page: Page
  dir: string
  /** The scale it draws at, as `startWindow` was given it. */
  scale: number
  /** The engine's pid, main's child `banda start --with-parent`, which
   * serves the engine for a checkout's window (engine.ts), and only
   * follows it where it runs as a service; none while it restarts. Main's
   * other `banda`, `status --follow`, is not it. */
  engine: () => number | undefined
  /** Runs the `banda` CLI on this window's folders; what it printed. */
  banda: (...args: string[]) => string
  /** Calls `method` as this window itself, and gives its answer: the
   * workspaces' methods read and change its own arrangement, which at a
   * door no program on the machine names (ADR 0127, decision 3; #2747). */
  asWindow: (method: string, params?: object) => Promise<unknown>
  /** The system's clipboard, as a Person's paste reads it: main's at the
   * desktop, the browser's at a door. */
  clipboard: Clipboard
  close: () => Promise<void>
}

/** What a test reads of the clipboard and puts there. */
export type Clipboard = {
  text: () => Promise<string>
  /** Its HTML, or "" with none. */
  html: () => Promise<string>
  write: (text: string) => Promise<void>
}

/** A CLI in `dir` that says it is `version`, as a Harness entry's `cli`
 * that asks for `minimum` at least. */
function fakeCli(dir: string, version: string, minimum: string): string {
  const path = join(dir, "fake-cli")
  writeFileSync(path, `#!/bin/sh\necho '${version} (Fake CLI)'\n`, {
    mode: 0o755,
  })
  const program = JSON.stringify(path)
  return `cli = { program = ${program}, variable = "FAKE_AGENT_CLI", minimum = ${JSON.stringify(minimum)} }\n`
}

/** How main's line starts, on its console, when one of the window's
 * processes went. */
const GONE = "window.ts:"

/** A file's text, empty until it is written: `expect.poll` stops at a
 * throw, so a file the next click creates is read this way. */
export const textOf = (file: string) =>
  existsSync(file) ? readFileSync(file, "utf8") : ""

/**
 * The Chromium a test's machine runs its Agents' pages in, a Visual's
 * check too (ADR 0132): Chrome for Testing's headless shell, in its
 * version's folder as Banda fetches it. A test that needs it is skipped
 * where `BANDA_CHROMIUM` names none; CI names one (`ci/chromium.sh`).
 */
export const CHROMIUM = process.env.BANDA_CHROMIUM

/** The version Banda pins of its Chromium, the name of its folder. */
const PINNED: string = JSON.parse(
  readFileSync(join(repository, "apps/browser/engine/chromium.json"), "utf8")
).version

/**
 * Gives the engine whose data is `data` BANDA_CHROMIUM's Chromium as the
 * one it fetched: `data/browser` is a folder of its own, with only that
 * version in it, linked. An engine drops what its `browser` folder holds
 * that is not its version, so it is never given a folder it did not make:
 * a link to `resolve(BANDA_CHROMIUM, "../../..")`, with
 * BANDA_CHROMIUM=/usr/bin/chromium, once gave it `/`, and it removed a
 * Person's ~/.config.
 */
export function lendChromium(data: string): void {
  const version = resolve(CHROMIUM!, "../..")
  if (basename(version) !== PINNED)
    throw new Error(
      `BANDA_CHROMIUM must be the Chromium Banda pins, <folder>/${PINNED}/<system>/<program>, as ci/chromium.sh prints it; ${CHROMIUM} is not`
    )
  mkdirSync(join(data, "browser"), { recursive: true })
  symlinkSync(version, join(data, "browser", PINNED))
}

/** The door's page from its engine socket address. */
export const doorOf = (url: string) =>
  url.replace(/^ws/, "http").replace(/\/ws$/, "/")

/** Keep the door's pictures beside the desktop's when a spec runs in both. */
function shotPath(named: string) {
  // Outside a test, as a worker's fixture, no project: as in the window.
  const door = (() => {
    try {
      return atDoor()
    } catch {
      return false
    }
  })()
  return door ? join(dirname(named), `door-${basename(named)}`) : named
}

/** Every picture of a page or of a part of it, a Locator's, is named by
 * `shotPath`: once for the worker, on their classes, so a window or a tab
 * opened later and a Locator shot by hand are too; an ElementHandle's,
 * which no spec takes, is not. */
let shotsNamed = false
function nameShots(page: Page) {
  if (shotsNamed) return
  shotsNamed = true
  type Shoots = { screenshot: (options?: { path?: string }) => unknown }
  for (const one of [page, page.locator("html")]) {
    const kind = Object.getPrototypeOf(one) as Shoots
    const shoot = kind.screenshot
    kind.screenshot = function (this: Shoots, options = {}) {
      const path = options.path && shotPath(options.path)
      return shoot.call(this, path ? { ...options, path } : options)
    }
  }
}

/** With `account`, the fake agent has one in the throwaway folders, signed
 * out. With `oldCli`, it runs a CLI that says 1.0.0 where its entry asks for
 * 2.0.0 at least. With `other`, a second fake Harness, "Other AI", is
 * listed after it. `look` and `sidebar` are the text of `look.toml` and
 * `sidebar.toml`; `files` are more, by their paths in the throwaway
 * folder. Unless `asked` is false, the first run's sharing question was
 * answered already: nothing shared. `latency` is how many ms late the
 * page hears the engine, as from a host far away (`BANDA_TEST_LATENCY`).
 * `stuck` is after how many ms of nothing said the engine says an Agent
 * stuck, instead of three minutes (`BANDA_TEST_STUCK`).
 * `env` is more of the window's environment; `dir`, the throwaway folder
 * of a window before, to open again on what it left. */
export async function startWindow({
  account = false,
  oldCli = false,
  other = false,
  look = "",
  sidebar = "",
  files = {} as Record<string, string>,
  asked = true,
  deviceScaleFactor = 1,
  latency = 0,
  stuck = 0,
  env: more = {} as Record<string, string>,
  browser = false,
  dir = mkdtempSync(join(tmpdir(), "banda-window-")),
} = {}): Promise<Window> {
  mkdirSync(join(dir, "config"), { recursive: true })
  if (browser) {
    // The window's own engine takes the Chromium as its own.
    lendChromium(join(dir, "data"))
  }
  for (const [path, text] of Object.entries(files)) {
    mkdirSync(dirname(join(dir, path)), { recursive: true })
    writeFileSync(join(dir, path), text)
  }
  // The blocker's lists: these two filters, never fetched.
  writeFileSync(join(dir, "blocker.txt"), "/banda-ad.js\n##.banda-ad\n")
  if (look) writeFileSync(join(dir, "config/look.toml"), look)
  if (sidebar) writeFileSync(join(dir, "config/sidebar.toml"), sidebar)
  if (asked && !files["config/sharing.toml"])
    writeFileSync(join(dir, "config/sharing.toml"), "problems = false\n")
  const fake = join(repository, "target/debug/banda-fake-agent")
  const home = join(dir, "fake-home")
  mkdirSync(home, { recursive: true })
  // The fake agent writes where each new session's MCP servers are, for
  // `agentCalls`.
  const mcp = `FAKE_AGENT_MCP = ${JSON.stringify(join(dir, "mcp.json"))}`
  const env = account
    ? `env = { FAKE_AGENT_HOME = ${JSON.stringify(home)}, ${mcp} }\n`
    : `env = { ${mcp} }\n`
  const cli = oldCli ? fakeCli(dir, "1.0.0", "2.0.0") : ""
  const entry = (id: string, name: string, more = "") =>
    `[[harness]]\nid = "${id}"\nname = "${name}"\ncommand = ${JSON.stringify(fake)}\n${env}${more}`
  writeFileSync(
    join(dir, "config/harnesses.toml"),
    entry("fake", "Fake AI", cli) + (other ? entry("other", "Other AI") : "")
  )
  // The test's window and `banda` are its own engine's owner's, wherever
  // the tests run: an Agent's shell hands `banda` a pass of its own.
  const outside: NodeJS.ProcessEnv = { ...process.env }
  apart(outside, join(dir, "gh"))
  const variables = {
    ...outside,
    BANDA_ROOT: join(dir, "root"),
    BANDA_DATA: join(dir, "data"),
    BANDA_STATE: join(dir, "state"),
    // Both the page at a door and a browser visiting the desktop's
    // engine need this checkout's build, wherever cargo ran (#5069).
    BANDA_PAGE_FILES: join(repository, "client/web/dist"),
    // The engine and the look read only this folder: no Omarchy, no
    // Hyprland.
    BANDA_CONFIG: join(dir, "config"),
    // Files' small pictures, kept in a throwaway cache, and none from the
    // Person's freedesktop one.
    BANDA_CACHE: join(dir, "cache"),
    BANDA_THUMBNAILS: "",
    BANDA_OMARCHY: "",
    BANDA_FONTCONFIG: "",
    HYPRLAND_INSTANCE_SIGNATURE: "",
    // Nor the desktop's wallpaper (ADR 0030).
    XDG_CURRENT_DESKTOP: "",
    BANDA_LOG: "warn",
    // A new Thread's mode follows the fence (ADR 0083): off here, so it
    // starts Supervised on the fake agent, which has no modes of its
    // own, on every machine the tests run on.
    BANDA_FENCE: "off",
    // A new Thread keeps its first message's title (ADR 0118).
    BANDA_AUTO_TITLE: "off",
    BANDA_BLOCK_LIST: join(dir, "blocker.txt"),
    // Notices go to a list the tests read, never to the Person's screen.
    BANDA_DESKTOP: "recorded",
    // A terminal runs the Person's shell: here one every machine has.
    SHELL: "/bin/sh",
    // The system's Trash is a throwaway one, as freedesktop finds it, on
    // the same disk as the throwaway Projects (ADR 0073, decision 10).
    XDG_DATA_HOME: join(dir, "xdg-data"),
    // What the engine says reaches the page this many ms late, as from a
    // host far away (`Address.latency`).
    ...(latency > 0 && { BANDA_TEST_LATENCY: String(latency) }),
    ...(stuck > 0 && { BANDA_TEST_STUCK: String(stuck) }),
    ...more,
  }
  if (atDoor()) return atTheDoor(dir, variables, deviceScaleFactor)
  const app = await electron.launch({
    ...inUnit(
      desktop,
      [
        `--force-device-scale-factor=${deviceScaleFactor}`,
        ...(process.env.BANDA_E2E_SHOW ? [] : ["--ozone-platform=headless"]),
      ],
      variables
    ),
    chromiumSandbox: SANDBOXED,
  })
  // Playwright says only that a page crashed: main says why.
  app.on("console", (message) => {
    if (message.text().startsWith(GONE)) console.warn(message.text())
  })
  await app.evaluate(({ app }, gone) => {
    app.on("render-process-gone", (_, contents, { reason, exitCode }) =>
      console.log(
        `${gone} a ${contents.getType()}'s page went: ${reason}, code ${exitCode}`
      )
    )
    app.on("child-process-gone", (_, { type, reason, exitCode }) => {
      if (reason !== "clean-exit")
        console.log(
          `${gone} the ${type} process went: ${reason}, code ${exitCode}`
        )
    })
  }, GONE)
  const page = await app.firstWindow()
  nameShots(page)
  // The page's own lines at debug level, as the teller's of why it told
  // nothing, which a Person's window keeps nowhere: kept if the test
  // fails (`keepIfFailed`).
  const debug: string[] = []
  page.on("console", (message) => {
    if (message.type() !== "debug" || !message.text().startsWith("banda: "))
      return
    debug.push(`${new Date().toISOString()} ${message.text()}`)
    if (debug.length > DEBUG_KEPT) debug.shift()
  })
  // A headless screen is small; the window takes a laptop's size.
  await app.evaluate(({ BrowserWindow }) =>
    BrowserWindow.getAllWindows()[0]?.setContentSize(1280, 800)
  )
  // Playwright's viewport holds the page at a scale of 1, whatever the
  // screen's: on a screen of another, the window's own size is the page's.
  if (deviceScaleFactor === 1)
    await page.setViewportSize({ width: 1280, height: 800 })
  // No test starts an editor of the machine's: none is found, unless the
  // test says which (`editorsOn`).
  await editorsOn(app, [])
  // Whether a `banda` call found the engine up already.
  let answered = false
  return {
    app,
    page,
    dir,
    scale: deviceScaleFactor,
    banda: (...args) => {
      // The engine starts beside the window, which is drawn before it
      // answers: the first call waits until it says where it listens, as
      // nobody types `banda` before Banda is up (#940).
      if (!answered) {
        const running = join(variables.BANDA_STATE, "engine.json")
        const since = Date.now()
        while (!existsSync(running) && Date.now() - since < ENGINE_UP_WITHIN)
          Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, 50)
        answered = true
      }
      return execFileSync(join(repository, "target/debug/banda"), args, {
        env: variables,
        encoding: "utf8",
      })
    },
    async asWindow(this: Window, method, params = {}) {
      const asked = ["--params", JSON.stringify(params)]
      return JSON.parse(this.banda("call", method, ...asked)).ok
    },
    clipboard: {
      text: () => app.evaluate(({ clipboard }) => clipboard.readText()),
      html: () =>
        app.evaluate(async ({ clipboard }) => {
          const [item] = await clipboard.read()
          return item?.types.includes("text/html")
            ? await (await item.getType("text/html")).text()
            : ""
        }),
      write: (text) =>
        app.evaluate(({ clipboard }, text) => clipboard.writeText(text), text),
    },
    engine: () => {
      const main = String(app.process().pid)
      try {
        const found = execFileSync(
          "pgrep",
          ["-P", main, "-f", "(^|/)banda start --with-parent$"],
          { encoding: "utf8" }
        )
        return Number(found.trim().split("\n").at(-1))
      } catch {
        return undefined
      }
    },
    close: async () => {
      try {
        await app.close()
      } finally {
        keepIfFailed(dir, debug)
        rmSync(dir, { recursive: true, force: true })
      }
    },
  }
}

/** The page's last lines at debug level a window keeps. */
const DEBUG_KEPT = 2000

/**
 * What the window of a test that failed said, kept with its result, in
 * `test-results/`, which `ci` uploads: its `window.log`, and its page's
 * last lines at debug level (#1703). A window closed outside a test, as
 * in `afterAll`, keeps nothing.
 */
function keepIfFailed(dir: string, debug: readonly string[]) {
  let info: ReturnType<typeof test.info>
  try {
    info = test.info()
  } catch {
    return
  }
  if (info.status === info.expectedStatus) return
  const log = read(join(dir, "state/logs/window.log"))
  if (log) writeFileSync(info.outputPath("window.log"), log)
  if (debug.length > 0)
    writeFileSync(info.outputPath("page-debug.log"), debug.join("\n"))
}

/**
 * The page at the door of an engine no window started, in a real browser,
 * as a Person's browser reaches it (the project "page at a door", P1-1):
 * the engine is `banda start --with-parent` with `variables`, as main
 * runs it, and ends as its stdin does; the browser is BANDA_CHROMIUM's,
 * with no desktop behind its page; it comes in as a browser the owner
 * allowed by its code (`network.allow`), and the Window is its page.
 * A spec that reaches for the Electron handle (`app`) fails there, by a
 * word that says so: it does not run at the door yet.
 */
async function atTheDoor(
  dir: string,
  variables: NodeJS.ProcessEnv,
  deviceScaleFactor: number
): Promise<Window> {
  test.skip(
    !CHROMIUM,
    "the page at a door runs in BANDA_CHROMIUM's browser, which names none here"
  )
  const program = join(repository, "target/debug/banda")
  const engine = spawn(program, ["start", "--with-parent"], {
    env: variables,
    stdio: ["pipe", "pipe", "inherit"],
  })
  // It says its first line once it serves; one that ends first says why.
  await new Promise<void>((started, failed) => {
    engine.stdout.once("data", () => started())
    engine.once("error", failed)
    engine.once("exit", (code, signal) =>
      failed(new Error(`the engine ended (${code ?? signal}) before it ran`))
    )
  })
  const banda = (...args: string[]) =>
    execFileSync(program, args, { env: variables, encoding: "utf8" })
  const stop = async () => {
    if (engine.exitCode !== null || engine.signalCode !== null) return
    engine.stdin.end()
    await once(engine, "close")
  }
  // The door's own port: the engine's API listens on another.
  const { door } = JSON.parse(
    readFileSync(join(variables.BANDA_STATE!, "engine.json"), "utf8")
  ) as { door: number }
  const browser = await chromium.launch({ executablePath: CHROMIUM })
  const close = async () => {
    await browser.close()
    await stop()
    rmSync(dir, { recursive: true, force: true })
  }
  const context = await browser.newContext({
    viewport: { width: 1280, height: 800 },
    deviceScaleFactor,
    // So the test reads what the page copied, as a Person's paste would.
    // A headless browser has none of a Person's window focus, so the
    // page's own writes need the grant too.
    permissions: ["clipboard-read", "clipboard-write"],
    // A door a test serves on loopback has a certificate made for it
    // (`arc.ts`'s `tlsDoor`); the window's own door is plain HTTP.
    ignoreHTTPSErrors: true,
  })
  await hearSessions(context)
  const page = await context.newPage()
  nameShots(page)
  type Sessions = { sessions: Set<WebSocket> }
  // Far past the page's own numbers, so neither takes the other's answer.
  let asked = 2 ** 40
  const asWindow = async (method: string, params: object = {}) => {
    await page.waitForFunction(
      () => (globalThis as unknown as Sessions).sessions.size > 0
    )
    return page.evaluate(
      (call) =>
        new Promise<unknown>((answered, failed) => {
          const { sessions } = globalThis as unknown as Sessions
          const [session] = sessions
          const ended = new AbortController()
          const { signal } = ended
          const lost = () =>
            failed(
              new Error(`the session ended before ${call.method} answered`)
            )
          if (!session) return lost()
          session.addEventListener("close", lost, { signal })
          session.addEventListener(
            "message",
            ({ data }) => {
              const said = JSON.parse(data)
              if (said.type !== "result" || said.id !== call.id) return
              ended.abort()
              if (said.error) failed(new Error(JSON.stringify(said.error)))
              else answered(said.ok)
            },
            { signal }
          )
          const command = crypto.randomUUID()
          session.send(JSON.stringify({ type: "call", command, ...call }))
        }),
      { id: asked++, method, params }
    )
  }
  // A start that went wrong leaves no engine or browser behind: the test
  // has no Window to close.
  try {
    await letInAtDoor(page, `http://127.0.0.1:${door}/`, banda)
  } catch (error) {
    await close()
    throw error
  }
  return {
    get app(): ElectronApplication {
      throw new Error(
        "this test holds the desktop's Electron, which a page at a door has not: it does not run there yet"
      )
    },
    page,
    dir,
    scale: deviceScaleFactor,
    banda,
    asWindow,
    clipboard: {
      text: () => page.evaluate(() => navigator.clipboard.readText()),
      html: () =>
        page.evaluate(async () => {
          const [item] = await navigator.clipboard.read()
          return item?.types.includes("text/html")
            ? await (await item.getType("text/html")).text()
            : ""
        }),
      write: (text) =>
        page.evaluate((text) => navigator.clipboard.writeText(text), text),
    },
    engine: () => engine.pid,
    close,
  }
}

/** Keeps the sessions of each page of `context` on `globalThis.sessions`,
 * for `asWindow`: each socket from its welcome on, as a call before it is
 * no first word at a door, until it closes. */
export async function hearSessions(context: BrowserContext): Promise<void> {
  await context.addInitScript(() => {
    const sessions = new Set<WebSocket>()
    // How many `window.touched` the engine has answered, for `touch`.
    const heard = Object.assign(globalThis, { sessions, touched: 0 })
    const touching = new Set<number>()
    globalThis.WebSocket = class extends WebSocket {
      constructor(...args: ConstructorParameters<typeof WebSocket>) {
        super(...args)
        this.addEventListener("message", ({ data }) => {
          const said = JSON.parse(data)
          if (said.type === "welcome") sessions.add(this)
          if (said.type === "result" && touching.delete(said.id))
            heard.touched += 1
        })
        this.addEventListener("close", () => sessions.delete(this))
      }
      send(data: Parameters<WebSocket["send"]>[0]) {
        if (typeof data === "string") {
          const said = JSON.parse(data)
          if (said.method === "window.touched") touching.add(said.id)
        }
        super.send(data)
      }
    }
  })
}

/** Lets `page`, at the door `url`, in as a browser the owner allowed by
 * its code (`network.allow`), and waits for its Window. */
export async function letInAtDoor(
  page: Page,
  url: string,
  banda: Window["banda"]
): Promise<void> {
  await page.goto(url)
  const card = page.locator('[data-pairing="asked"]')
  const code = (await card.getByLabel("Code").textContent())!
  banda("call", "network.allow", "--params", JSON.stringify({ code }))
  await expect(
    page.getByRole("complementary", { name: "Sidebar" })
  ).toBeAttached({ timeout: 30_000 })
}

/** Says in `page`, a browser's whose sessions are heard, that the Person
 * touched it, by a key that does nothing, and waits until its engine has
 * heard so (`window.touched`). */
export async function touch(page: Page): Promise<void> {
  type Heard = { touched: number }
  const before = await page.evaluate(
    () => (globalThis as unknown as Heard).touched
  )
  await page.keyboard.press("Shift")
  await page.waitForFunction(
    (before) => (globalThis as unknown as Heard).touched > before,
    before
  )
}

/**
 * Presses a key in the browser page that has the focus, as the keyboard
 * does: Playwright's own keys skip Electron's `before-input-event`, where
 * the desktop takes Banda's keys from a page. `keyCode` and `modifiers` are
 * Electron's. With no page focused, the first page takes it, unless
 * `focused` says only a focused one may. Whether a page took it.
 */
export async function pressInPage(
  app: ElectronApplication,
  keyCode: string,
  modifiers: ("alt" | "shift" | "control")[],
  {
    types = ["keyDown", "keyUp"],
    focused = false,
  }: { types?: ("keyDown" | "keyUp")[]; focused?: boolean } = {}
): Promise<boolean> {
  return app.evaluate(
    ({ webContents }, { keyCode, modifiers, types, focused }) => {
      const pages = webContents
        .getAllWebContents()
        .filter((contents) => contents.getType() === "webview")
      const page =
        pages.find((each) => each.isFocused()) ??
        (focused ? undefined : pages[0])
      if (!page) return false
      for (const type of types)
        page.sendInputEvent({ type, keyCode, modifiers })
      return true
    },
    { keyCode, modifiers, types, focused }
  )
}

/** Hold calls to a method or subscriptions until released. A path suffix
 * narrows the match. Where later calls depend on the first, keep the
 * rest of that socket's messages in order behind the call. */
export async function hold(
  page: Page,
  method: string,
  { end = "", ordered = false }: { end?: string; ordered?: boolean } = {}
) {
  await page.evaluate(
    ({ method, end, ordered }) => {
      let matched = 0
      const send = WebSocket.prototype.send
      const held: [WebSocket, string][] = []
      WebSocket.prototype.send = function (data) {
        if (typeof data === "string") {
          const frame = JSON.parse(data) as {
            type?: string
            method?: string
            params?: { dir?: string; path?: string }
          }
          const path = frame.params?.dir ?? frame.params?.path ?? ""
          const match =
            (frame.method ?? frame.type) === method && path.endsWith(end)
          if (match) matched++
          if (match || (ordered && held[0]?.[0] === this))
            return void held.push([this, data])
        }
        return send.call(this, data)
      }
      ;(window as unknown as Holding).release = () => {
        WebSocket.prototype.send = send
        for (const [socket, data] of held) socket.send(data)
        return matched
      }
    },
    { method, end, ordered }
  )
  return () => page.evaluate(() => (window as unknown as Holding).release())
}

type Holding = { release: () => number }

/** From the page's next load, holds the engine's answers to `method` back
 * until they are released, as another machine's come late at a start.
 * `held` says how many wait. */
export async function answersLate(page: Page, method: string) {
  let hold = true
  const held: (() => void)[] = []
  await page.routeWebSocket(/.*/, (socket) => {
    const engine = socket.connectToServer()
    const asked = new Set<number>()
    const said = (message: string | Buffer) => {
      try {
        return JSON.parse(String(message)) as { method?: string; id?: number }
      } catch {
        return {}
      }
    }
    socket.onMessage((message) => {
      const { method: called, id } = said(message)
      if (called === method && id !== undefined) asked.add(id)
      engine.send(message)
    })
    engine.onMessage((message) => {
      const { id } = said(message)
      const send = () => socket.send(message)
      if (hold && id !== undefined && asked.has(id)) held.push(send)
      else send()
    })
  })
  return {
    held: () => held.length,
    release: () => {
      hold = false
      for (const send of held.splice(0)) send()
    },
  }
}

/**
 * Presses `keys`, each as Playwright names it (`Alt+Shift+Home`,
 * `Control+Alt+ArrowLeft`), in one task of the page, as the Window's keys
 * hear them: each lands before the one before is drawn, however fast the
 * machine, and before anything the engine says can be heard. Says the
 * page's time (`performance.now()`) just before the first and just after
 * the last, read in that task, so a test times from the keys themselves
 * and not from a round trip to the page.
 */
export async function pressAtOnce(
  page: Page,
  keys: string[]
): Promise<{ before: number; after: number }> {
  const events = keys.map((press) => {
    const mods = press.split("+")
    const code = mods.pop()!
    return {
      code,
      key: code.startsWith("Key") ? code.slice(3).toLowerCase() : code,
      altKey: mods.includes("Alt"),
      ctrlKey: mods.includes("Control"),
      metaKey: mods.includes("Meta"),
      shiftKey: mods.includes("Shift"),
    }
  })
  return page.evaluate((events) => {
    const target = document.activeElement ?? document.body
    const before = performance.now()
    for (const key of events)
      for (const type of ["keydown", "keyup"])
        target.dispatchEvent(
          new KeyboardEvent(type, { ...key, bubbles: true, cancelable: true })
        )
    return { before, after: performance.now() }
  }, events)
}

/** This machine's load a core: the processes that ran or waited to, over
 * the last minute, for each of its cores. */
export function loadACore(): number {
  return loadavg()[0] / availableParallelism()
}

/**
 * Why this machine, at `load` a core, is too busy to time the window by
 * in ms: busy with more than a quarter of its cores, it times itself as
 * much as the window. keys.spec.ts gates its slowest keys' ms only below
 * that, and motion.md says it beside a phase's load. None below that.
 */
export function busy(load = loadACore()): string | undefined {
  return load > 0.25 ? `load ${load.toFixed(2)} a core` : undefined
}

/**
 * Main as if `editors` were the code editors on this machine. What the
 * page opens in one is kept, never started: `openedIn` reads it, each as
 * the editor, the path, the line and the column. The page asks once a
 * run, so a test says this before anything shows an editor.
 */
export async function editorsOn(
  app: ElectronApplication,
  editors: { id: string; name: string }[]
): Promise<void> {
  await app.evaluate(({ ipcMain }, found) => {
    const opened: unknown[][] = []
    ;(globalThis as { openedIn?: unknown[][] }).openedIn = opened
    ipcMain.removeHandler("files.editors")
    ipcMain.handle("files.editors", () => found)
    ipcMain.removeHandler("files.openIn")
    ipcMain.handle("files.openIn", (_event, ...args: unknown[]) => {
      opened.push(args)
    })
  }, editors)
}

/** What the page opened in an editor since `editorsOn`. */
export const openedIn = (app: ElectronApplication) =>
  app.evaluate(() => (globalThis as { openedIn?: unknown[][] }).openedIn)

/** What a tool of `banda mcp` says, which it did not refuse. */
export async function agentSays(
  window: Pick<Window, "dir">,
  name: string,
  args: object
) {
  const said = await agentCalls(window, name, args)
  expect(said.isError, said.content[0]?.text).toBeFalsy()
  return said.content[0]!.text
}

/** What a tool of `banda mcp` answers as JSON, which it did not refuse. */
export async function agentAnswers(
  window: Pick<Window, "dir">,
  name: string,
  args: object
) {
  return JSON.parse(await agentSays(window, name, args))
}

/** The pass of the session that opened last in `window`, kept: the next
 * writes its own in its place. `agentCalls` calls as that session's Agent
 * with it. */
export async function passOf({ dir }: Pick<Window, "dir">) {
  const pass = mkdtempSync(join(tmpdir(), "banda-pass-"))
  await expect.poll(() => existsSync(join(dir, "mcp.json"))).toBe(true)
  copyFileSync(join(dir, "mcp.json"), join(pass, "mcp.json"))
  return pass
}

/**
 * The Agent of the Thread whose session opened last calls Banda's tool
 * `name` with `args`, through `banda mcp` as its Harness would; what the
 * tool answered (ADR 0019). It waits without blocking, so the test's own
 * site answers the window meanwhile. `window` is the folder whose fake
 * agent wrote mcp.json: a window's, or another machine's (arc.ts).
 */
export async function agentCalls(
  window: Pick<Window, "dir">,
  name: string,
  args: object
): Promise<{
  isError?: boolean
  content: [
    { type: "text"; text: string },
    ...(
      | { type: "text"; text: string }
      | { type: "image"; data: string; mimeType: string }
    )[],
  ]
}> {
  // The fake agent writes it as its session starts, which may come after
  // its Task says it runs, and not whole at once: it is read once it
  // parses (#2536).
  const mcp = join(window.dir, "mcp.json")
  let servers: unknown
  for (const since = Date.now(); servers === undefined;) {
    try {
      servers = JSON.parse(readFileSync(mcp, "utf8"))
    } catch (error) {
      if (Date.now() - since > MCP_WRITTEN_WITHIN) throw error
      await new Promise((done) => setTimeout(done, 50))
    }
  }
  const [server] = servers as {
    command: string
    args: string[]
    env: { name: string; value: string }[]
  }[]
  const env = Object.fromEntries(server.env.map((v) => [v.name, v.value]))
  const hello = {
    protocolVersion: "2025-06-18",
    capabilities: {},
    clientInfo: { name: "e2e", version: "1" },
  }
  const messages = [
    { jsonrpc: "2.0", id: 1, method: "initialize", params: hello },
    { jsonrpc: "2.0", method: "notifications/initialized" },
    {
      jsonrpc: "2.0",
      id: 2,
      method: "tools/call",
      params: { name, arguments: args },
    },
  ]
  const child = spawn(server.command, server.args, {
    env: { ...process.env, ...env },
    stdio: ["pipe", "pipe", "inherit"],
  })
  child.stdin.end(messages.map((m) => JSON.stringify(m)).join("\n") + "\n")
  let said = ""
  child.stdout.setEncoding("utf8").on("data", (chunk) => (said += chunk))
  const [code] = await once(child, "close")
  if (code !== 0) throw new Error(`banda mcp exited with ${code}`)
  return JSON.parse(said.trim().split("\n").at(-1)!).result
}

/**
 * The Agent of the Thread whose session opened last runs `banda` with
 * `args` in its shell, under its session's pass: what it printed, and how
 * it ended. So it does what it does seldom, which is a command and no
 * tool (ADR 0173, decision 4).
 */
export async function agentRuns(
  window: Pick<Window, "dir">,
  ...args: string[]
): Promise<{ code: number; stdout: string; stderr: string }> {
  const [server] = JSON.parse(
    readFileSync(join(window.dir, "mcp.json"), "utf8")
  ) as { command: string; env: { name: string; value: string }[] }[]
  const env = Object.fromEntries(server.env.map((v) => [v.name, v.value]))
  const child = spawn(server.command, args, {
    env: { ...process.env, ...env },
    stdio: ["ignore", "pipe", "pipe"],
  })
  let [stdout, stderr] = ["", ""]
  child.stdout.setEncoding("utf8").on("data", (chunk) => (stdout += chunk))
  child.stderr.setEncoding("utf8").on("data", (chunk) => (stderr += chunk))
  const [code] = await once(child, "close")
  return { code, stdout, stderr }
}

/**
 * Makes the first Project, "Work", which opens a new Thread on the fake
 * agent. The Thread is found by its message box, so it stays found once
 * its first message gives it a title.
 */
/** A look whose desk is glass made of `wall.png`, once `wallpaper` puts
 * that picture in the window's config folder. */
export const GLASS = '[desk]\nwallpaper = "wall.png"\n'

/** Puts a 1×1 sky-blue PNG where `GLASS` looks for the wallpaper. */
export function wallpaper(dir: string) {
  writeFileSync(
    join(dir, "config/wall.png"),
    Buffer.from(
      "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAIAAACQd1PeAAAADElEQVR4nGOImHkHAAOAAg7PaQnHAAAAAElFTkSuQmCC",
      "base64"
    )
  )
}

/** Two grey PNGs, told apart by their sizes. */
export const PNG_3X2 =
  "iVBORw0KGgoAAAANSUhEUgAAAAMAAAACCAIAAAASFvFNAAAADklEQVR4nGNogAEGOAsAWhQJAbISPYcAAAAASUVORK5CYII="
export const PNG_1X1 =
  "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAIAAACQd1PeAAAADElEQVR4nGNoaGgAAAMEAYFL09IQAAAAAElFTkSuQmCC"

/** Opens the Banda menu at "Add Project" as the Person does: by its
 * key, then its action, Add Project (ADR 0026). The menu, at its ways to
 * add one on this machine. */
export async function addProject(page: Page, mod?: string): Promise<Locator> {
  const menu = await bandaMenu(page, mod)
  await menu.getByRole("combobox", { name: "Search" }).fill("add project")
  await menu.getByRole("option", { name: /^Add Project/ }).click()
  // Where the window reaches another machine it asks where first (ADR
  // 0120, decision 1): on this one.
  const ways = menu.getByRole("option", { name: /New Project/ })
  const here = menu.getByRole("option", { name: /this (machine|Mac)/ })
  await expect(ways.or(here)).toBeVisible()
  if (await here.isVisible()) await here.click()
  await expect(ways).toBeVisible()
  return menu
}

/** A new Thread in the Project `name`, from the Banda menu, as the Person
 * starts one there: into the Project, then its New Thread here. The
 * sidebar starts none (ADR 0098, decision 19, as amended 2026-11-12). */
export async function newThreadIn(page: Page, name: string): Promise<void> {
  const menu = await bandaMenu(page)
  const search = menu.getByRole("combobox", { name: "Search" })
  await search.fill(name)
  await expect(menu.getByRole("option").first()).toContainText(name)
  await search.press("Enter")
  await expect(menu.getByRole("option").first()).toContainText("New Task here")
  await search.press("Enter")
  await expect(menu).toBeHidden()
}

/** Makes a Project called `name` from the Banda menu, as the Person does:
 * its New Thread shows. */
export async function newProject(
  page: Page,
  name: string,
  mod?: string
): Promise<void> {
  await namesProject(await addProject(page, mod), name)
}

/** Makes it from the `menu` that asks which Project to add. */
export async function namesProject(menu: Locator, name: string): Promise<void> {
  await menu.getByRole("option", { name: /New Project/ }).click()
  await menu.getByRole("combobox").fill(name)
  await menu.getByRole("combobox").press("Enter")
  await expect(menu).toBeHidden()
}

/** A tile by its ID, even while another tab stands in front of it. */
const tileOf = (page: Page, id: string | null): Locator =>
  page.locator(`section[data-tile="${id}"]:not([aria-hidden="true"] *)`)

/** `tile` by its own id: the same tile once another is named as it is. */
async function byId(tile: Locator): Promise<Locator> {
  return tileOf(tile.page(), await tile.getAttribute("data-tile"))
}

/** The first Project, Work. The first run's draft Arc has to be in
 * front before the Project is added or it would never open (#3892). */
export async function addWork(window: Window): Promise<void> {
  const first = window.page.locator("[data-draft]")
  await expect(first).toBeVisible()
  const folder = join(window.dir, "root", "Work")
  mkdirSync(folder, { recursive: true })
  const added = JSON.parse(window.banda("project", "add", folder))
  works.set(window, added.ok.id as string)
  window.banda("act", "pane.close")
  await expect(first).toHaveCount(0)
}

/** The new window's card, where the Task in front and its side panel are. */
export const nextCard = (page: Page): Locator =>
  page.locator("[data-next-card]")

/** A Task of Work and its Message box, opened from its line. Leave
 * the list so a new line can come under the pointer. */
export async function cardTask(
  window: Window,
  text = "hello"
): Promise<{ card: Locator; composer: Locator }> {
  const { page } = window
  if (!works.has(window)) await addWork(window)
  call(window, "agents.send", { harness: "fake", text, settings: null })
  await expect.poll(() => threadNamed(window, text)?.id).toBeTruthy()
  const card = nextCard(page)
  const said = card.getByRole("log").getByText(text, { exact: true }).first()
  // Its line, by its title, the words as given: again, where a click came
  // as the list drew anew and only picked it.
  const line = lineOf(page, text)
  await expect(async () => {
    await line.click()
    await expect(said).toBeVisible({ timeout: 3000 })
  }).toPass()
  await leaveSidebar(page)
  const composer = card.getByRole("textbox", { name: "Message to Fake AI" })
  return { card, composer }
}

/** Makes the Task of `title` an Arc and opens it. */
export async function arcOf(window: Window, title: string) {
  const task = threadNamed(window, title)!.id
  call(window, "agents.make_arc", { task, arc: true })
  await sidebarOf(window.page).locator("[data-arc]").click()
  await leaveSidebar(window.page)
  return nextCard(window.page)
}

/** The ⋯ the message box's controls fold into in a narrow box (#4538). */
export const FOLDED = "Mode, account and model"

/** The message box's foot in `scope` keeps each part whole: in the box, on
 * none of the others, and cut by nothing but the model's own words
 * (#4538). */
export async function footWhole(scope: Page | Locator) {
  // Its controls come with the Thread's settings, or their ⋯.
  await expect(
    scope
      .getByRole("button", { name: /^Model: / })
      .or(scope.getByRole("button", { name: FOLDED }))
  ).toBeVisible()
  const add = scope.getByRole("button", { name: "Add files" })
  const cut = await add.evaluate((add) => {
    const box = add.closest("[data-slot=composer-box]")!.getBoundingClientRect()
    const parts = [...add.parentElement!.querySelectorAll("button")]
      .map((one) => ({
        name: one.getAttribute("aria-label"),
        at: one.getBoundingClientRect(),
        over: one.scrollWidth - one.clientWidth,
      }))
      .filter(({ at }) => at.width > 0)
    return parts.flatMap(({ name, at, over }, i) => [
      ...(at.left < box.left || at.right > box.right ? [`${name} out`] : []),
      ...(over > 1 && !name?.startsWith("Model: ") ? [`${name} cut`] : []),
      ...parts
        .slice(i + 1)
        .filter((o) => at.right > o.at.left + 0.5 && o.at.right > at.left + 0.5)
        .map((o) => `${name} on ${o.name}`),
    ])
  })
  expect(cut).toEqual([])
}

/** A New Task of Work in the new window's card, before its first
 * message, and its Message box (#4373, #2742). Work is added first, if it
 * is not yet. Its tile by its own id, the same once its first message
 * names it. */
export async function draftTask(
  window: Window
): Promise<{ thread: Locator; composer: Locator }> {
  const { page } = window
  if (!works.has(window)) await addWork(window)
  await page.keyboard.press("Alt+Enter")
  const draft = nextCard(page).getByRole("region", { name: "New", exact: true })
  await expect(draft.getByRole("textbox")).toBeFocused()
  const thread = await byId(draft)
  const composer = thread.getByRole("textbox", { name: "Message to Fake AI" })
  return { thread, composer }
}

/** Has the new Task or Arc `draft` start in the Project `name`, or on the
 * machine `on`, as the Person picks it in its message box's row (#5770). */
export async function startsIn(
  draft: Locator,
  { name, on }: { name?: string; on?: string }
): Promise<void> {
  const pick = async (control: RegExp, line: string) => {
    await draft.getByRole("button", { name: control }).click()
    await draft
      .page()
      .getByRole("menu")
      .getByRole("menuitemradio", { name: new RegExp(`^${line}`) })
      .first()
      .click()
  }
  if (name !== undefined) await pick(/^(Project|Hears): /, name)
  if (on !== undefined) await pick(/^Machine: /, on)
}

/** A New Task of no Project, as the Person picks it on the draft, and its
 * Message box. */
export async function scratchTask(
  window: Window
): Promise<{ thread: Locator; composer: Locator }> {
  const { page } = window
  await draftTask(window)
  // By its name: moved to another Project, a draft is another Pane.
  const thread = page.getByRole("region", { name: "New", exact: true })
  await startsIn(thread, { name: "No Project" })
  await expect(
    thread.getByRole("button", { name: "Project: No Project" })
  ).toBeVisible()
  const composer = thread.getByRole("textbox", { name: "Message to Fake AI" })
  return { thread, composer }
}

/** A New Task's Thread in the Drawer, where it is alone and nothing is
 * drawn beside it, and its Message box. */
export async function drawerTask(
  window: Window
): Promise<{ drawer: Locator; composer: Locator }> {
  const { page } = window
  await draftTask(window)
  const drawer = page.getByRole("dialog", { name: "Drawer" })
  await page.keyboard.press("Alt+Backquote")
  await expect(drawer).toHaveAttribute("data-drawer")
  const composer = drawer.getByRole("textbox", { name: "Message to Fake AI" })
  return { drawer, composer }
}

/** The tab `name` of the new window's side panel: where a Pane opened
 * beside a Task is, Files by its folder's name or a file by its own
 * (#2742). */
export const cardTab = (page: Page, name: string): Locator =>
  nextCard(page).getByRole("tab", { name, exact: true })

/** The Details wherever they stand: a tab beside the Agent, beside its
 * messages where there is room, or over them in a narrow card (#5717). */
export const detailsOf = (page: Page): Locator =>
  nextCard(page)
    .getByRole("tabpanel", { name: "Details" })
    .or(nextCard(page).getByRole("complementary", { name: "Details" }))
    .or(page.getByRole("dialog", { name: "Details" }))

/** Opens a side tab with the card's +. */
export async function openBeside(page: Page, name: string) {
  await nextCard(page)
    .getByRole("button", { name: "Open beside the Agent" })
    .click()
  await page.getByRole("menuitem", { name, exact: true }).click()
}

/** `cardTab` brought to the front, and the Pane it shows. */
export async function besideTab(page: Page, name: string): Promise<Locator> {
  const tab = cardTab(page, name)
  await tab.click()
  await expect(tab).toHaveAttribute("aria-selected", "true")
  return nextCard(page).getByRole("region", { name, exact: true })
}

/** Unfolds the work of `thread`'s running turn, which the new window folds
 * under "Working for …" while it runs: its last such line, as a turn
 * steered on folds its next steps under a line of their own. */
export const unfoldWork = (thread: Locator) =>
  thread
    .getByRole("button", { name: /^Working for/ })
    .last()
    .click()

/** Starts a New Thread with `text` in the Project in front, as the Person
 * does, from Alt+Enter: its region, which has the focus. */
export async function startAgent(page: Page, text: string): Promise<Locator> {
  await page.keyboard.press("Alt+Enter")
  const box = page
    .getByRole("region", { name: "New", exact: true })
    .getByRole("textbox", { name: "Message to Fake AI" })
  await expect(box).toBeFocused()
  await box.fill(text)
  await box.press("Enter")
  return page.getByRole("region", { name: text, exact: true })
}

/** A recording `record` began. */
export type Recording = {
  /** Stops capturing: the last frame the page drew runs on to now, and
   * ffmpeg has kept every frame once it settles. The video is not written
   * yet, so a recording stopped while another goes on takes nothing from
   * it. */
  stop: () => Promise<void>
  /** Encodes the frames `stop` kept as the video, then removes them. */
  encode: () => Promise<void>
  /** Leaves nothing of a recording not encoded: it stops capturing, as far
   * as the page still answers, kills ffmpeg, and removes its frames and
   * any video half written. It never fails, and does nothing once
   * `encode` is done. A test runs it whatever happened (`finally`), and
   * the page's closing runs it if the recording was never stopped. */
  discard: () => Promise<void>
}

/** `promise`, settled or not after `ms`: what a page gone may never
 * answer. */
const settled = (promise: Promise<unknown>, ms: number) =>
  Promise.race([
    promise.catch(() => {}),
    new Promise<void>((done) => setTimeout(done, ms).unref()),
  ])

/**
 * Records what `page` shows from now as the WebM video `path`, at `size`:
 * 25 frames a second, each the last the page drew by then; it is written
 * once `encode()` is, after `stop()`. The machine's ffmpeg makes it, as
 * Playwright's own (`recordVideo`) needs its ffmpeg, which these tests never
 * download, and without it the page never answers; where the machine has
 * none, it records nothing and says so in the test's annotations. While
 * the page plays, ffmpeg only keeps its JPEGs as they come, beside `path`
 * (`<path>.mjpeg.mkv`, about 100 MB a minute), so encoding takes nothing
 * from what is recorded, nor holds frames in memory as it falls behind.
 * Whatever is not encoded, `discard()` removes.
 */
export async function record(
  page: Page,
  path: string,
  size: { width: number; height: number }
): Promise<Recording> {
  if (spawnSync("ffmpeg", ["-version"]).status !== 0) {
    test.info().annotations.push({
      type: "not recorded",
      description: `${path}: no ffmpeg on this machine`,
    })
    const none = async () => {}
    return { stop: none, encode: none, discard: none }
  }
  const fps = 25
  const frames = `${path}.mjpeg.mkv`
  const ffmpeg = (args: string[], stdin: "pipe" | "ignore" = "ignore") =>
    spawn("ffmpeg", ["-loglevel", "error", "-y", ...args], {
      stdio: [stdin, "ignore", "inherit"],
    })
  /** What `run` ended with, as an error that names `what` unless 0. */
  const ended = async (run: ReturnType<typeof ffmpeg>, what: string) => {
    const [code] = await once(run, "close")
    if (code !== 0) throw new Error(`ffmpeg, ${what} ${path}: ${code}`)
  }
  const kept = ffmpeg(
    [
      ...["-f", "image2pipe", "-framerate", `${fps}`, "-c:v", "mjpeg"],
      ...["-i", "pipe:0", "-an", "-c:v", "copy", "-f", "matroska", frames],
    ],
    "pipe"
  )
  const keeping = ended(kept, "keeping the frames of")
  // Awaited as it stops; meanwhile a failure waits for it there.
  keeping.catch(() => {})
  let broken: Error | undefined
  kept.stdin!.on("error", (error) => (broken ??= error))
  // Capturing, stopping, its frames kept, encoding, then done: encoded,
  // or discarded.
  let stage: "capturing" | "stopping" | "kept" | "encoding" | "done" =
    "capturing"
  let encoding: Promise<void> | undefined
  let encoder: ReturnType<typeof ffmpeg> | undefined
  // The last frame the page drew, when it drew it by its clock and by
  // ours, and how many frames of the video are written.
  let last: { data: Buffer; at: number; here: number } | undefined
  let first = 0
  let written = 0
  /** The last frame again, until the video is `at` ms long. */
  const upTo = (at: number) => {
    const due = Math.floor(((at - first) * fps) / 1000)
    for (; last && written < due; written++) kept.stdin!.write(last.data)
  }
  const discard = async () => {
    if (stage === "done") return
    const was = stage
    stage = "done"
    page.off("close", closed)
    kept.stdin!.end()
    kept.kill("SIGKILL")
    encoder?.kill("SIGKILL")
    if (was === "capturing") await settled(page.screencast.stop(), 5000)
    await Promise.allSettled([keeping, encoding])
    rmSync(frames, { force: true })
    if (encoder) rmSync(path, { force: true })
  }
  // A page that closes, or is killed, before its recording stops.
  const closed = () => void discard()
  page.once("close", closed)
  try {
    await page.screencast.start({
      size,
      onFrame: ({ data, timestamp }) => {
        if (stage !== "capturing") return
        if (!last) first = timestamp
        upTo(timestamp)
        last = { data, at: timestamp, here: Date.now() }
      },
    })
  } catch (error) {
    await discard()
    throw error
  }
  return {
    stop: async () => {
      if (stage !== "capturing") return
      stage = "stopping"
      page.off("close", closed)
      try {
        await page.screencast.stop()
      } finally {
        // Whatever the page says, ffmpeg ends with what it has.
        if (last) upTo(last.at + (Date.now() - last.here) + 1000 / fps)
        kept.stdin!.end()
      }
      await keeping
      if (broken) throw new Error(`ffmpeg, recording ${path}: ${broken}`)
      if (stage === "stopping") stage = "kept"
    },
    encode: async () => {
      if (stage !== "kept")
        throw new Error(`${path}: encoded while ${stage}, not stopped`)
      stage = "encoding"
      encoder = ffmpeg([
        ...["-nostdin", "-i", frames, "-an"],
        ...["-c:v", "libvpx", "-deadline", "good", "-cpu-used", "5"],
        ...["-crf", "10", "-b:v", "4M", "-pix_fmt", "yuv420p", path],
      ])
      encoding = ended(encoder, "encoding")
      await encoding
      if (stage !== "encoding") return
      stage = "done"
      rmSync(frames, { force: true })
    },
    discard,
  }
}

/**
 * Marks how every Thread of `dir`'s Projects came to be in Full access,
 * where the engine keeps it and reads it as a turn starts (ADR 0083): no
 * mark, as a Thread from before the fence has, or `fenced`, as Full
 * access chosen where the fence held whole.
 */
export function markFullAccess(dir: string, mark: "fenced" | null) {
  const projects = join(dir, "data/projects")
  for (const id of readdirSync(projects)) {
    const file = join(projects, id, "project.sqlite3")
    if (!existsSync(file)) continue
    const db = new DatabaseSync(file, { timeout: 5000 })
    try {
      const table = db
        .prepare("SELECT 1 FROM sqlite_master WHERE name = 'agents_threads'")
        .get()
      if (table)
        db.prepare(
          "UPDATE agents_threads SET full_access = ? WHERE full_access IS NOT NULL"
        ).run(mark)
    } finally {
      db.close()
    }
  }
}

/**
 * Counts the notes of Banda's sounds as they start: Playwright hears
 * nothing, so a test asks how many began.
 */
export async function countNotes(page: Page): Promise<() => Promise<number>> {
  await page.evaluate(() => {
    const counted = globalThis as unknown as { notes: number }
    counted.notes = 0
    const start = AudioScheduledSourceNode.prototype.start
    AudioScheduledSourceNode.prototype.start = function (...args) {
      counted.notes += 1
      return start.apply(this, args)
    }
  })
  return () =>
    page.evaluate(() => (globalThis as unknown as { notes: number }).notes)
}

/**
 * Sends `text` in `composer`'s Thread and goes to a new Thread as soon as
 * it started, so the first one ends while the Person is elsewhere. The
 * Fake AI takes its time over a message that says "slow".
 */
export async function sendAndLeave(
  page: Page,
  composer: Locator,
  text: string
) {
  await composer.fill(text)
  await composer.press("Enter")
  // The first message must have started it, so the new one is the only
  // New Thread.
  const thread = composer.locator("xpath=ancestor::section[@data-tile][1]")
  await expect(thread).not.toHaveAccessibleName(/^New( Task)?$/)
  await page.keyboard.press("Alt+Enter")
  await expect(
    page.getByRole("region", { name: "New", exact: true })
  ).toBeVisible()
}

/** What the recorded desktop was asked to show (platform/notifications/desktop/src/notices.ts). */
export type Recorded = {
  shown: {
    key: string
    title: string
    body?: string
    icon?: string
    answer: string
    lasts: boolean
  }[]
  withdrawn: string[]
  isQuiet: boolean
}

/** Reads the recorded desktop. */
export function desktopOf(app: ElectronApplication): Promise<Recorded> {
  return app.evaluate(() => {
    const desktop = (globalThis as unknown as { bandaDesktop: Recorded })
      .bandaDesktop
    return {
      shown: desktop.shown,
      withdrawn: desktop.withdrawn,
      isQuiet: desktop.isQuiet,
    }
  })
}

/** Turns the desktop's Do Not Disturb on or off. */
export async function setQuiet(app: ElectronApplication, quiet: boolean) {
  await app.evaluate((_electron, quiet) => {
    ;(
      globalThis as unknown as { bandaDesktop: Recorded }
    ).bandaDesktop.isQuiet = quiet
  }, quiet)
}

/** The Person clicks the notice of `key`. */
export async function clickNotice(app: ElectronApplication, key: string) {
  await app.evaluate((_electron, key) => {
    ;(
      globalThis as unknown as {
        bandaDesktop: { click: (key: string) => void }
      }
    ).bandaDesktop.click(key)
  }, key)
}

/**
 * The Person goes to another window, or comes back: the page hears its
 * window lose or take the desktop's focus. A headless window never does.
 */
export async function setInFront(page: Page, front: boolean) {
  await page.evaluate((front) => {
    const own = globalThis as unknown as { realHasFocus?: () => boolean }
    own.realHasFocus ??= Document.prototype.hasFocus
    Document.prototype.hasFocus = front ? own.realHasFocus : () => false
    window.dispatchEvent(new Event(front ? "focus" : "blur"))
  }, front)
}

/**
 * Lets `page` read as it is, in front or not. Playwright tells Chromium
 * to emulate a focused page (`Emulation.setFocusEmulationEnabled`), under
 * which a hidden window's page stays `visible`; only the session that
 * asked can take it back, and Playwright has no option for it, so this
 * reaches that session inside Playwright. If Playwright moves it, this
 * says so, rather than the test passing on an emulated page.
 */
export async function asItIs(page: Page): Promise<void> {
  type Inside = {
    _connection: {
      toImpl?: (page: Page) => {
        delegate?: {
          _mainFrameSession?: {
            _client?: { send(method: string, params: object): Promise<void> }
          }
        }
      }
    }
  }
  const session = (page as unknown as Inside)._connection.toImpl?.(page)
    ?.delegate?._mainFrameSession?._client
  if (!session)
    throw new Error(
      "Playwright's session of the page is not where it was: find it again, or a hidden page reads visible"
    )
  await session.send("Emulation.setFocusEmulationEnabled", { enabled: false })
}

/** In the new window, a new shell in Project Work, opened as the Person
 * does under a New Task, and its screen once it runs and its
 * header says where it is. It takes the draft's place on the card. */
export async function terminalIn(window: Window): Promise<Locator> {
  const { thread } = await draftTask(window)
  await thread
    .getByRole("group", { name: "Or open" })
    .getByRole("button", { name: "Terminal" })
    .click()
  const screen = window.page.getByRole("region", { name: "Terminal screen" })
  await expect(screen).toHaveAttribute("data-state", "running")
  await expect(
    window.page
      .locator("section[data-tile]")
      .filter({ has: screen })
      .locator("header")
  ).toContainText("root/Work")
  return screen
}

/** The tile in focus, by its own id: the same tile wherever the focus
 * goes after. */
async function tileInFocus(page: Page): Promise<string | null> {
  return page
    .locator('[data-tile][data-focused="true"]:not([aria-hidden="true"] *)')
    .first()
    .getAttribute("data-tile", { timeout: 1000 })
    .catch(() => null)
}

/**
 * A new tile, by Alt+N (ADR 0143, decision 2): it opens as a new Task,
 * which offers the other Panes under it. Given by its own
 * id, as other new Tasks may stand beside it.
 */
export async function newTile(page: Page): Promise<Locator> {
  const before = await tileInFocus(page)
  await page.keyboard.press("Alt+KeyN")
  await expect
    .poll(async () => {
      const now = await tileInFocus(page)
      return now !== null && now !== before
    })
    .toBe(true)
  const tile = tileOf(page, await tileInFocus(page))
  await expect(tile.getByRole("group", { name: "Or open" })).toBeVisible()
  return tile
}

/** The button of Pane `name` offered under a new tile's. */
export const offered = (tile: Locator, name: string | RegExp): Locator =>
  tile.getByRole("group", { name: "Or open" }).getByRole("button", { name })

/** A new tile that becomes Pane `name`, picked under it. */
export async function openNew(page: Page, name: string): Promise<void> {
  await offered(await newTile(page), name).click()
}

/** A shell opened from the Pane in focus, by Alt+N, and its screen once it
 * runs: as a key opens, right of that Pane's Group if it is in one (ADR
 * 0134, decision 2). */
export async function openTerminal(page: Page): Promise<Locator> {
  await openNew(page, "Terminal")
  const screen = page.getByRole("region", { name: "Terminal screen" })
  await expect(screen).toHaveAttribute("data-state", "running")
  return screen
}

/**
 * The URL a Pane makes for the file at `path` in Project `project` for
 * `use` (ADR 0106, decision 6): a token this machine's engine gives the
 * Person (`bytes.issue`), on the sandbox host for a page and the byte
 * host for the rest, which main relays to that engine; at a door, the
 * door's own `/p/` and `/b/`. None where the engine refuses it.
 */
export function bytesUrl(
  window: Window,
  project: string,
  path: string,
  use: "file" | "media" | "page" = "file"
): string | null {
  try {
    const params = JSON.stringify({ path, use })
    const { ok } = JSON.parse(
      window.banda(
        "call",
        "bytes.issue",
        "--project",
        project,
        "--params",
        params
      )
    ) as { ok: { token: string } }
    // At a door, the door's own road for bytes (`/b/`, `/p/`).
    if (atDoor())
      return new URL(
        `/${use === "page" ? "p" : "b"}/${ok.token}`,
        window.page.url()
      ).href
    return `app://${use === "page" ? "preview" : "files"}/${ok.token}`
  } catch {
    return null
  }
}

/** The text of the file at `path`; none while it is not there. */
export function read(path: string): string | undefined {
  try {
    return readFileSync(path, "utf8")
  } catch {
    return undefined
  }
}

/** Runs git in `folder`, as one who has no config of their own, and says
 * what it printed. */
export function git(folder: string, ...args: string[]): string {
  return execFileSync("git", args, {
    encoding: "utf8",
    cwd: folder,
    env: {
      ...process.env,
      GIT_CONFIG_GLOBAL: "/dev/null",
      GIT_CONFIG_NOSYSTEM: "1",
      GIT_AUTHOR_NAME: "Roma",
      GIT_AUTHOR_EMAIL: "roma@banda.so",
      GIT_COMMITTER_NAME: "Roma",
      GIT_COMMITTER_EMAIL: "roma@banda.so",
    },
  })
}

/** The id of the Project named `name`, as the Person's `banda call` lists
 * it. */
export function projectId(window: Window, name: string): string {
  const { ok } = JSON.parse(window.banda("call", "projects.list")) as {
    ok: { id: string; name: string }[]
  }
  return ok.find((project) => project.name === name)!.id
}

/** Work's id in each window, looked up once. */
const works = new WeakMap<Window, string>()

/** What the engine's `method` answers in the Project "Work", run as the
 * Person's `banda call`, from outside the Window. */
export function call(window: Window, method: string, params?: object) {
  if (!works.has(window)) works.set(window, projectId(window, "Work"))
  const work = works.get(window)!
  const args = params ? ["--params", JSON.stringify(params)] : []
  return JSON.parse(window.banda("call", method, "--project", work, ...args)).ok
}

/** Work's Thread named `title`, as the engine lists it; none until it is
 * listed, and with no latest turn until its first has begun. */
/** The window's Tasks, as `agents.tasks` lists them. */
export function tasksOf(window: Window) {
  const { tasks } = call(window, "agents.tasks") as {
    tasks: {
      id: string
      title: string
      latest?: { turn: string; state: string }
      later?: { someday?: boolean; woke?: { by: string }; woke_seen?: string }
      asking?: { item: string }[]
    }[]
  }
  return tasks
}

export function threadNamed(window: Window, title: string) {
  return tasksOf(window).find((thread) => thread.title === title)
}

export const sidebarOf = (page: Page) =>
  page.getByRole("complementary", { name: "Sidebar" })

/** A Task's line in the new window's list, by its title as given. */
export const lineOf = (page: Page, title: string) =>
  sidebarOf(page).getByRole("option", { name: new RegExp(`^${title},`) })

/** The Task `title` opened from its line, and its card by its title: a
 * Task of another machine's as one of this machine's. */
export async function openTask(page: Page, title: string): Promise<Locator> {
  await lineOf(page, title).click()
  return page.getByRole("region", { name: title, exact: true })
}

/**
 * The Banda menu, opened by its key from where the focus is (ADR 0017,
 * decision 1): Alt+Space opens it, the sidebar shown or not; `mod` where
 * keys.toml names another.
 */
export async function bandaMenu(page: Page, mod = "Alt"): Promise<Locator> {
  await page.keyboard.press(`${mod}+Space`)
  const menu = page.getByRole("dialog", { name: "Banda menu" })
  await expect(menu).toBeVisible()
  return menu
}
/** The Later picker, Alt+Z's. */
export const pickerOf = (page: Page) =>
  page.getByRole("dialog").filter({ hasText: "Later ·" })
/** A port of this machine nobody listens on. */
export async function deadPort(): Promise<number> {
  const gone = createServer()
  await new Promise<void>((done) => gone.listen(0, "127.0.0.1", done))
  const { port } = gone.address() as AddressInfo
  await new Promise((done) => gone.close(done))
  return port
}
export const toastsOf = (page: Page) =>
  page.getByRole("region", { name: "Notifications" })

/**
 * The pointer leaves the Sidebar for the card: its list keeps its order
 * under the pointer, where a card new to the tab waits, and is drawn as
 * it is once the pointer leaves (ADR 0098, decision 6).
 *
 * It never lands on a browser Pane's page, but just above it, on its
 * Pane: a move CDP sends goes straight to the frame under the point, so
 * one into a `<webview>` can reach that page alone, and the window's page
 * never hears the pointer leave its list, which then keeps its order (seen
 * in motion.spec.ts). Whether a real mouse's moves do the same is not
 * checked yet: they go through Chromium's input router, which may tell the
 * window's page the pointer left. Until the window hears it from main,
 * #1291 tracks it.
 */
export async function leaveSidebar(page: Page) {
  const box = (await sidebarOf(page).boundingBox())!
  const x = box.x + box.width + 200
  const y = await page.evaluate(
    ([x, y]) => {
      const under = document.elementFromPoint(x, y)
      return under?.tagName === "WEBVIEW"
        ? under.getBoundingClientRect().top - 4
        : y
    },
    [x, box.y + box.height / 2]
  )
  await page.mouse.move(x, y)
}

/** The Agent at work in Work's Thread named `title` ends its turn, done:
 * its Person's word goes into the turn from outside the Window. */
export function finish(window: Window, title: string) {
  const thread = threadNamed(window, title)!.id
  call(window, "agents.send", { thread, text: "go", steer: true })
}

/** A Thread in Work started with `text` from outside the Window, with no
 * Pane, one after the other, so each is newer than the one before: at
 * work while its words say "wait", else answered, calling its Person. */
export async function send(window: Window, text: string): Promise<void> {
  call(window, "agents.send", { harness: "fake", text, settings: null })
  await expect
    .poll(() => threadNamed(window, text)?.latest?.state)
    .toBe(text.includes("wait") ? "running" : "done")
}

/**
 * The items of the sidebar list's region `name` in `scope`: its cards,
 * heads and group header. The list is drawn flat, so a card keeps its node
 * from one region to another, and each item names its region (ADR 0098,
 * S5c); the first is the region's head or header.
 */
export const placeOf = (scope: Page | Locator, name: string): Locator =>
  scope.locator(`[data-place="${name}"]`)

/** Where each of `rows` stands, from the window's top, in px: the list
 * holds still while none of them moves. */
export const topsOf = (rows: Locator): Promise<number[]> =>
  rows.evaluateAll((all) => all.map((one) => one.getBoundingClientRect().top))

/**
 * What the header of `tile`, a Pane's section, shows, in order: a Mark,
 * a Project, another machine, Banda's buttons at its end, and the rest by
 * its words, as its title. A Thread's Mark and another machine's name
 * are the Apps' in the header's Slot (ADR 0062, decision 17). The
 * card's head has its signs together, after the title (#5716).
 */
export async function headerShows(tile: Locator): Promise<string[]> {
  return tile
    .locator("header")
    .first()
    .evaluate((header) =>
      [...header.children].flatMap((part) => {
        if (part.querySelector('[data-slot="banda-mark"]')) return "mark"
        if (part.matches('[data-slot="pane-buttons"]')) return "buttons"
        const signs = [
          ...(part.querySelector("[data-sign]") ? ["project"] : []),
          ...(part.querySelector("[data-machine-icon]") ? ["machine"] : []),
        ]
        return signs.length > 0 ? signs : (part.textContent ?? "").trim()
      })
    )
}

/** A Problem as a part of Banda records it on a machine, through that
 * machine's CLI: the window's own, or arc's. */
export const recordProblem = (
  on: { banda: (...args: string[]) => string },
  message: string,
  at = "banda_git::watch"
) =>
  on.banda(
    "call",
    "problems.record",
    "--params",
    JSON.stringify({
      source: "engine",
      kind: "panic",
      message,
      frames: [
        { file: "apps/git/engine/src/watch.rs", function: at, line: 40 },
      ],
    })
  )

/** Where a section went that is a part of another's page (ADR 0149,
 * decision 4): the line of the settings' list it is under. */
const UNDER: { [section: string]: string } = {
  Tiling: "Layout",
  Sidebar: "Layout",
  Devices: "Machines",
  General: "About & privacy",
  Sharing: "About & privacy",
  Problems: "About & privacy",
  "Settings files": "About & privacy",
}

/** Goes to a section of the settings by its name: its line of the list,
 * and its tab where it shares the line's page. The new window's Layout
 * is the Sidebar's alone, with no tabs (#4206). */
export async function toSection(settings: Locator, name: string) {
  await settings
    .getByRole("navigation", { name: "Settings sections" })
    .getByRole("button", { name: UNDER[name] ?? name, exact: true })
    .click()
  if (!UNDER[name]) return
  const tab = settings.getByRole("tab", { name, exact: true })
  const heading = settings.getByRole("heading", { name, exact: true })
  await expect(tab.or(heading).first()).toBeVisible()
  if ((await tab.count()) > 0) await tab.click()
}

/** The window at `width` by `height`, drawn at that size: the desktop's
 * window and its page, or at a door the browser's page alone. Playwright's
 * viewport holds the page at a scale of 1: on the desktop at another, the
 * window's own size is the page's, as `startWindow` has it. */
export async function sized(window: Window, width: number, height = 900) {
  const door = atDoor()
  if (!door)
    await window.app.evaluate(
      ({ BrowserWindow }, [width, height]) =>
        BrowserWindow.getAllWindows()[0]!.setContentSize(width, height),
      [width, height]
    )
  if (door || window.scale === 1)
    await window.page.setViewportSize({ width, height })
  await window.page.evaluate(
    () => new Promise((done) => requestAnimationFrame(() => setTimeout(done)))
  )
}

/** Pictures of the window, `test-results/<name>-<width>-<mode>.png`, wide
 * and narrow, in the light and the dark, on glass and with no motion; at
 * `widths` alone where a width undoes what the picture is of. `look` is
 * kept in `look.toml` through them, as a `[bar]` the test wrote. */
export async function pictures(
  { page, dir }: Window,
  name: string,
  widths: readonly number[] = [1440, 728],
  look = ""
) {
  wallpaper(dir)
  for (const width of widths) {
    await page.setViewportSize({ width, height: 900 })
    for (const mode of ["light", "dark"] as const) {
      writeFileSync(
        join(dir, "config/look.toml"),
        `mode = "${mode}"\n${GLASS}[motion]\noff = true\n${look}`
      )
      const html = expect(page.locator("html"))
      await (mode === "dark" ? html : html.not).toHaveClass(/\bdark\b/)
      // The desk's picture paints a frame after the look comes.
      await page.waitForTimeout(250)
      await page.screenshot({
        path: `test-results/${name}-${width}-${mode}.png`,
      })
    }
  }
  await page.setViewportSize({ width: 1440, height: 900 })
}

/** What the Person's message with `words` in it sent, as its Copy takes
 * it: the text as written, which its bubble draws as the box did. Polled,
 * as the clipboard is read after the press. */
export function sent(window: Window, thread: Locator, words: string) {
  const message = thread.locator("[data-slot=message]").filter({
    // A locator of the page's: one of the Thread's is not inside a message.
    has: window.page.locator("[data-slot=bubble]", { hasText: words }),
  })
  return async () => {
    // By keys, as its button shows only while the message is hovered;
    // the focus goes back where it was, as the test types on there.
    const was = await window.page.evaluateHandle(() => document.activeElement)
    try {
      await message
        .getByRole("button", { name: "Copy the message" })
        .press("Enter")
    } finally {
      await was.evaluate((el) => {
        if (el instanceof HTMLElement && el.isConnected) el.focus()
      })
      await was.dispose()
    }
    return window.app.evaluate(({ clipboard }) => clipboard.readText())
  }
}

/** Opens the latest turn's work, which folds once the turn is done. */
export async function openWork(thread: Locator) {
  await thread
    .getByRole("button", { name: /^Worked for/ })
    .last()
    .click()
}

/** A terminal's tile: its title follows what runs in it. */
export function terminalTile(page: Page): Locator {
  return page.locator("section[data-tile]").filter({
    has: page.getByRole("region", { name: "Terminal screen" }),
  })
}

export function running(pid: number): boolean {
  try {
    process.kill(pid, 0)
    return true
  } catch {
    return false
  }
}

/** The tile of `thread` by its own mark, as another Thread's tile has
 * a composer too; and its composer. */
export async function ownTile(page: Page, thread: Locator) {
  const tile = page.locator(
    `[data-tile="${await thread.getAttribute("data-tile")}"]`
  )
  return {
    thread: tile,
    composer: tile.getByRole("textbox", { name: "Message to Fake AI" }),
  }
}
