/**
 * The device as the page reaches it on the desktop, its adapter: the part
 * of what the desktop gives the page on `window.banda` (`Host`, the
 * bridge's table in `client/desktop/src/bridge.ts`, ADR 0028) that the
 * Window uses, and its only way there. Nothing else in the Window or the
 * Tiling names `window.banda`, and at last nothing else in the page does
 * (architecture.test.ts; ADR 0089, decisions 2 and 11). Its callers reach
 * it through `boot/index.ts`. Without the desktop, as in a browser at a
 * machine's door, each part does nothing, and what answers says so, but
 * the engine: a browser's is the door that served it (`browser.ts`).
 */
import type { Address, Engine, Invited } from "@banda/contract"
import type { Machine } from "@banda/contract/network"
import type { Look } from "@banda/contract/look"
import {
  type ActAnswer,
  type ActAsk,
  type BytesUse,
  type Cap,
  type Device,
  type EngineAt,
  follow,
  type DoorFound,
  type RelayRefused,
  HERE,
  type HereDevice,
  type HostEntry,
  type Joined,
  type HostState,
  type HostTest,
  type PoppedAsk,
  poppedOf,
  sameData,
} from "@banda/core"
import type { Host } from "@banda/desktop/bridge"
import { servedAgain } from "../safe/starts"
import { browser, browserAct, copyImageAt, download } from "./browser"
import { browserPopped } from "./tabs"

/** The host of `app://` main relays each byte URL by (`relay`). */
const HOST: Readonly<Record<BytesUse, string>> = {
  file: "files",
  media: "files",
  page: "preview",
  upload: "upload",
}

/** The desktop's bridge as each part is used; none without the desktop. */
const desktop = (): Host | undefined => window.banda

/** The browser's end of the engine's road, made as a page with no
 * desktop first holds it. */
let holding: ReturnType<typeof browserAct> | undefined
const tab = () => (holding ??= browserAct())

/** The browser's Panes in tabs of their own, made as a page with no
 * desktop first opens or follows one, and as a Pane's own tab starts:
 * it says to its window that it is there. */
let panes: ReturnType<typeof browserPopped> | undefined
const tabs = () => (panes ??= browserPopped())
if (poppedOf(globalThis.location?.hash ?? "") && !desktop()) tabs()
/** Where Panes in windows of their own go: main's windows, or tabs. */
const popped = () => desktop()?.popped ?? tabs()

/** Why a host's part does nothing without the desktop, in the Person's
 * words, which Settings shows as they are. */
export const ELSEWHERE = "Only Banda's app reaches other machines."

/** What a host's part answers without the desktop. */
const elsewhere = () => Promise.reject(new Error(ELSEWHERE))

/** `at` as the page connects to it: at a door, with the desktop signing
 * the page's `hello`, as it holds this device's key. */
const signedBy = (host: Pick<Host, "sign">, at: EngineAt): Address => ({
  ...at,
  door: { ...at.door, sign: (message) => host.sign(message) },
})

export const device = {
  /**
   * Where this machine's engine listens now, as the page connects to it
   * (ADR 0124, decision 5): at its door, as the device the desktop paired
   * this window as, with the desktop signing its `hello`, as it holds
   * this device's key, and never the owner's secret (#3577). Asked of
   * the desktop each time, and kept nowhere in the page. A browser has
   * no desktop: its machine is the one whose door served it the page,
   * which it reaches by a key of its own.
   */
  engine: async (): Promise<Address> => {
    const host = desktop()
    if (!host) return browser.engine()
    return signedBy(host, await host.engine())
  },
  /** Where a file's bytes are: on the desktop, its byte host
   * `app://files` or, for a page, its sandbox host `app://preview`, and
   * where bytes go up, `app://upload` (P4-2), which main relays to the
   * engine of the machine the URL names, or this one's (ADR 0106, steps
   * 4b and 4c); in a browser, at the door. */
  bytes: (
    token: string,
    use: BytesUse,
    machine: string | null
  ): string | null => {
    if (!desktop()) return browser.bytes(token, use, machine)
    return `app://${HOST[use]}/${machine === null ? "" : `${machine}/`}${token}`
  },
  /** The other machines of `hosts.toml`, as the desktop reaches them over
   * ssh (ADR 0081, decision 4). A browser has those the machine at its
   * door handed it, each at its own door (ADR 0124, decision 7): it
   * follows and reaches them, and changes none. */
  hosts: {
    /** Whether none but a host's own connection says it answers: a
     * browser's, with no desktop to say. */
    get alone(): boolean {
      return !desktop()
    },
    /** This machine's own engine as the desktop says it, first of the
     * hosts (#3583); none in a browser. */
    get here(): HereDevice | undefined {
      const hosts = desktop()?.hosts
      const own = (told: HostState[]) => told.find((one) => one.name === HERE)
      return (
        hosts && {
          now: () => hosts.current().then(own),
          follow: (take) => {
            // Told again as any host changes: taken only as it does.
            let was: HostState | undefined
            return hosts.listen((told) => {
              const here = own(told)
              if (here && !sameData(here, was)) take(here)
              was = here
            })
          },
        }
      )
    },
    /** As the page is shown again, in a browser; none on the desktop,
     * which says when a host is back. */
    get shown() {
      return desktop() ? undefined : browser.hosts.shown
    },
    /** Hands `take` the hosts now, then each time one changes, until it
     * is stopped. A change told while the first answer was on its way is
     * the newer, so it wins. */
    follow: (take: (hosts: HostState[]) => void) => {
      const hosts = desktop()?.hosts
      if (!hosts) return browser.hosts.follow(take)
      let on = true
      let told = false
      hosts.current().then(
        (first) => on && !told && take(first),
        (error: unknown) =>
          console.warn("banda: the hosts were not read", error)
      )
      const stop = hosts.listen((now) => {
        told = true
        take(now)
      })
      return () => {
        on = false
        stop()
      }
    },
    /** Where host `name`'s engine listens: asked of the desktop each time,
     * and kept nowhere in the page. */
    engine: (name: string): Promise<Address> => {
      const host = desktop()
      return host
        ? host.hostEngine(name).then((at) => signedBy(host, at))
        : browser.hosts.engine(name)
    },
    /** Starts host `name`'s engine again there, as the Person asks; no
     * name is this machine's own. Settled once the desktop was told. */
    start: (name: string): Promise<void> =>
      desktop()
        ?.hostStart(name)
        .catch((error: unknown) => {
          console.error(`banda: ${name || "the engine"} was not started`, error)
        }) ?? Promise.resolve(),
    /** Pairs this device on host `name` anew: its session there was
     * ended as revoked while the host is live. No name is this machine's
     * own engine. */
    pair: (name: string): Promise<void> =>
      desktop()
        ?.hostPair(name)
        .catch((error: unknown) => {
          console.error(
            `banda: ${name || "this machine's engine"} was not paired anew`,
            error
          )
        }) ?? Promise.resolve(),
    /** Stops Banda on host `name`, as the Person asks. */
    stop: (name: string, force: boolean): Promise<"stopped" | "working"> =>
      desktop()?.hostStop(name, force) ?? elsewhere(),
    /** Opens host `name`'s port `port` on this device (`forward_port`):
     * the port it has here, or `away` while that machine is not live.
     * With `same`, at that port alone, or `taken`; without it, `silent`
     * where nothing listens there. */
    forward: (
      name: string,
      port: number,
      same = false
    ): Promise<number | "away" | "taken" | "silent"> =>
      desktop()?.hostForward(name, port, same) ?? elsewhere(),
    /** Adds the machine at `ssh` to `hosts.toml`, as Settings' Add does:
     * its key made from the address; the entry written. */
    add: (machine: { ssh: string; banda?: string }): Promise<HostEntry> =>
      desktop()?.hostAdd(machine) ?? elsewhere(),
    /** Changes host `name`'s address or its `banda` in `hosts.toml`; an
     * empty `banda` is none. The entry written. */
    set: (
      name: string,
      change: { ssh?: string; banda?: string }
    ): Promise<HostEntry> => desktop()?.hostSet(name, change) ?? elsewhere(),
    /** Takes host `name` out of `hosts.toml`, or lets go of the machine
     * of `hostKey` handed by that name; its Projects stay there. */
    remove: (name: string, hostKey?: string): Promise<void> =>
      desktop()?.hostRemove(name, hostKey ?? null) ?? elsewhere(),
    /** What is at `ssh`, with `banda` or this build's own, starting
     * nothing there: Test connection, and Add's Connect. */
    test: (ssh: string, banda: string | null): Promise<HostTest> =>
      desktop()?.hostTest(ssh, banda) ?? elsewhere(),
    /** Install: this build's Banda put on the machine at `ssh`, where Test
     * found none (ADR 0119, decision 8); `told` hears each line its
     * `install.sh` says there, as it comes. The version in place. */
    install: async (
      ssh: string,
      told: (line: string) => void
    ): Promise<{ version: string; path: string }> => {
      const bridge = desktop()
      if (!bridge) return elsewhere()
      const stop = bridge.hostInstalling.listen((said) => {
        if (said.ssh === ssh) told(said.line)
      })
      try {
        return await bridge.hostInstall(ssh)
      } finally {
        stop()
      }
    },
    /** Cancel: ends the Install running at `ssh`. */
    cancelInstall: (ssh: string): Promise<void> =>
      desktop()?.hostInstallCancel(ssh) ?? elsewhere(),
    /** ssh's arguments to run `remote` at `ssh` on a terminal there, as
     * Banda's own ssh but free to ask (ADR 0119, decision 8). */
    terminalArgs: (ssh: string, remote: string): Promise<string[]> =>
      desktop()?.hostTerminal(ssh, remote) ?? elsewhere(),
    /** The Hosts of `~/.ssh/config` to suggest for Add; none without the
     * desktop. */
    suggestions: (): Promise<string[]> =>
      desktop()?.sshSuggestions() ?? Promise.resolve([]),
    /** What answers at `door`, and what this device asks there by (ADR
     * 0152, decision 1). */
    door: (
      door: string,
      invited?: Invited
    ): Promise<DoorFound | RelayRefused> =>
      desktop()?.hostDoor(door, invited ?? null) ?? elsewhere(),
    /** This device's signature of its `ask` at a door. */
    ask: (message: string): Promise<string> =>
      desktop()?.hostAsk(message) ?? elsewhere(),
    /** Adds the machine at `door`, which let this device in, and reaches
     * it there. */
    join: (machine: {
      name: string
      door: string
      hostKey: string
      device: string
    }): Promise<Joined> => desktop()?.hostJoin(machine) ?? elsewhere(),
    /** Takes the machines this device's own machine says it was handed,
     * in a browser: it keeps them for its next start, and one with a door
     * the page was not served for is reached once it is served again. The
     * desktop's main reads them from its engine itself. */
    get hand() {
      if (desktop()) return undefined
      return (machines: readonly Machine[]): void =>
        void browser.hosts
          .hand(machines)
          .then((again) => again && servedAgain())
    },
  },
  /** Panes in windows of their own (ADR 0025, decision 9): main keeps
   * which, and opens and closes their windows; in a browser, tabs of
   * their own (`tabs.ts`). */
  popped: {
    /** Opens Pane `pane` in a window of its own, `width` by `height`, or
     * brings that window to the front. */
    open: (pane: string, width: number, height: number): void =>
      popped().open(pane, width, height),
    /** Closes Pane `pane`'s window: it is back in its place. */
    close: (pane: string): void => popped().close(pane),
    /** Hands `take` the Panes in windows of their own now, then each time
     * they change, until it is stopped. Unlike `@banda/core`'s `follow`, a
     * first answer that comes after a change is still taken, as the
     * Window has always taken it. */
    follow: (take: (panes: ReadonlySet<string>) => void) => {
      const popped = desktop()?.popped
      if (!popped) return tabs().follow(take)
      let on = true
      void popped.current().then((ids) => on && take(new Set(ids)))
      const stop = popped.listen((ids) => take(new Set(ids)))
      return () => {
        on = false
        stop()
      }
    },
    /** Readies a window, on the Person's click or key, for a Pane that
     * stands a moment later: a browser opens a tab only then. What it
     * gives closes that tab if no Pane took it. The desktop's main needs
     * none. */
    prepare: (): (() => void) =>
      desktop() ? () => undefined : tabs().prepare(),
    /** Asks the window, from a Pane in its own window, to open a Pane or
     * run an action: main hands it on. */
    // As JSON has it: main refuses an arg that is there with nothing in it.
    ask: (asked: PoppedAsk): void =>
      popped().ask(JSON.parse(JSON.stringify(asked)) as PoppedAsk),
    /** Calls `listener` with each thing a popped Pane asks, until it is
     * stopped. */
    asked: (listener: (asked: PoppedAsk) => void) => popped().asked(listener),
  },
  /** Actions asked of the Window from outside the page (ADR 0127,
   * decision 2): by the engine, for `banda act` and an Agent's `act`
   * tool, and by the desktop itself, as its menu bar. On the desktop main
   * holds the engine's road; in a browser the page holds it on `engine`,
   * the one it reached (`browserAct`, P1-7). */
  act: {
    /** Calls `listener` with each action the Window is asked to run,
     * until it is stopped. */
    asked: (listener: (asked: ActAsk) => void, engine: Engine) => {
      const host = desktop()
      return host ? host.act.asked(listener) : tab().asked(listener, engine)
    },
    /** Answers one: the Window ran it, or why not. */
    answer: (answer: ActAnswer): void => {
      const host = desktop()
      return host ? host.act.answer(answer) : tab().answer(answer)
    },
  },
  /** The Banda menu, as `banda menu ROUTE` opens it (ADR 0017, decision
   * 7). */
  menu: {
    /** Opens the Banda menu at `route`, as its key does: through main on
     * the desktop, in the page itself in a page of its own (#4447). */
    open: (route: string): void => {
      const host = desktop()
      if (host) host.menu.open(route)
      else for (const listener of opening) listener(route)
    },
    /** Calls `listener` with each route the menu is asked to open at,
     * until it is stopped. */
    listen: (listener: (route: string) => void) => {
      const host = desktop()
      if (host) return host.menu.listen(listener)
      opening.add(listener)
      return () => void opening.delete(listener)
    },
  },
  /** The look the desktop reads, as `banda look` resolved it (ADR 0007). */
  look: {
    /** The last look; none before the first, and without the desktop. */
    current: (): Promise<Look | null> =>
      desktop()?.look.current() ?? Promise.resolve(null),
    /** Calls `listener` with each new look, until it is stopped. */
    listen: (listener: (look: Look) => void) =>
      desktop()?.look.listen(listener),
  },
  /** The window's frame (ADR 0030), where Banda draws its own title bar. */
  frame: {
    /** Hands `take` the room in px the system's window buttons take at
     * the bar's start, `null` where the system draws the frame, now and
     * each time it changes; nothing without the desktop. */
    follow: (take: (inset: number | null) => void): void => {
      const frame = desktop()?.frame
      if (frame) follow(frame, take)
    },
  },
  /** `sidebar.toml` (ADR 0008), whose keys the settings write. */
  sidebar: {
    /** Opens the file in the Person's editor; nothing without the
     * desktop. */
    edit: (): void => {
      desktop()
        ?.sidebar.edit()
        .catch((error: unknown) => {
          console.error("banda: sidebar.toml did not open", error)
        })
    },
  },
  /** The settings' files (ADR 0016). */
  settings: {
    /** Shows `file` in the system's file manager, the settings' folder
     * for none; nothing without the desktop. */
    reveal: (file: string): void => void desktop()?.settings.reveal(file),
    /** Whether this device is its machine's own window, which picks the
     * machine's look and is asked first what Banda shares (ADR 0146,
     * decision 4): the desktop. A browser tab or the phone shows its
     * machine's look. What the Person may change, the engine says
     * (`settings.may`). */
    own: (): boolean => desktop() !== undefined,
  },
  /** What broke in Banda (ADR 0039). */
  problems: {
    /** Opens the folder of Banda's logs. */
    logs: (): void => void desktop()?.problems.logs(),
    /** Opens the page again, as it opened, after it broke (decision 2):
     * the desktop does; a browser loads it again. */
    reopen: (): void => {
      const host = desktop()
      if (host) void host.problems.reopen()
      else location.reload()
    },
    /** Tells the desktop's log how long the start took; a browser keeps
     * no log. */
    started: (drawn: number): void => void desktop()?.problems.started(drawn),
  },
  /** A folder of this device, as its own dialog picks one (ADR 0026). */
  folder: {
    /** Asks the Person for a folder, the dialog opening at `at`: its
     * path, or none as they cancel. */
    pick: (at: string | null): Promise<string | null> =>
      desktop()?.folder.pick(at) ?? Promise.resolve(null),
  },
  /** Files on the machine, by their full path (ADR 0073, decision 14). */
  files: {
    /** Whether a file, or a folder, is there; no answer without the
     * desktop. */
    exists: (file: string) => desktop()?.files.exists(file),
    /** Opens the file in the app the system has for it. */
    outside: (file: string): void => desktop()?.files.outside(file),
    /** Shows the file in its folder, in the system's file manager. */
    show: (file: string): void => desktop()?.files.show(file),
    /** Saves a copy of the file the byte URL `url` names, or of the bytes
     * a `data:` URL holds, where the Person picks, offered as `name`
     * (`save_file`); a browser downloads it. */
    save: (url: string, name: string) => {
      const host = desktop()
      return host ? host.files.save(url, name) : download(url, name)
    },
  },
  /** Editing in the page, as the system's menu does (ADR 0063, decision
   * 3): the page never reads the clipboard itself. */
  edit: {
    paste: (): void => desktop()?.edit.paste(),
    pastePlain: (): void => desktop()?.edit.pastePlain(),
    /** Copies the image at a point of the page; a browser by its own
     * clipboard. */
    copyImageAt: (x: number, y: number): void | Promise<void> => {
      const host = desktop()
      return host ? host.edit.copyImageAt(x, y) : copyImageAt(x, y)
    },
  },
  /** Quits Banda: stops the engine and closes the window (ADR 0086,
   * decision 3). */
  quit: (): void => void desktop()?.quit().catch(console.error),
  reopen: async () => desktop()?.quit(true),
  /** What this device can do for a Pane (ADR 0082, decision 12): the
   * desktop all of the list; a page of its own what a browser does, the
   * clipboard, telling, sounds and saving a copy as a download. */
  has: (cap: Cap): boolean => desktop() !== undefined || IN_A_BROWSER.has(cap),
  /** Where a file another app dropped is on this computer's disk, as the
   * desktop reads it; none in a browser, which never says. */
  pathOf: (file: File): string | undefined =>
    desktop()?.pathOf(file) || undefined,
} satisfies Device

/** Who hears the routes a page of its own opens its menu at, with no
 * main to carry them: the key sheet's button (`menu.open`). */
const opening = new Set<(route: string) => void>()

/** What a page of its own can do, with no desktop. */
const IN_A_BROWSER: ReadonlySet<Cap> = new Set([
  "clipboard",
  "notify",
  "sound",
  "save_file",
])
