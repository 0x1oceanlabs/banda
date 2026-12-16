/**
 * The words the page and the desktop say to each other (ADR 0089,
 * decision 2): what the bridge's channels carry, which the page's device
 * adapter (`client/web/src/boot/desktop.ts`) and Electron main both read.
 * The channels themselves are the desktop's table (`BRIDGE`, in
 * `client/desktop/src/bridge.ts`). The port's interface is here too
 * (`Device`), written once: the device object the Window reaches them by
 * satisfies it, and stays with its desktop adapter in
 * `client/web/src/boot/` (decision 4).
 */
import type { Address, Named, Params, ProjectId } from "@banda/contract"
import type { Machine } from "@banda/contract/network"
import type { Look } from "@banda/contract/look"
import type { HostsDevice } from "./hosts"
import type { PaneState, Place } from "./pane"
import type { PaneDevice } from "./route"
import type { Args } from "./run"

/** What a byte URL is for: a token's use (`bytes.issue`), or bytes going
 * up by a token a module's command gave (`upload`, P4-2). */
export type BytesUse = Params<"bytes.issue">["use"] | "upload"

/**
 * Where the window's page finds this machine's engine, as the desktop
 * tells it (ADR 0124, decision 5): at its door, as the device this
 * machine paired this window as, with the host key the engine must
 * prove; the desktop holds the device's key and signs for the page
 * (`sign`). No page is ever given more: the page served for development
 * pairs as a device of its own origin (P1-12, #3566, #3577).
 */
export type EngineAt = {
  url: string
  latency?: number
  door: { device: string; hostKey: string }
}

/**
 * Another machine's engine, as the window reaches it over ssh (ADR 0081,
 * decision 4; `hosts.toml`): starting; waiting for the Person to sign in
 * to Tailscale at `url`; live, with its build and this window's own
 * (`own`), which may differ; away, and tried again soon; stopped as asked
 * there, and started again only when the page asks (`hostStart`); or
 * refused, and tried again every ten minutes or when the page asks. `why`
 * is the window's words, never what the other machine said, and names no
 * machine: the page puts the machine's name before it (ADR 0095, decision
 * 2). `name` is its key in `hosts.toml`, this device's own: the name and
 * icon the window draws are what the machine says on its own engine.
 * `ssh`, `door` and `banda` are its entry there, as Settings → Machines
 * shows and changes them (`hostSet`). One with a `door` and no `ssh` was
 * joined at its door (ADR 0152): it is reached there alone.
 */
export type HostState = {
  name: string
  /** Where ssh goes, as `hosts.toml` says it; none for a machine joined
   * at its door. */
  ssh?: string
  /** Where its door is served, as `hosts.toml` says it: an `https`
   * address with no path. */
  door?: string
  /** The `banda` it runs there; none to find this build's own there. */
  banda?: string
  /** The relay it is reached through by its host key, as `hosts.toml`
   * says it (ADR 0177, decision 4), or as it was handed with no door. */
  relay?: string
  /** The host key it proved to this device, or the one it was handed
   * by; none before it proved one. */
  hostKey?: string
  /** Whether this machine's engine hands it to this device (ADR 0164,
   * decision 8): removed from the window, it is let go of there, and a
   * machine of the network comes back while it is one. */
  handed?: true
  /** Whether it was handed by its relay alone and is no row of
   * `hosts.toml`: it takes no `ssh` and no `banda` until it says a door
   * (`hostSet`). */
  relayAlone?: true
} & (
  | { state: "connecting" }
  | { state: "signin"; url: string }
  | {
      state: "live"
      build: string | null
      version: string | null
      own: { build: string | null; version: string | null }
      /** The pipe to its door now (ADR 0124, decision 4): the tailnet,
       * where the machine serves its door there and it answers; else its
       * relay, by its host key, where its entry names one (ADR 0177,
       * decision 4); else the ssh tunnel. None for a browser's machines. */
      route?: "tailnet" | "relay" | "ssh"
    }
  | {
      state: "away"
      why: string
      /** Why this machine's own engine has not let this window in, as
       * the desktop said it (#3591): none for another machine. */
      notLetIn?: NotLetIn
    }
  | { state: "stopped" }
  | {
      state: "refused"
      why: string
      /** As `away`'s, where the desktop says it of this machine. */
      notLetIn?: NotLetIn
    }
)

/**
 * Why this machine's engine has not let its own window in at its door
 * (#3591): it is older than the window and has no door (`older`); the
 * window's key is paired already as another device (`taken`); it did not
 * answer within ten seconds (`silent`); or it refused for another reason
 * (`other`). `said` is the engine's own words, or main's where it said
 * none.
 */
export type NotLetIn = {
  cause: "older" | "taken" | "silent" | "other"
  said: string
}

/** A machine of `hosts.toml`: this device's key for it, where ssh goes
 * or where its door is served, one at least, and the `banda` it runs
 * there, or none to find this build's own there (ADR 0081, decision 4;
 * ADR 0095, decision 2; ADR 0152, decision 2). */
export type HostEntry = {
  name: string
  ssh?: string
  door?: string
  banda?: string
  /** The relay it is reached through by its host key, where its door on
   * the tailnet does not answer (ADR 0177, decision 4). */
  relay?: string
}

/** What answers at a door's address, before this device asks there
 * (ADR 0152): the machine's own name and the host key its door's line
 * says, and this device's key and name, to ask by. */
export type DoorFound = {
  name: string
  hostKey: string
  key: string
  device: string
  /** Where the page asks, where it is not the address given: this
   * machine's loopback, which its engine carries to a machine dialled
   * through its relay (ADR 0177, decision 5). */
  at?: string
}

/** What Add hears where a relay refuses this device the dial an
 * invitation's link asks for: the relay's words, and this device's key
 * in the hex its list takes (`infra/relay/config.toml`), to copy. */
export type RelayRefused = { refused: string; key: string }

/**
 * What Test, and Add's Connect, find at an address over ssh, starting
 * nothing there (ADR 0095, decision 9; #837): found, with the system the
 * machine runs, its own name and icon, the `banda` found there and this
 * window's own, and its engine while one runs, by what it says of itself
 * (`banda status`), whether it speaks this window's protocol; waiting for
 * the Person to sign in to Tailscale at `url`, Test asked again once they
 * have; away; or refused. `why` is as a host's state's.
 */
export type HostTest =
  | {
      state: "found"
      /** As its `banda status` says it, "Arch Linux", "macOS 26.1"; from
       * a banda before that, "Linux" or "macOS", as its `uname` says;
       * none when neither does. Plain text, cut short. */
      system: string | null
      /** Its own name and icon, as its `machine.toml` says them over what
       * Banda finds there (ADR 0095, decisions 2 and 3), cleaned as the
       * page cleans a Welcome's; none from a banda before them. */
      named: Named | null
      banda: { build: string | null; version: string | null }
      own: { build: string | null; version: string | null }
      engine: {
        build: string | null
        version: string | null
        speaks: boolean
      } | null
    }
  /** Reachable, with no Banda there: what Install would put there, this
   * window's own `version`, by what the machine's `install.sh --check`
   * says of it (ADR 0119, decision 8): its system, as found, and `arch`,
   * "x86_64" or "arm64". */
  | { state: "missing"; system: string | null; arch: string; version: string }
  | { state: "signin"; url: string }
  | { state: "away"; why: string }
  | { state: "refused"; why: string }

/** The page's route that draws Pane `pane` alone, in a window of its
 * own (ADR 0025, decision 9). */
export const poppedRoute = (pane: string) => `#pane/${pane}`

/** The Pane the page at `hash` draws alone, if it is such a window's: an
 * ID as the engine makes them. */
export function poppedOf(hash: string): string | undefined {
  return /^#pane\/([\w-]{1,64})$/.exec(hash)?.[1]
}

/**
 * What a Pane in its own window asks of the window, which has the
 * workspaces: to open a Pane beside it, as a Thread its terminal, or to
 * run an action.
 */
export type PoppedAsk =
  | {
      open: { project: ProjectId; pane: PaneState; from: string; place?: Place }
    }
  | { run: { action: string; args?: Args } }

/**
 * An action the device asks the Window to run, as its key does, for who
 * asks from outside the page (ADR 0127, decision 2): the engine, for
 * `banda act` and an Agent's `act` tool, or the device itself, as its
 * menu bar. `id` names the ask in its answer.
 */
export type ActAsk = { id: number; action: string; args?: Args }

/** The Window's answer to an `ActAsk`: it ran the action, or `refused`
 * says why not, in words: it has no such action, the focus is not in the
 * action's scope, or the action did not run there. */
export type ActAnswer = { id: number; refused?: string }

/**
 * Takes a channel's current value, then each new one it tells. A value
 * told while the first answer was on its way is the newer, so it wins.
 */
export function follow<T>(
  channel: {
    current: () => Promise<T>
    listen: (listener: (value: T) => void) => unknown
  },
  take: (value: T) => void
): void {
  let told = false
  void channel.current().then((first) => told || take(first))
  channel.listen((value) => {
    told = true
    take(value)
  })
}

/**
 * What a device can do for a Pane, the closed list of capabilities (ADR
 * 0082, decision 12, as ADR 0106 decision 6 amends it): tell, sound, the
 * clipboard, pick a file, open outside Banda, draw a page, drag out,
 * save a copy, and open another machine's port here (ADR 0120, decision
 * 2). A web client has no `webview`, no `drag_out` and no `forward_port`.
 */
export type Cap =
  | "notify"
  | "sound"
  | "clipboard"
  | "pick_file"
  | "open_outside"
  | "webview"
  | "drag_out"
  | "save_file"
  | "forward_port"

/** How to stop hearing what a part tells; none where no desktop tells. */
type Stop = (() => void) | undefined

/**
 * The device port (ADR 0089, decision 2): the one way from the Window to
 * the device it runs on, part by part as `client/web/src/boot/desktop.ts`
 * answers it, where each part says what it does. One object satisfies
 * it: without the desktop, as in a browser at a machine's door, the same
 * object answers, its engine and its hosts from the browser's own
 * (`boot/browser.ts`) and the rest with nothing or a refusal. What a Pane
 * holds of it is `PaneDevice`, whose `has` is this one's.
 */
export interface Device extends Pick<PaneDevice, "has"> {
  /** Where this machine's engine listens now (ADR 0124, decision 5). */
  engine: () => Promise<Address>
  /** Where this device reads a file's bytes, or a page for a frame, by
   * the token `token` an engine gave for `use` (`bytes.issue`), or sends
   * bytes up by one a module's command gave (`upload`, P4-2): this
   * machine's engine's with `machine` null, else that machine's, by this
   * device's name for it. The desktop relays its own hosts to each
   * engine; a browser reads them at each machine's door. None where this
   * device reaches no such machine. Never kept (ADR 0106, law 2). */
  bytes: (token: string, use: BytesUse, machine: string | null) => string | null
  /** Where a file another app dropped is on this computer's disk, as the
   * desktop reads it; none in a browser, which never says. A Pane holds
   * it stamped (`PaneDevice.pathOf`). */
  pathOf: (file: File) => string | undefined
  /** The other machines: what the hosts store reads (`HostsDevice`), and
   * what Settings → Machines does to `hosts.toml` and at an address. */
  hosts: HostsDevice & {
    stop: (name: string, force: boolean) => Promise<"stopped" | "working">
    forward: (
      name: string,
      port: number,
      same?: boolean
    ) => Promise<number | "away" | "taken" | "silent">
    add: (machine: { ssh: string; banda?: string }) => Promise<HostEntry>
    set: (
      name: string,
      change: { ssh?: string; banda?: string }
    ) => Promise<HostEntry>
    remove: (name: string) => Promise<void>
    test: (ssh: string, banda: string | null) => Promise<HostTest>
    install: (
      ssh: string,
      told: (line: string) => void
    ) => Promise<{ version: string; path: string }>
    cancelInstall: (ssh: string) => Promise<void>
    terminalArgs: (ssh: string, remote: string) => Promise<string[]>
    suggestions: () => Promise<string[]>
    /** What answers at `door`, an `https` address, and what this device
     * asks there by. */
    door: (door: string, hostKey?: string) => Promise<DoorFound | RelayRefused>
    /** This device's signature of its `ask` at a door. */
    ask: (message: string) => Promise<string>
    /** Adds the machine at `door`, by the `name` it said, which let this
     * device in as `device` and proved `hostKey`, and reaches it there. */
    join: (machine: {
      name: string
      door: string
      hostKey: string
      device: string
    }) => Promise<HostEntry>
    /** Takes the machines this device's own machine says it was handed
     * (`network.machines`; ADR 0152, decision 6), as its hosts. A
     * browser's alone: the desktop's main reads them from its engine
     * itself. */
    hand?: (machines: readonly Machine[]) => void
  }
  /** Panes in windows of their own (ADR 0025, decision 9). */
  popped: {
    open: (pane: string, width: number, height: number) => void
    close: (pane: string) => void
    follow: (take: (panes: ReadonlySet<string>) => void) => Stop
    ask: (asked: PoppedAsk) => void
    asked: (listener: (asked: PoppedAsk) => void) => Stop
  }
  /** Actions asked of the Window from outside the page (ADR 0127,
   * decision 2). */
  act: {
    asked: (listener: (asked: ActAsk) => void) => Stop
    answer: (answer: ActAnswer) => void
  }
  /** The Banda menu, as `banda menu ROUTE` opens it (ADR 0017). */
  menu: {
    open: (route: string) => void
    listen: (listener: (route: string) => void) => Stop
  }
  /** The look the desktop reads, as `banda look` resolved it (ADR 0007):
   * the last one, none before the first and without the desktop, and
   * each new one. */
  look: {
    current: () => Promise<Look | null>
    listen: (listener: (look: Look) => void) => Stop
  }
  /** The window's frame (ADR 0030): the room in px the system's window
   * buttons take at the bar's start where Banda draws its own title bar,
   * `null` where the system draws the frame, now and as it changes.
   * Nothing without the desktop. */
  frame: { follow: (take: (inset: number | null) => void) => void }
  /** `sidebar.toml` (ADR 0008). */
  sidebar: { edit: () => void }
  /** The settings' files (ADR 0016), which this machine's engine writes
   * (P1-4): whether this device writes them, and where they show. */
  settings: {
    reveal: (file: string) => void
    writes: () => boolean
  }
  /** What broke in Banda (ADR 0039): `reopen` opens the page again as it
   * opened, after it broke (decision 2); `started` tells the desktop's
   * log the page drew its workspaces `drawn` ms after it began. */
  problems: {
    logs: () => void
    reopen: () => void
    started: (drawn: number) => void
  }
  /** A folder of this device, as its own dialog picks one (ADR 0026). */
  folder: { pick: (at: string | null) => Promise<string | null> }
  /** Files on the machine, by their full path (ADR 0073, decision 14). */
  files: {
    exists: (file: string) => Promise<boolean> | undefined
    outside: (file: string) => void
    show: (file: string) => void
    save: (
      url: string,
      name: string
    ) => Promise<"saved" | "canceled" | "away"> | undefined
  }
  /** Editing in the page, as the system's menu does (ADR 0063, decision
   * 3). */
  edit: {
    paste: () => void
    pastePlain: () => void
    copyImageAt: (x: number, y: number) => void
  }
  /** Quits Banda (ADR 0086, decision 3). */
  quit: () => void
  /** Quits Banda and opens it again, as an engine older than this window
   * lets it in no more (#3591). Main asks first while Agents work; it
   * answers why not where it could not. */
  reopen: () => Promise<string | undefined>
}
