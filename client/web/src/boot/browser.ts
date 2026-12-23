/**
 * The device a browser is, at the door of the machine that served it this
 * page (ADR 0124, decisions 3 and 6; SE5): its key, which WebCrypto makes
 * and does not hand out, and the machine it paired with, both kept in the
 * browser's own IndexedDB, as a browser has no folder of Banda's. With
 * them it comes in at the door as any device does (`engine`); without the
 * pairing it asks to be paired (`pair`).
 *
 * The other machines come by that one (decision 7): the window that
 * allowed this device hands it those it joined, each with its door, its
 * host key and the device it is there, and this file keeps them
 * (`hosts`), so the browser reaches each at its own door by the same key.
 *
 * Its look is that machine's too (`machineLook`; ADR 0146, decision 4):
 * a browser has no files of Banda's and no pick of a theme.
 */
import {
  type Address,
  askAtDoor,
  type Asker,
  type Asking,
  base64url,
  type Engine,
  type Invited,
  invitedIn,
  mine,
  type Refusal,
} from "@banda/contract"
import type { Machine } from "@banda/contract/network"
import type { Look } from "@banda/contract/look"
import { isReleased } from "@banda/contract/version"
import {
  type ActAnswer,
  type ActAsk,
  type Args,
  type BytesUse,
  type Device,
  doorParts,
  doorSocket,
  type HostState,
  sameData,
  touching,
} from "@banda/core"
import { copyImage } from "@banda/ui/lib/clipboard"

/** The route of a door's engine each byte URL is at. */
const ROUTE: Readonly<Record<BytesUse, string>> = {
  file: "b",
  media: "b",
  page: "p",
  upload: "u",
}

/** What this device keeps of itself: a few values by name. A browser's
 * is IndexedDB, which alone keeps a key WebCrypto does not hand out. */
export type Kept = {
  get: <T>(name: string) => Promise<T | undefined>
  set: (name: string, value: unknown) => Promise<void>
  remove: (name: string) => Promise<void>
}

/** The machine this device paired with: the device it is there, and the
 * host key that machine proves at its door. */
export type Paired = { device: string; hostKey: string }

/** What a device asks under: the name the Person reads it by on the
 * machine, and its kind. */
export type Self = Pick<Asker, "name" | "kind">

/** Asks a door to pair this device, telling `heard` how the asking
 * stands; returns how to stop asking. */
export type Pairs = (as: Self, heard: (asking: Asking) => void) => () => void

const DATABASE = "banda"
const STORE = "device"
const KEY = "key"
const DOOR = "door"
const MACHINES = "machines"
const NAMES = "names"

/** A machine this device was handed, as the Window's hosts have one:
 * live, as only its own connection says whether it answers; over no
 * ssh, and of no build this device knows. This page's own is the release
 * `version` names, as its build says it: the engine that served it may be
 * newer by now. One no release names is told by a build id, which a page
 * has none of. */
const hostOf = (name: string, version: string | undefined): HostState => ({
  name,
  ssh: "",
  state: "live",
  build: null,
  version: null,
  own: {
    build: null,
    version: version && isReleased(version) ? version : null,
  },
})

/** A machine a browser reaches: at its door. */
type Doored = Machine & { door: string }

/** The key each machine handed was given, by its host key, with the name
 * it said then: it keeps it while it says the same, as main's do
 * (`Named` in client/desktop/src/joined.ts). */
export type Named = Map<string, { said: string; as: string }>

/** The machines by the key the Window has each under: the one it was
 * given (`named`), else its name, and a number after it for a second of
 * that name. One handed twice, by its host key, is one. None handed lets
 * go of no key, nor does one with no door for now. */
export function keyed(
  machines: readonly Machine[],
  named: Named = new Map()
): Map<string, Doored> {
  const by = new Map<string, Doored>()
  if (machines.length === 0) return by
  const says = new Map(machines.map((one) => [one.host_key, one.name]))
  for (const [key, { said }] of named)
    if (says.get(key) !== said) named.delete(key)
  const taken = new Set([...named.values()].map(({ as }) => as))
  const seen = new Set<string>()
  for (const machine of machines) {
    // A browser reaches a machine at its door alone: one reached by its
    // relay alone is none of its rows (ADR 0177, decision 4).
    const { door } = machine
    if (door === undefined || seen.has(machine.host_key)) continue
    seen.add(machine.host_key)
    const { host_key, name } = machine
    let as = named.get(host_key)?.as
    if (as === undefined) {
      as = name
      for (let n = 2; taken.has(as); n++) as = `${name} ${n}`
      taken.add(as)
      named.set(host_key, { said: name, as })
    }
    by.set(as, { ...machine, door })
  }
  return by
}

/** One request of IndexedDB's, as a promise. */
const settled = <T>(request: IDBRequest<T>): Promise<T> =>
  new Promise((done, failed) => {
    request.onsuccess = () => done(request.result)
    request.onerror = () => failed(request.error)
  })

/** The browser's own keeping, in IndexedDB. */
export function inBrowser(): Kept {
  let opened: Promise<IDBDatabase> | undefined
  const store = async (mode: IDBTransactionMode) => {
    opened ??= (() => {
      const opening = indexedDB.open(DATABASE, 1)
      opening.onupgradeneeded = () => opening.result.createObjectStore(STORE)
      return settled(opening)
    })()
    return (await opened).transaction(STORE, mode).objectStore(STORE)
  }
  return {
    get: async (name) => settled((await store("readonly")).get(name)),
    set: async (name, value) => {
      await settled((await store("readwrite")).put(value, name))
    },
    remove: async (name) => {
      await settled((await store("readwrite")).delete(name))
    },
  }
}

/** Where the door that served this page listens. */
export const doorOf = ({ protocol, host }: Location): string =>
  `${protocol === "https:" ? "wss" : "ws"}://${host}/ws`

/**
 * What this browser suggests the Person reads it by on the machine,
 * "Safari on macOS", and whether it is a phone: all a browser knows of
 * itself. The Person may write another name before it asks.
 */
export function selfOf(agent: string): Self {
  const browser = /Edg\//.test(agent)
    ? "Edge"
    : /Firefox\/|FxiOS\//.test(agent)
      ? "Firefox"
      : /Chrome\/|CriOS\//.test(agent)
        ? "Chrome"
        : /Safari\//.test(agent)
          ? "Safari"
          : "A browser"
  const system = /iPhone/.test(agent)
    ? "iPhone"
    : /iPad/.test(agent)
      ? "iPad"
      : /Android/.test(agent)
        ? "Android"
        : /Mac OS X/.test(agent)
          ? "macOS"
          : /Windows/.test(agent)
            ? "Windows"
            : /Linux/.test(agent)
              ? "Linux"
              : undefined
  const phone = /iPhone|Android.*Mobile/.test(agent)
  return {
    name: system ? `${browser} on ${system}` : browser,
    kind: phone ? "phone" : "browser",
  }
}

/** How long a door has to say whose it is. */
export const ANSWERS_IN = 5000

/** A signal that ends a fetch after `ms`, as `AbortSignal.timeout` would
 * where the browser has it: Safari has it from 16 alone (#4118). */
export function within(ms: number): AbortSignal {
  const ending = new AbortController()
  setTimeout(
    () => ending.abort(new DOMException("signal timed out", "TimeoutError")),
    ms
  )
  return ending.signal
}

/** The name the machine at this page's door gives itself, as its one
 * line says it to anyone who reaches it; none where nothing answers so. */
export async function machineAtDoor(
  get: typeof fetch = fetch
): Promise<string | undefined> {
  try {
    const answer = await get("/", {
      headers: { accept: "text/plain" },
      signal: within(ANSWERS_IN),
    })
    if (!answer.ok) return undefined
    return /^Banda on (.+) · \S+\s*$/.exec(await answer.text())?.[1]
  } catch {
    return undefined
  }
}

/** A look with no desk under it, as a browser's tab has none (ADR 0146,
 * decision 4): the solid colours, never the glass, and no picture, which
 * is a file on the machine and not this device's to fetch. */
const solid = (look: Look): Look => ({
  ...look,
  desk: {
    glass: false,
    material: look.desk.material,
    sidebar: look.desk.sidebar,
    mac_material: look.desk.mac_material,
  },
})

/**
 * The look a browser shows: that of the machine `engine` is on, which
 * served it the page (ADR 0146, decision 4), as `Device["look"]` has the
 * desktop's. It asks `look.read`, and again each time `look.changed` says
 * another `rev`; the stream is heard again after the connection comes
 * back, and the same `rev` then reads nothing. Light or dark stays this
 * device's: the look carries both while its machine follows the system.
 */
export function machineLook(
  engine: Pick<Engine, "call" | "stream">
): Device["look"] {
  const read = () => engine.call("look.read", {}).then(solid)
  return {
    /** The machine's look now; none where it serves none, as an engine
     * from before it did. */
    current: () => read().catch(() => null),
    /** Calls `listener` with the look each time it reads otherwise,
     * until it is stopped. */
    listen: (listener) => {
      let rev: string | undefined
      const heard = (now: string) => {
        if (now === rev) return
        rev = now
        void read().then(
          // A later change is read by itself: the last one read wins.
          (look) => rev === now && listener(look),
          // Not read: the next time it is said, it is asked again.
          () => {
            if (rev === now) rev = undefined
          }
        )
      }
      return engine.stream(
        undefined,
        "look.changed",
        {},
        (changed) => heard(changed.rev),
        () => undefined
      )
    },
  }
}

/** This device in a browser, over what it keeps in `kept`; it pairs
 * by `invited` where the link that opened the page carried one, with no
 * one asked, and by a code the Person allows where not. */
export function browserDevice(
  kept: Kept,
  door: () => string,
  invitation: () => Invited | undefined = () => undefined,
  version = mine()
) {
  /** The link's invitation, read on the first ask: none once it was
   * used, or turned away. */
  let invited: Invited | undefined
  let read = false
  const invitedNow = () => {
    if (!read) [invited, read] = [invitation(), true]
    return invited
  }
  /** This device's key, made on the first ask and kept for good: the
   * browser signs with it and never hands it out. Read once: it never
   * changes, and two who ask at once make one key. */
  let keyPair: Promise<CryptoKeyPair> | undefined
  const key = () =>
    (keyPair ??= (async () => {
      const have = await kept.get<CryptoKeyPair>(KEY)
      if (have) return have
      const made = (await crypto.subtle.generateKey("Ed25519", false, [
        "sign",
        "verify",
      ])) as CryptoKeyPair
      await kept.set(KEY, made)
      return made
    })())
  const sign = async (message: string): Promise<string> => {
    const { privateKey } = await key()
    const said = new TextEncoder().encode(message)
    return base64url(
      new Uint8Array(await crypto.subtle.sign("Ed25519", privateKey, said))
    )
  }
  /** Lets go of the machines this device was handed, and their names. */
  const unhanded = () =>
    Promise.all([kept.remove(MACHINES), kept.remove(NAMES)])
  /** The pairing, read once and kept beside what is written. */
  let at: Promise<Paired | undefined> | undefined
  const paired = () =>
    (at ??= kept.get<Paired>(DOOR).then((had) => {
      // The Person opened an invitation of another machine than the one
      // this browser paired with at this address: the page asks with it.
      // What was kept stays until that machine has proved its key and
      // paired, so a link that names a machine falsely forgets nothing.
      const asked = invitedNow()
      return asked && had?.hostKey !== asked.hostKey ? undefined : had
    }))
  const pair: Pairs = ({ name, kind }, heard) => {
    let stop: (() => void) | undefined
    let stopped = false
    void (async () => {
      const { publicKey } = await key()
      const raw = await crypto.subtle.exportKey("raw", publicKey)
      if (stopped) return
      const asker = { key: base64url(new Uint8Array(raw)), sign, name, kind }
      stop = askAtDoor(
        door(),
        asker,
        (asking) => {
          // An invitation lets one device in, once: what is asked after
          // it is let in or refused asks for a code. A connection lost
          // before the door answered used nothing, and keeps it; so does
          // a door that says to try again in a moment, `busy`.
          const used =
            asking.state === "paired" ||
            (asking.state === "refused" && asking.refusal.code !== "busy")
          if (used) [invited, read] = [undefined, true]
          if (asking.state !== "paired") return heard(asking)
          const now: Paired = {
            device: asking.device,
            hostKey: asking.hostKey,
          }
          // The machines another machine handed are not this one's.
          void kept
            .get<Paired>(DOOR)
            .then((was) =>
              was && was.hostKey !== now.hostKey ? unhanded() : undefined
            )
            .then(() => kept.set(DOOR, now))
            .then(
              () => {
                at = Promise.resolve(now)
                heard(asking)
              },
              () => heard({ state: "lost" })
            )
        },
        invitedNow()
      )
    })().catch(() => stopped || heard({ state: "lost" }))
    return () => {
      stopped = true
      stop?.()
    }
  }
  /** The other machines, as kept: read once, then as they are handed. */
  let others: Promise<Map<string, Doored>> | undefined
  /** The same, as last read, for what is asked at once: a file's address. */
  let known = new Map<string, Doored>()
  /** The keys they were given, as kept. */
  let named: Named = new Map()
  const machines = () =>
    (others ??= Promise.all([
      kept.get<Machine[]>(MACHINES),
      kept.get<Named>(NAMES),
    ]).then(
      ([had, names]) => {
        named = names ?? named
        const by = keyed(had ?? [], named)
        if (!forgotten) known = by
        return by
      },
      // What does not read is none kept: its machine says them again.
      () => new Map<string, Doored>()
    ))
  /** The last taking of handed machines: one at a time, in order. */
  let taking: Promise<unknown> = Promise.resolve()
  /** The pairing was forgotten: nothing handed is kept after it. */
  let forgotten = false
  const following = new Set<(hosts: HostState[]) => void>()
  const states = (by: Map<string, Doored>) =>
    [...by.keys()].map((name) => hostOf(name, version))
  return {
    /**
     * The other machines this device was handed, as the Window's hosts
     * (`HostsDevice`). None but its own connection says whether one
     * answers (`alone`).
     */
    hosts: {
      alone: true,
      /** As the page is shown again: a tab's `visibilitychange`. */
      shown: (take: () => void) => {
        const seen = () => document.visibilityState === "visible" && take()
        document.addEventListener("visibilitychange", seen)
        return () => document.removeEventListener("visibilitychange", seen)
      },
      follow: (take: (hosts: HostState[]) => void) => {
        let on = true
        following.add(take)
        void machines().then((by) => on && take(states(by)))
        return () => {
          on = false
          following.delete(take)
        }
      },
      engine: async (name: string): Promise<Address> => {
        const machine = (await machines()).get(name)
        if (!machine) throw new Error("This browser was not let in there.")
        const { device, host_key: hostKey, door } = machine
        const url = doorSocket(door)
        if (!url) throw new Error(`${name}'s door has no address to reach.`)
        return { url, door: { device, hostKey, sign } }
      },
      /**
       * Takes the machines this device's own says it was handed, in
       * place of those it had, and tells who follows. Says whether one
       * has a door the page did not have when it was served: its policy
       * lets it connect only where the machine knew of then, so it is
       * served again to reach that one.
       */
      hand: (handed: readonly Machine[]): Promise<boolean> => {
        const take = async () => {
          const had = await machines()
          const now = keyed(handed, named)
          if (forgotten || sameData([...had], [...now])) return false
          await Promise.all([
            kept.set(MACHINES, [...handed]),
            kept.set(NAMES, new Map(named)),
          ])
          if (forgotten) {
            await unhanded()
            return false
          }
          others = Promise.resolve(now)
          known = now
          for (const tell of following) tell(states(now))
          const doors = new Set([...had.values()].map((one) => one.door))
          return [...now.values()].some((one) => !doors.has(one.door))
        }
        const taken = taking.then(take, take)
        taking = taken
        return taken
      },
    },
    /** The machine this device paired with, if it has. */
    paired,
    /** Whether that is the machine of `hostKey`, read with the link's
     * invitation left in the address, where `paired` takes it out. */
    knows: async (hostKey: string): Promise<boolean> =>
      (await kept.get<Paired>(DOOR))?.hostKey === hostKey,
    /**
     * Where a file's bytes are, by the token a machine's engine gave: at
     * the door that served this page for its own machine's, and at the
     * door another machine was handed with for that one's (`/b/`, `/p/`
     * for a page, ADR 0106, decision 6, or `/u/` for bytes going up,
     * P4-2). None for a machine this browser was not handed.
     */
    bytes: (
      token: string,
      use: BytesUse,
      machine: string | null
    ): string | null => {
      const address =
        machine === null
          ? door().replace(/^ws/, "http").replace(/\/ws$/, "")
          : known.get(machine)?.door
      // A door's address, as its socket's is read: none for what is not.
      const at = address === undefined ? undefined : doorParts(address)
      if (!at) return null
      const base = `${at.local ? "http" : "https"}://${at.host}`
      return `${base}/${ROUTE[use]}/${token}`
    },
    /**
     * Where this machine's engine listens, as the page connects to it:
     * the door that served the page, as the device it paired as. Refused
     * until it has paired.
     */
    engine: async (): Promise<Address> => {
      const at = await paired()
      if (!at) throw new Error("This browser has not paired with this machine.")
      return { url: door(), door: { ...at, sign } }
    },
    /**
     * Asks the door to pair this device, and tells how the asking
     * stands; once the Person allowed it, the pairing is kept before
     * `heard` hears so.
     */
    pair,
    /** Forgets the pairing, as the machine said this device is its no
     * more, or the Person pairs with another at its address: it asks
     * again. The key stays this device's. One another tab has paired
     * since is kept: the page that starts over comes in by it. */
    forget: async () => {
      const [was, now] = await Promise.all([paired(), kept.get<Paired>(DOOR)])
      const same = was?.device === now?.device && was?.hostKey === now?.hostKey
      if (now && !same) return
      forgotten = true
      at = Promise.resolve(undefined)
      others = Promise.resolve(new Map())
      known = new Map()
      await Promise.all([kept.remove(DOOR), unhanded()])
    },
  }
}

/**
 * Saves a copy as a browser does, a download named `name` (`save_file`):
 * the bytes a token's `url` names on this page's door, or a `data:` URL's,
 * straight to the disk; another door's, fetched whole first, which a
 * download of another origin needs. The browser shows the download and
 * where it went, so the page says only that it began.
 */
export async function download(
  url: string,
  name: string,
  on: Window = window
): Promise<"downloading"> {
  let href = url
  const here = new URL(url, on.location.href).origin === on.location.origin
  if (!here && !url.startsWith("data:")) {
    const bytes = await fetch(url)
      .then((got) => (got.ok ? got.blob() : Promise.reject(new Error())))
      .catch(() => Promise.reject(new Error(`${name} was not saved.`)))
    href = URL.createObjectURL(bytes)
    on.setTimeout(() => URL.revokeObjectURL(href), 10_000)
  }
  const link = on.document.createElement("a")
  link.href = href
  link.download = name
  link.click()
  return "downloading"
}

/**
 * Copies the picture at a point of the page to the clipboard as PNG, as
 * the desktop's Copy image does: the topmost picture there, under a menu
 * that may still show. A write, which a tab may do on the Person's click;
 * one it cannot do, as another site's picture, fails in words.
 */
export function copyImageAt(
  x: number,
  y: number,
  on: Window = window
): Promise<void> {
  const image = on.document
    .elementsFromPoint(x, y)
    .find((one): one is HTMLImageElement => one instanceof HTMLImageElement)
  if (!image?.naturalWidth)
    return Promise.reject(new Error("No picture to copy there."))
  const canvas = on.document.createElement("canvas")
  canvas.width = image.naturalWidth
  canvas.height = image.naturalHeight
  canvas.getContext("2d")?.drawImage(image, 0, 0)
  const png = new Promise<Blob>((done, failed) =>
    // Another site's picture taints the canvas, and gives no bytes.
    canvas.toBlob(
      (blob) => (blob ? done(blob) : failed(new Error())),
      "image/png"
    )
  )
  return copyImage(png).catch(() =>
    Promise.reject(new Error("The picture was not copied."))
  )
}

/**
 * The device's end of the kernel's road (ADR 0029, decision 2; P1-7,
 * #4185), where a browser has no main to hold it: the page holds
 * `window.requests` on its engine, saying it can act for the Person,
 * hands each `keys.act` on to the Window as an action asked, and answers
 * by `window.answer` on the engine it came by. As the Person touches the
 * page (`on`), it says `window.touched`, at most once in `TOUCH`: the
 * engine then asks this tab before their other devices. A tab never says
 * it drives Banda's browser, which only a desktop window holds.
 */
export function browserAct(on: Window = window) {
  /** What each action asked answers, by its own number, as main's are
   * (a request's restarts with its engine): the request, and the engine
   * it came by. It goes as its asker stops waiting, or the connection it
   * came on does. */
  const waiting = new Map<
    number,
    { request: number; engine: Engine; ends: ReturnType<typeof setTimeout> }
  >()
  let next = 0
  const forget = (id: number) => {
    clearTimeout(waiting.get(id)?.ends)
    waiting.delete(id)
  }
  // The engine may have gone since, or hears no road of this tab's: the
  // asking call hears that, and a touch is no one's to read.
  const quietly = (call: Promise<unknown>) => void call.catch(() => undefined)
  const say = (engine: Engine, request: number, answered: Answered) =>
    quietly(engine.call("window.answer", { request, ...answered }))
  return {
    asked: (listener: (asked: ActAsk) => void, engine: Engine) => {
      const { touch, stop: untouch } = touching(() =>
        quietly(engine.call("window.touched", {}))
      )
      const shown = () => on.document.visibilityState === "visible" && touch()
      on.addEventListener("pointerdown", touch, true)
      on.addEventListener("keydown", touch, true)
      on.addEventListener("focus", touch)
      on.document.addEventListener("visibilitychange", shown)
      // Heard again as the engine is reached again; a viewer, whom the
      // road refuses, holds none, and the refusal is no one's to read.
      const stop = engine.stream(
        undefined,
        "window.requests",
        { can: ["act"] },
        ({ id: request, method, params, within }) => {
          if (method !== "keys.act") {
            const message = `Banda's window answers no "${method}".`
            return say(engine, request, {
              error: { code: "not_found", message },
            })
          }
          const { action, args } = (params ?? {}) as Record<string, unknown>
          if (
            typeof action !== "string" ||
            !(args === undefined || isArgs(args))
          )
            return say(engine, request, {
              error: { code: "invalid", message: "keys.act names no action." },
            })
          const id = next++
          const ends = setTimeout(() => forget(id), within)
          waiting.set(id, { request, engine, ends })
          listener({ id, action, ...(args && { args }) })
        },
        () => undefined
      )
      const ended = () => {
        for (const [id, asked] of waiting)
          if (asked.engine === engine) forget(id)
      }
      const lost = engine.watch(({ state }) => state === "open" || ended())
      return () => {
        stop()
        lost()
        ended()
        untouch()
        on.removeEventListener("pointerdown", touch, true)
        on.removeEventListener("keydown", touch, true)
        on.removeEventListener("focus", touch)
        on.document.removeEventListener("visibilitychange", shown)
      }
    },
    answer: ({ id, refused }: ActAnswer): void => {
      const asked = waiting.get(id)
      if (!asked) return
      forget(id)
      say(
        asked.engine,
        asked.request,
        refused === undefined
          ? { ok: null }
          : { error: { code: "conflict", message: refused } }
      )
    },
  }
}

/** A window's answer to one request, as `window.answer` takes it. */
type Answered = { ok: null } | { error: Refusal }

/** Whether `args` are an action's: named values. */
const isArgs = (args: unknown): args is Args =>
  typeof args === "object" && args !== null && !Array.isArray(args)

/**
 * The invitation the link that opened this page carries, taken out of
 * its address so that it is neither kept in history nor handed on with
 * a copied link. A fragment that is none, as a tapped push's, stays.
 */
function invitationAt({ hash, pathname, search }: Location) {
  const invited = invitedIn(hash)
  if (invited === undefined || invited === "cut") return undefined
  history.replaceState(history.state, "", pathname + search)
  return invited
}

/** This browser, at the door that served its page. */
export const browser = browserDevice(
  inBrowser(),
  () => doorOf(location),
  () => invitationAt(location)
)
