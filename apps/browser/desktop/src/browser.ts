/**
 * The browser's desktop part (ADR 0013). The page shows browser pages in
 * `<webview>`s; here they are kept apart from Banda (decision 8), in the
 * browser's profile, the Person's (profile.ts). Banda's keys, held with
 * the mod, and the browser's own go to the window instead of the page
 * (decision 5, keys.ts).
 * The Pane hears of new tabs, icons and downloads as `BrowserNews`, and
 * the switch writes `browser.toml`. The blocker follows the look's
 * `blocker` (blocker.ts), and the spelling its `spelling` (spelling.ts).
 * All of it is the `Browser` service (ADR 0020).
 */
import {
  BROWSER_BRIDGE,
  type BrowserNews,
  opens,
  PARTITION,
} from "@banda/browser-pane/desktop"
import { readIcon } from "@banda/browser-driver"
import type { JsonValue } from "@banda/contract"
import { BROWSER_FILE, type Tabs as Where } from "@banda/contract/browser"
import { fileOf } from "@banda/contract/look"
import {
  Context,
  Effect,
  FiberSet,
  Layer,
  Schedule,
  Schema,
  Stream,
} from "effect"
import {
  app,
  BrowserWindow,
  clipboard,
  Menu,
  type MenuItem,
  session,
  shell,
  type WebContents,
} from "electron"
import { Blocker } from "./blocker"
import {
  type Answers,
  type Broke,
  confirm,
  Look,
  type Refused,
  Settings,
  tellPage,
  text,
  Window,
} from "@banda/desktop-kit"
import { Cdp } from "./cdp"
import { Dialogs } from "./dialogs"
import { Drive } from "./drive"
import { BoxArg, Extensions } from "./extensions"
import { keepInForce, keys } from "./keys"
import { follow } from "./outside"
import { swipes } from "./swipes"
import { keepSandbox, sandboxNews } from "./sandbox"
import { attaching, downloads, forgetAgents, keepProfile } from "./profile"
import { saidBy, Spelling } from "./spelling"
import { Tabs } from "./tabs"

/** Changes `browser.toml`; refused when the value is not one it takes. */
type Changes = Effect.Effect<void, Refused | Broke>

export class Browser extends Context.Service<
  Browser,
  {
    /** Lets `contents`, Banda's page, show browser pages and nothing
     * else; the extensions hear of each page as a tab. */
    host(contents: WebContents): Effect.Effect<void>
    /** Shows the tabs beside the address, in a row under it, or left of
     * the pages. */
    tabs(where: Where): Changes
    /** Pins the extension `id` to the browser's row, or takes it off. */
    pin(id: string, pinned: boolean): Changes
    /** Removes the extension `id`, once the Person says so over the
     * window of `from`, Banda's page there, and its button from the row. */
    remove(id: string, from: WebContents): Changes
    /** Shows a file Banda downloaded in its folder; nothing for any
     * other. */
    reveal(path: string): Effect.Effect<void>
  }
>()("banda/Browser") {
  static readonly layer = Layer.effect(Browser)(
    Effect.gen(function* () {
      const extensions = yield* Extensions
      const tabs = yield* Tabs
      const dialogs = yield* Dialogs
      const window = yield* Window
      const settings = yield* Settings
      const look = yield* Look
      const blocker = new Blocker()
      // The window's own page and the browser's pages.
      const spelling = new Spelling([
        session.defaultSession,
        session.fromPartition(PARTITION),
      ])
      // What a site's question runs stops with the layer.
      const run = yield* FiberSet.makeRuntimePromise()
      /** Banda's page in each window that shows it. */
      const hosts = new Set<WebContents>()
      const tellAll = (news: BrowserNews) => {
        for (const each of hosts) tellPage(each, BROWSER_BRIDGE.listen, news)
      }
      yield* Effect.forkScoped(keepSandbox(tellAll))
      keepProfile(
        session.fromPartition(PARTITION),
        tellAll,
        // Over the window the page is in: Banda's, a Pane's own, or a
        // popup the page opened.
        (asked, page) => {
          const over = BrowserWindow.fromWebContents(page) ?? window.now()
          let closed = false
          over?.once("closed", () => (closed = true))
          return run(confirm(over, asked)).then((yes) =>
            closed ? undefined : yes
          )
        },
        // A tab, and the Person's alone: an Agent reaches one only through
        // a lend.
        (page) =>
          tabs.all().includes(page) &&
          !tabs.lentTo(page) &&
          !tabs.byHands(page.id)
      )
      // The profiles Agents' tabs left before slice 4 go, without holding
      // up the start.
      yield* Effect.forkScoped(forgetAgents(app.getPath("userData")))
      // The blocker follows browser.toml, a change at a time, in order.
      yield* Effect.forkScoped(
        look.changes.pipe(
          Stream.map((now) => fileOf(now.files, BROWSER_FILE).blocker),
          Stream.changes,
          Stream.runForEach((on) => Effect.sync(() => blocker.set(on)))
        )
      )
      // Each hour, no oftener: where one list keeps failing, all are fetched.
      yield* Effect.forkScoped(
        Effect.sync(() => blocker.refresh()).pipe(
          Effect.repeat(Schedule.spaced("1 hour"))
        )
      )
      // The spelling too, which stays as it is while the file does not read.
      yield* Effect.forkScoped(
        look.changes.pipe(
          Stream.map(saidBy),
          Stream.filter((on) => on !== undefined),
          Stream.changes,
          Stream.runForEach((on) => Effect.sync(() => spelling.set(on)))
        )
      )
      const write = (key: string, value: JsonValue) =>
        settings.write("browser.toml", key, value)
      const pin = (id: string, pinned: boolean) =>
        Effect.gen(function* () {
          const files = yield* Look.part("files", "The browser's file")
          const browser = fileOf(files, BROWSER_FILE)
          const others = browser.pinned.filter((each) => each !== id)
          yield* write("pinned", pinned ? [...others, id] : others)
        }).pipe(Effect.provideService(Look, look))
      return {
        host: (contents) =>
          Effect.sync(() => {
            hosts.add(contents)
            contents.once("destroyed", () => hosts.delete(contents))
            host(contents, tabs, extensions, dialogs)
          }),
        tabs: (where) => write("tabs", where),
        pin: (id, pinned) =>
          Effect.andThen(extensions.named(id), pin(id, pinned)),
        remove: (id, from) =>
          Effect.flatMap(extensions.remove(id, from), (removed) =>
            removed ? pin(id, false) : Effect.void
          ),
        reveal: (path) =>
          Effect.sync(() => {
            if (downloads().some((each) => each.path === path))
              shell.showItemInFolder(path)
          }),
      }
    })
  )
}

function host(
  contents: WebContents,
  tabs: Tabs["Service"],
  extensions: Extensions["Service"],
  dialogs: Dialogs["Service"]
): void {
  contents.on("will-attach-webview", (event, prefs, params) => {
    // Only in the browser's profile, at what a page of it may open.
    if (!attaching(prefs, params)) event.preventDefault()
  })
  contents.on("did-attach-webview", (_event, page) => {
    if (page.session !== session.fromPartition(PARTITION)) return
    const tell = (news: BrowserNews) =>
      tellPage(contents, BROWSER_BRIDGE.listen, news)
    dialogs.attached(page)
    tabs.attached(page)
    keys(page, contents, tabs.byHands)
    swipes(page, contents, tabs.byHands)
    keep(page, tell, extensions)
  })
}

/** The user agent the browser's pages send: Chrome's (`keepProfile`). */
export function userAgent(): string {
  return session.fromPartition(PARTITION).getUserAgent()
}

/** Keeps a tab's `page`: what it opens opens as a tab beside it. */
function keep(
  page: WebContents,
  tell: (news: BrowserNews) => void,
  extensions: Extensions["Service"]
): void {
  extensions.attached(page)
  const open = (url: string, background: boolean) =>
    tell({ kind: "open", from: page.id, url, background })
  const way = follow(page, tell)
  page.on("context-menu", (_event, params) =>
    menuOf(page, params, open, extensions, way.address).popup()
  )
  page.setWindowOpenHandler(({ url, disposition }) => {
    if (!opens(url)) return { action: "deny" }
    // A popup that needs its opener, as a sign-in, opens as a window of
    // its own; one of those opens nothing more.
    if (disposition === "new-window") {
      return {
        action: "allow",
        overrideBrowserWindowOptions: { autoHideMenuBar: true },
      }
    }
    // The rest is a tab, which the Pane opens beside the page's.
    open(url, disposition === "background-tab")
    return { action: "deny" }
  })
  // A page names its icon again on each load: it is sent once.
  let named = ""
  const get = (url: string, signal: AbortSignal) =>
    page.session.fetch(url, { signal })
  page.on("page-favicon-updated", (_event, icons) => {
    const first = icons[0]
    if (!first || first === named) return
    named = first
    void readIcon(first, get, ICON_BYTES).then((icon) => {
      // One that did not answer is asked again as the page names it.
      if (icon === undefined && named === first) named = ""
      if (icon && !page.isDestroyed())
        tell({ kind: "icon", from: page.id, icon })
    })
  })
  page.on("did-create-window", (popup) =>
    popup.webContents.setWindowOpenHandler(() => ({ action: "deny" }))
  )
}

/**
 * A page's menu, as Chrome's in short: the link, the picture, the words or
 * the field under the pointer, the way back and forward, the page
 * `outside` Banda, where it has an address, the extensions' own items, and
 * Inspect.
 */
function menuOf(
  page: WebContents,
  params: Electron.ContextMenuParams,
  open: (url: string, background: boolean) => void,
  extensions: Extensions["Service"],
  outside: string | undefined
): Menu {
  const items: Electron.MenuItemConstructorOptions[][] = []
  const tab = (url: string) => open(url, true)
  if (params.linkURL && opens(params.linkURL)) {
    items.push([
      { label: "Open Link in New Tab", click: () => tab(params.linkURL) },
      {
        label: "Copy Link Address",
        click: () => clipboard.writeText(params.linkURL),
      },
    ])
  }
  if (params.mediaType === "image" && opens(params.srcURL)) {
    items.push([
      { label: "Open Image in New Tab", click: () => tab(params.srcURL) },
      {
        label: "Copy Image",
        click: () => page.copyImageAt(params.x, params.y),
      },
    ])
  }
  const edit = params.editFlags
  if (params.isEditable) {
    items.push([
      { role: "undo", enabled: edit.canUndo },
      { role: "redo", enabled: edit.canRedo },
      { role: "cut", enabled: edit.canCut },
      { role: "copy", enabled: edit.canCopy },
      { role: "paste", enabled: edit.canPaste },
      { role: "selectAll", enabled: edit.canSelectAll },
    ])
  } else if (params.selectionText.trim()) {
    items.push([{ role: "copy" }])
  }
  const history = page.navigationHistory
  items.push([
    {
      label: "Back",
      enabled: history.canGoBack(),
      click: () => history.goBack(),
    },
    {
      label: "Forward",
      enabled: history.canGoForward(),
      click: () => history.goForward(),
    },
    { label: "Reload", click: () => page.reload() },
  ])
  if (outside) {
    items.push([
      {
        label: "Open in External Browser",
        click: () => void shell.openExternal(outside),
      },
    ])
  }
  const groups: (Electron.MenuItemConstructorOptions | MenuItem)[][] = [
    ...items,
    extensions.menuItems(page, params),
    [
      {
        label: "Inspect",
        click: () => page.inspectElement(params.x, params.y),
      },
    ],
  ]
  return Menu.buildFromTemplate(
    groups
      .filter((group) => group.length)
      .flatMap((group, i) => (i ? [{ type: "separator" }, ...group] : group))
  )
}

/** The largest icon Banda takes from a site, for a window's tab
 * (`readIcon`, the machine's tabs' too, #4348). */
const ICON_BYTES = 64 * 1024

const page = Schema.Tuple([Schema.Number])

/** Each place of the tabs the contract's `Tabs` has, once: one it adds
 * and this misses, or one it does not have, is a type error here (#3436). */
const PLACES = { top: 0, row: 0, left: 0 } satisfies Record<Where, 0>

/** How main answers the browser's channels (ADR 0028), which main takes
 * in through its `modules.ts` without naming them. */
export const browserAnswers: Answers<
  typeof BROWSER_BRIDGE,
  Browser | Extensions | Tabs | Cdp | Drive | Dialogs
> = {
  tabs: [
    Schema.Tuple([Schema.Literals(Object.keys(PLACES) as Where[])]),
    ([where]) => Browser.use((browser) => browser.tabs(where)),
  ],
  reveal: [text, ([path]) => Browser.use((browser) => browser.reveal(path))],
  keys: [
    Schema.Tuple([
      Schema.Struct({
        mod: Schema.Struct({
          alt: Schema.Boolean,
          ctrl: Schema.Boolean,
          super: Schema.Boolean,
        }),
        keys: Schema.Array(
          Schema.Struct({
            code: Schema.String,
            alt: Schema.optional(Schema.Boolean),
            shift: Schema.optional(Schema.Boolean),
            ctrl: Schema.optional(Schema.Boolean),
            super: Schema.optional(Schema.Boolean),
            primary: Schema.optional(Schema.Boolean),
          })
        ),
      }),
    ]),
    // Each browser Pane says them as it starts: its window hears then of
    // the downloads from before it, and of the sandbox its pages miss.
    ([keys], event) =>
      Effect.sync(() => {
        keepInForce(keys)
        const missing = sandboxNews()
        if (missing) tellPage(event.sender, BROWSER_BRIDGE.listen, missing)
        tellPage(event.sender, BROWSER_BRIDGE.listen, {
          kind: "downloads",
          downloads: downloads(),
        })
      }),
  ],
  shown: [
    page,
    ([page]) =>
      Effect.andThen(
        Extensions.use((extensions) => extensions.shown(page)),
        Dialogs.use((dialogs) => Effect.sync(() => dialogs.replay(page)))
      ),
  ],
  created: [
    Schema.Tuple([Schema.String, Schema.NullOr(Schema.Number)]),
    ([request, page]) => Tabs.use((tabs) => tabs.created(request, page)),
  ],
  dialog: [
    Schema.Tuple([
      Schema.Number,
      Schema.String,
      Schema.Boolean,
      Schema.optional(Schema.String),
    ]),
    ([tab, id, accept, text]) =>
      Dialogs.use((dialogs) => dialogs.answer(tab, id, accept, text)),
  ],
  stop: [page, ([page]) => Cdp.use((cdp) => cdp.stop(page))],
  release: [page, ([page]) => Drive.use((drive) => drive.release(page))],
  answered: [
    Schema.Tuple([Schema.Number, Schema.String]),
    ([page, agent]) => Drive.use((drive) => drive.answered(page, agent)),
  ],
  settled: [text, ([agent]) => Drive.use((drive) => drive.settled(agent))],
  lend: [
    Schema.Tuple([
      Schema.Number,
      Schema.NullOr(
        Schema.Struct({
          agent: Schema.String,
          thread: Schema.String,
          project: Schema.String,
        })
      ),
    ]),
    ([page, to]) => Tabs.use((tabs) => tabs.lend(page, to)),
  ],
  ended: [
    text,
    ([agent]) => Tabs.use((tabs) => Effect.sync(() => tabs.ended(agent))),
  ],
  pin: [
    Schema.Tuple([Schema.String, Schema.Boolean]),
    ([id, pinned]) => Browser.use((browser) => browser.pin(id, pinned)),
  ],
  remove: [
    text,
    ([id], event) => Browser.use((browser) => browser.remove(id, event.sender)),
  ],
  // What an extension's button sends.
  actions: {
    popup: [
      Schema.Tuple([Schema.String, Schema.String, BoxArg]),
      ([extension, url, under], event) =>
        Extensions.use((extensions) =>
          extensions.popup(extension, url, under, event.sender)
        ),
    ],
  },
}
