/**
 * What the desktop gives the page, on `window.banda`
 * (client/desktop/src/preload.ts). The page reaches the engine only through
 * the address it hands out, gets the look the desktop reads (ADR 0007),
 * and asks it to open the sidebar's file (ADR 0008), to show system
 * notifications (ADR 0011) and to pick a folder (ADR 0026). The browser's
 * pages live in it too (ADR 0013).
 *
 * The table is the desktop's: the preload builds `window.banda` from it,
 * and main answers it, so neither imports the page. The page takes only
 * its type, `Host`, in its device adapter (`client/web/src/boot/`), and
 * the words its channels carry are `@banda/core`'s (ADR 0089, decision 4).
 */
import { BROWSER_BRIDGE, type BrowserHost } from "@banda/browser-pane/desktop"
import { NOTIFY_BRIDGE } from "@banda/notifications-pane/desktop"
import type {
  ActAnswer,
  ActAsk,
  EngineAt,
  DoorFound,
  HostEntry,
  HostState,
  HostTest,
  PoppedAsk,
} from "@banda/core"
import { FILES_BRIDGE } from "@banda/ui/desktop"
import { bridge, type HostOf, invoke, push, send } from "@banda/contract/bridge"
import type { Machine } from "@banda/contract/devices"
import type { Listed, Look } from "@banda/contract/look"

/** A machine a device was handed (`Machine`), as it crosses the bridge:
 * its fields as text, which main checks before it takes any. */
export type Handed = {
  [K in keyof Machine]: string
}

export type { Notice } from "@banda/notifications-pane/desktop"

/**
 * Every channel between the page and the desktop (ADR 0028), by where it
 * sits on `window.banda`; its path is its name. The preload builds
 * `window.banda` from it, and main answers it (client/desktop/src).
 */
export const BRIDGE = bridge({
  /** Where the engine listens now, at its door where it has one; it
   * waits while the engine starts. */
  engine: invoke<[], EngineAt>(),
  /** This device's signature of the page's `hello` to that door. */
  sign: invoke<[message: string], string>(),
  /** The other machines in `hosts.toml`, as the window reaches them over
   * ssh (ADR 0081, decision 4), with no secret. */
  hosts: {
    current: invoke<[], HostState[]>(),
    /** Calls `listener` with them each time one changes. */
    listen: push<HostState[]>(),
  },
  /** Where host `name`'s engine listens, through the window's forward:
   * it waits while the host connects or is stopped, tries a refused one
   * again, and fails for one refused or not in `hosts.toml`. */
  hostEngine: invoke<[name: string], EngineAt>(),
  /** Starts host `name` again when its engine is stopped there or it is
   * refused; fails for one not in `hosts.toml`. */
  hostStart: invoke<[name: string]>(),
  /** Goes to host `name` again while it is live, pairing this device
   * there anew: the page's session there was ended as revoked. */
  hostPair: invoke<[name: string]>(),
  /** Adds a machine to `hosts.toml`, its comments and other hosts kept,
   * and reaches it at once: `name` is made from `ssh` when not given, and
   * an empty `banda` is none. The entry written; fails for one Banda
   * refuses, or whose name is there already, or whose machine is, at this
   * address or another (`roma@arc` and `arc`). */
  hostAdd: invoke<
    [machine: { name?: string; ssh: string; banda?: string }],
    HostEntry
  >(),
  /** Changes host `name`'s address (`ssh`) or `banda` in `hosts.toml`, in
   * place, its comments and other hosts kept, and reaches it again: Settings
   * → Machines' Address and "Banda on …". A key left out stays as it was;
   * an empty `banda` is none. The entry written; fails for a host not
   * there, an address Banda refuses, or one of a machine another host
   * reaches. */
  hostSet: invoke<
    [name: string, change: { ssh?: string; banda?: string }],
    HostEntry
  >(),
  /** Takes host `name` out of `hosts.toml`, the rest kept, and ends its
   * ssh; its Projects stay there. */
  hostRemove: invoke<[name: string]>(),
  /** What is at `ssh`, with `banda` or this build's own, starting nothing
   * there: Test connection, and Add's Connect. An empty `banda` is none. */
  hostTest: invoke<[ssh: string, banda: string | null], HostTest>(),
  /** Install: this build's engine put on the machine at `ssh`, where Test
   * found none, by this build's `install.sh` run there over ssh (ADR 0119,
   * decision 8). The version in place and its folder there; fails with
   * why not. */
  hostInstall: invoke<[ssh: string], { version: string; path: string }>(),
  /** Cancel: ends the Install running at `ssh`. */
  hostInstallCancel: invoke<[ssh: string]>(),
  /** ssh's arguments to run `remote` at `ssh` on a terminal there, as
   * Banda's own ssh reaches it but free to ask: "Sign in to Claude on
   * <name>" (ADR 0119, decision 8). */
  hostTerminal: invoke<[ssh: string, remote: string], string[]>(),
  /** Each line `install.sh` says there while Install runs, as it comes. */
  hostInstalling: { listen: push<{ ssh: string; line: string }>() },
  /** Stop Banda on host `name`: its own `banda stop` there, which stops
   * its engine; the host shows stopped, live or away before, and nothing
   * starts it until `hostStart`. `working` while Agents work there and
   * `force` is not set: nothing was stopped, and the page asks first. */
  hostStop: invoke<[name: string, force: boolean], "stopped" | "working">(),
  /** Opens port `port` of host `name` on this device's loopback, the
   * capability `forward_port` (ADR 0120, decision 2): the port it listens
   * on here, the same when that was free; `away` while that machine is
   * not live, at once. With `same`, at the same port alone: `taken`
   * where this device has it for another; without it, `silent` where
   * nothing listens on that port there. Fails with why not. */
  hostForward: invoke<
    [name: string, port: number, same: boolean],
    number | "away" | "taken" | "silent"
  >(),
  /** The Hosts of `~/.ssh/config` to suggest in Add a machine: no
   * pattern, none `hosts.toml` reaches already. */
  sshSuggestions: invoke<[], string[]>(),
  /** What answers at `door`, a door's address: the machine's own name
   * and host key, as its door's line says them, and this device's key
   * and name, to ask there by (ADR 0152, decision 1). Fails with why
   * not. */
  hostDoor: invoke<[door: string], DoorFound>(),
  /** This device's signature of the page's `ask` at a door; fails for
   * anything else. */
  hostAsk: invoke<[message: string], string>(),
  /** Adds the machine at `door`, which let this device in as `device`
   * and proved `hostKey`, to `hosts.toml` with a `door` and no `ssh`, and
   * reaches it there. The entry written; fails for a machine another
   * host is. */
  hostJoin: invoke<
    [machine: { door: string; hostKey: string; device: string }],
    HostEntry
  >(),
  /** The machines this device's own machine says it was handed
   * (`devices.machines`; ADR 0152, decision 6): reached at their doors
   * beside the hosts of `hosts.toml`, and not written there. */
  hostHand: invoke<[machines: readonly Handed[]]>(),
  /** This machine's look, as the desktop hears it from its engine. */
  look: {
    /** The last look; none before the first. */
    current: invoke<[], Look | null>(),
    /** Calls `listener` with each new look; returns how to stop. */
    listen: push<Look>(),
  },
  /** `sidebar.toml`, which the desktop writes; the look brings it back. */
  sidebar: {
    /** Opens the file in the Person's editor, from the template if new. */
    edit: invoke(),
  },
  /**
   * The window's frame (ADR 0030). Where Banda draws its own title bar, as
   * on macOS, the room in px the system's window buttons take at the start
   * of the bar: 0 in full screen, where the system hides them. `null`
   * where the system draws the frame.
   */
  frame: {
    current: invoke<[], number | null>(),
    listen: push<number | null>(),
  },
  /** The browser's pages: their tabs, icons and downloads. */
  browser: BROWSER_BRIDGE,
  /**
   * The settings' files (ADR 0016): the desktop changes them through
   * `banda settings`; the look brings each change back.
   */
  settings: {
    /** Sets `key` in `file` to `value`, TOML; what was wrong, if refused. */
    set: invoke<[file: string, key: string, value: string], string[]>(),
    /** Takes `key` out of `file`; what was wrong, if refused. */
    reset: invoke<[file: string, key: string], string[]>(),
    /** Names `key` in `file` `to` instead, where it is, its value and
     * comments kept; what was wrong, if refused. */
    rename: invoke<[file: string, key: string, to: string], string[]>(),
    /** Opens `file` in the Person's editor; its folder when it is not there. */
    reveal: invoke<[file: string]>(),
    /** The themes there are. */
    themes: invoke<[], Listed[]>(),
  },
  /** Editing in the page. */
  edit: {
    /** The focused field takes what the clipboard holds, as the system's
     * paste does: the page never reads the clipboard itself. */
    paste: send<[]>(),
    /** As `paste`, the clipboard's text alone, as the system's "paste
     * and match style" does (ADR 0063, decision 3). */
    pastePlain: send<[]>(),
    /** Copies the image at a point of the page, as the system's menu
     * does: a Thread's "Copy image" (ADR 0063, decision 3). */
    copyImageAt: send<[x: number, y: number]>(),
  },
  /** Files on the machine, as links name them and any Pane shows them
   * (ADR 0073, decision 14). */
  files: FILES_BRIDGE,
  /** What broke in Banda (ADR 0039): the engine keeps it; the desktop
   * shows where its logs are. */
  problems: {
    /** Opens the folder of `engine.log` and `window.log`. */
    logs: invoke(),
    /** Opens the page that asks again, as it opened, after it broke
     * (decision 2). */
    reopen: invoke(),
    /** The page drew its workspaces `drawn` ms after it began:
     * `window.log` says how long the start took. */
    started: send<[drawn: number]>(),
  },
  /** The Banda menu, as `banda menu [route]` opens it (ADR 0017). */
  menu: {
    /** Opens the menu at `route` in the window, brought to the front, as
     * `banda menu` does: `actions` is the key sheet. */
    open: send<[route: string]>(),
    /** Calls `listener` with each route the menu is asked to open at. */
    listen: push<string>(),
  },
  /**
   * Actions the window runs for who asks from outside its page (ADR 0127,
   * decision 2): the engine, for `banda act` and an Agent's `act` tool,
   * and main itself, as the menu bar's rows. The one road by which main
   * asks the page to run an action (acts.ts).
   */
  act: {
    /** Calls `listener` with each action the window is asked to run. */
    asked: push<ActAsk>(),
    /** The window's answer to one: it ran it, or why not. */
    answer: send<[answer: ActAnswer]>(),
  },
  /** The desktop's notifications and its quiet: the notifications
   * module's (ADR 0056). */
  notifications: NOTIFY_BRIDGE,
  /**
   * Panes in windows of their own (ADR 0025, decision 9). The window keeps
   * each in its place; main opens its own window on the page at
   * `#pane/<id>`, and tells the window when it closes.
   */
  popped: {
    /** Opens Pane `pane` in a window of its own, as big as its tile, or
     * brings that window to the front. */
    open: send<[pane: string, width: number, height: number]>(),
    /** Closes Pane `pane`'s window: it is back in its place. */
    close: send<[pane: string]>(),
    /** The Panes in windows of their own now. */
    current: invoke<[], string[]>(),
    /** Calls `listener` with them each time they change. */
    listen: push<string[]>(),
    /** What a Pane in its own window asks of the window: main hands it on
     * and brings the window to the front. */
    ask: send<[asked: PoppedAsk]>(),
    /** Calls `listener` with each thing a popped Pane asked. */
    asked: push<PoppedAsk>(),
  },
  /** Quits Banda: stops the engine, which stops its Agents, Harnesses and
   * Terminals, and closes the window (ADR 0086, decision 3). The page
   * asks first when Agents are working. Closing the window only closes
   * it. */
  quit: send<[]>(),
  /** The system's folder picker, which "Add Project" opens (ADR 0026). */
  folder: {
    /** The folder the Person picks, the picker opened at `at`, a whole
     * path, or at home; none if they cancel. */
    pick: invoke<[at: string | null], string | null>(),
  },
})

/** What the desktop gives the page: the table's channels, the
 * browser's buttons beside them, and the path of a file another app
 * dropped, which only the preload reads. */
export type Host = Omit<HostOf<typeof BRIDGE>, "browser"> & {
  browser: BrowserHost
  /** Where `file`, dropped from another app, is on this computer's disk;
   * "" for a file that is none, as one a page made. */
  pathOf: (file: File) => string
}

declare global {
  interface Window {
    banda?: Host
  }
}
