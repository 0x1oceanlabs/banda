import { type Asking, base64url, type Engine, PROTOCOL } from "@banda/contract"
import { type ActAsk, type HostState, TOUCH } from "@banda/core"
import {
  askMessage,
  challengeMessage,
  pairedMessage,
  signed,
} from "@banda/contract/door"
import { afterEach, expect, test, vi } from "vitest"
import {
  ANSWERS_IN,
  browserAct,
  browserDevice,
  download,
  keyed as keyedMachines,
  doorOf,
  type Kept,
  machineAtDoor,
  machineLook,
  selfOf,
  within,
} from "./browser"
import type { Look } from "@banda/contract/look"

afterEach(() => vi.unstubAllGlobals())

/** What a device keeps, in memory. */
function kept(): Kept & { held: Map<string, unknown> } {
  const held = new Map<string, unknown>()
  return {
    held,
    get: async <T>(name: string) => held.get(name) as T | undefined,
    set: async (name, value) => void held.set(name, value),
    remove: async (name) => void held.delete(name),
  }
}

/** An Ed25519 key, and its public half as the door says it. */
async function keyed() {
  const pair = (await crypto.subtle.generateKey("Ed25519", true, [
    "sign",
    "verify",
  ])) as CryptoKeyPair
  const raw = await crypto.subtle.exportKey("raw", pair.publicKey)
  const sign = async (message: string) =>
    base64url(
      new Uint8Array(
        await crypto.subtle.sign(
          "Ed25519",
          pair.privateKey,
          new TextEncoder().encode(message)
        )
      )
    )
  return { key: base64url(new Uint8Array(raw)), sign }
}

/**
 * A machine's door, as a WebSocket a page opens: it challenges, hears the
 * `ask`, says the code, and pairs the device once `allow` is called.
 */
async function door() {
  const host = await keyed()
  const nonce = "door-nonce"
  const heard: { url?: string; ask?: Record<string, string> } = {}
  /** Says a frame to the page that opened the door. */
  let say: ((frame: object) => void) | undefined
  class Fake {
    onmessage: ((message: { data: string }) => void) | null = null
    onclose: (() => void) | null = null
    constructor(url: string) {
      heard.url = url
      say = (frame) => this.says(frame)
      const protocol = { min: PROTOCOL, max: PROTOCOL }
      void host
        .sign(challengeMessage(nonce, host.key, 1, protocol))
        .then((sig) =>
          this.says({
            type: "challenge",
            nonce,
            host_key: host.key,
            time: 1,
            protocol,
            sig,
          })
        )
    }
    says(frame: object) {
      this.onmessage?.({ data: JSON.stringify(frame) })
    }
    send(text: string) {
      heard.ask = JSON.parse(text)
      this.says({ type: "asked", code: "4F7K-92QD", until: 5 })
    }
    close() {
      this.onclose?.()
    }
  }
  vi.stubGlobal("WebSocket", Fake)
  return {
    host,
    nonce,
    heard,
    allow: async (device: string) =>
      say!({
        type: "paired",
        device,
        sig: await host.sign(pairedMessage(nonce, heard.ask!.key!, device)),
      }),
    refuse: (code: string) =>
      say!({ type: "goodbye", reason: { code, message: "Not now." } }),
  }
}

test("a browser names itself by what it knows, its browser and its system, and a phone is a phone", () => {
  const mac =
    "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.0 Safari/605.1.15"
  expect(selfOf(mac)).toEqual({ name: "Safari on macOS", kind: "browser" })
  const iphone =
    "Mozilla/5.0 (iPhone; CPU iPhone OS 26_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.0 Mobile/15E148 Safari/604.1"
  expect(selfOf(iphone)).toEqual({ name: "Safari on iPhone", kind: "phone" })
  const linux =
    "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0.0.0 Safari/537.36"
  expect(selfOf(linux)).toEqual({ name: "Chrome on Linux", kind: "browser" })
  expect(selfOf("curl/8")).toEqual({ name: "A browser", kind: "browser" })
})

test("a browser says whether it paired with an invitation's machine, and takes no invitation to say it (#2241)", async () => {
  const mine = kept()
  const taken = vi.fn(() => undefined)
  const device = browserDevice(mine, () => "ws://door/ws", taken)
  expect(await device.knows("k")).toBe(false)
  await mine.set("door", { device: "d", hostKey: "k" })
  expect(await device.knows("k")).toBe(true)
  expect(await device.knows("another")).toBe(false)
  expect(taken).not.toHaveBeenCalled()
})

test("the door is the page's own address, by wss where the page came by https", () => {
  const at = (href: string) => doorOf(new URL(href) as unknown as Location)
  expect(at("https://arc.example.ts.net/")).toBe("wss://arc.example.ts.net/ws")
  expect(at("http://127.0.0.1:4711/#pane/1")).toBe("ws://127.0.0.1:4711/ws")
})

test("in a browser with no AbortSignal.timeout, as Safari before 16, the door that answers is named, and one that says nothing is let go of in time (#4118)", async () => {
  vi.useFakeTimers()
  const timeout = AbortSignal.timeout
  Object.assign(AbortSignal, { timeout: undefined })
  try {
    const answers = async () => ({
      ok: true,
      text: async () => "Banda on arc · k\n",
    })
    expect(await machineAtDoor(answers as never)).toBe("arc")
    const silent = machineAtDoor(
      (_, init) =>
        new Promise((_, failed) =>
          init!.signal!.addEventListener("abort", () =>
            failed(new Error("ended"))
          )
        )
    )
    await vi.advanceTimersByTimeAsync(ANSWERS_IN)
    expect(await silent).toBeUndefined()
    // It ends as the browser's own would.
    const ends = within(10)
    await vi.advanceTimersByTimeAsync(10)
    expect((ends.reason as DOMException).name).toBe("TimeoutError")
  } finally {
    Object.assign(AbortSignal, { timeout })
    vi.useRealTimers()
  }
})

test("the machine at the door is named by its one line, and by nothing else that answers there", async () => {
  const says = (text: string, ok = true) =>
    machineAtDoor((async () => ({ ok, text: async () => text })) as never)
  expect(await says("Banda on arc · q83k_Aa-\n")).toBe("arc")
  expect(await says("Banda on Roma's Mac · key\n")).toBe("Roma's Mac")
  expect(await says("<!doctype html>")).toBeUndefined()
  expect(await says("Banda on arc · key\n", false)).toBeUndefined()
  expect(
    await machineAtDoor(() => Promise.reject(new Error("away")))
  ).toBeUndefined()
})

test("a browser asks under a key it makes once and never hands out, and comes in as the device the machine paired", async () => {
  const at = await door()
  const mine = kept()
  const device = browserDevice(mine, () => "ws://door/ws")
  // Not paired: no engine to reach.
  await expect(device.engine()).rejects.toThrow("has not paired")
  expect(await device.paired()).toBeUndefined()

  const said: Asking[] = []
  const done = new Promise<void>((done) => {
    device.pair({ name: "Safari on macOS", kind: "browser" }, (asking) => {
      said.push(asking)
      if (asking.state === "asked") void at.allow("device-7")
      if (asking.state === "paired") done()
    })
  })
  await done
  expect(at.heard.url).toBe("ws://door/ws")
  expect(said).toEqual([
    { state: "asked", code: "4F7K-92QD", until: 5, hostKey: at.host.key },
    { state: "paired", device: "device-7", hostKey: at.host.key },
  ])
  // What it asked, its own key signed: the door's nonce, that host key,
  // its origin, its key, its kind and its name.
  const { key, name, kind, sig } = at.heard.ask!
  expect({ name, kind }).toEqual({ name: "Safari on macOS", kind: "browser" })
  const asked = askMessage(at.nonce, at.host.key, "", key!, kind!, name!)
  expect(await signed(key!, asked, sig!)).toBe(true)
  // The key is one WebCrypto does not hand out.
  const pair = mine.held.get("key") as CryptoKeyPair
  expect(pair.privateKey.extractable).toBe(false)

  // Paired, it is kept: the door, as that device, signing with that key.
  expect(await device.paired()).toEqual({
    device: "device-7",
    hostKey: at.host.key,
  })
  const address = await device.engine()
  if (!("door" in address)) throw new Error("no door")
  expect(address).toMatchObject({
    url: "ws://door/ws",
    door: { device: "device-7", hostKey: at.host.key },
  })
  expect(await signed(key!, "hello", await address.door.sign("hello"))).toBe(
    true
  )

  // Another browser on what this one keeps is the same device.
  const again = browserDevice(mine, () => "ws://door/ws")
  expect(await again.paired()).toEqual(await device.paired())
  // Forgotten, it asks again under the same key.
  await device.forget()
  await expect(device.engine()).rejects.toThrow("has not paired")
  expect(mine.held.get("key")).toBe(pair)
})

test("an asking that is stopped before its key is made opens no door", async () => {
  const at = await door()
  const device = browserDevice(kept(), () => "ws://door/ws")
  const heard = vi.fn()
  device.pair({ name: "Safari", kind: "browser" }, heard)()
  await new Promise((done) => setTimeout(done, 50))
  expect(at.heard.url).toBeUndefined()
  expect(heard).not.toHaveBeenCalled()
})

test("a browser keeps the machines it was handed, and reaches each at its own door as the device it is there", async () => {
  const mine = kept()
  const device = browserDevice(mine, () => "wss://arc.example.ts.net/ws")
  const told: string[][] = []
  const stop = device.hosts.follow((hosts) =>
    told.push(hosts.map((host) => `${host.name}:${host.state}`))
  )
  await vi.waitFor(() => expect(told).toEqual([[]]))
  const devbox = {
    name: "devbox",
    host_key: "host-devbox",
    door: "https://devbox.example.ts.net",
    device: "device-on-devbox",
  }
  const mac = {
    name: "M1PRO",
    host_key: "host-mac",
    door: "https://m1pro.example.ts.net:8443",
    device: "device-on-mac",
  }
  // Handed a door the page was not served for, it is served again.
  expect(await device.hosts.hand([devbox])).toBe(true)
  expect(told.at(-1)).toEqual(["devbox:live"])
  expect(await device.hosts.hand([devbox])).toBe(false)
  expect(await device.hosts.hand([devbox, mac])).toBe(true)
  expect(told.at(-1)).toEqual(["devbox:live", "M1PRO:live"])
  expect(told).toHaveLength(3)

  const address = await device.hosts.engine("M1PRO")
  if (!("door" in address)) throw new Error("no door")
  expect(address).toMatchObject({
    url: "wss://m1pro.example.ts.net:8443/ws",
    door: { device: "device-on-mac", hostKey: "host-mac" },
  })
  await expect(device.hosts.engine("elsewhere")).rejects.toThrow("not let in")

  // Kept: the next start has them before its machine says them, and one
  // taken away then needs no page served again.
  const again = browserDevice(mine, () => "wss://arc.example.ts.net/ws")
  expect((await again.hosts.engine("devbox")).url).toBe(
    "wss://devbox.example.ts.net/ws"
  )
  expect(await again.hosts.hand([mac])).toBe(false)
  await expect(again.hosts.engine("devbox")).rejects.toThrow("not let in")

  // Forgotten with the pairing.
  stop()
  await device.forget()
  expect(mine.held.has("machines")).toBe(false)
  expect(mine.held.has("names")).toBe(false)
  await expect(device.hosts.engine("M1PRO")).rejects.toThrow("not let in")
})

test("a browser reads a file's bytes at the door of the machine whose engine gave the token, and of a machine it was not handed nowhere", async () => {
  const mine = kept()
  const device = browserDevice(mine, () => "wss://arc.example.ts.net/ws")
  expect(device.bytes("f00d", "file", null)).toBe(
    "https://arc.example.ts.net/b/f00d"
  )
  expect(device.bytes("f00d", "page", null)).toBe(
    "https://arc.example.ts.net/p/f00d"
  )
  expect(device.bytes("f00d", "media", "M1PRO")).toBeNull()
  const mac = {
    name: "M1PRO",
    host_key: "host-mac",
    door: "https://m1pro.example.ts.net:8443",
    device: "device-on-mac",
  }
  await device.hosts.hand([mac])
  expect(device.bytes("f00d", "media", "M1PRO")).toBe(
    "https://m1pro.example.ts.net:8443/b/f00d"
  )
  // Kept, the next start reads them once it reads its machines.
  const again = browserDevice(mine, () => "wss://arc.example.ts.net/ws")
  await again.hosts.engine("M1PRO")
  expect(again.bytes("f00d", "page", "M1PRO")).toBe(
    "https://m1pro.example.ts.net:8443/p/f00d"
  )
  // A page served by the loopback's door reads it there.
  const local = browserDevice(kept(), () => "ws://127.0.0.1:7777/ws")
  expect(local.bytes("f00d", "file", null)).toBe("http://127.0.0.1:7777/b/f00d")
  // What is no door's address gives none, as it gives no socket.
  await device.hosts.hand([{ ...mac, door: "https://m1pro.example.ts.net/x" }])
  expect(device.bytes("f00d", "media", "M1PRO")).toBeNull()
  await device.forget()
  expect(device.bytes("f00d", "media", "M1PRO")).toBeNull()
})

test("a browser says the version its page was built as, and none of one built by hand (#3919)", async () => {
  const own = async (version: string | undefined) => {
    const device = browserDevice(
      kept(),
      () => "wss://arc.example.ts.net/ws",
      undefined,
      version
    )
    const mac = {
      name: "M1PRO",
      host_key: "host-mac",
      door: "https://m1pro.example.ts.net",
      device: "device-on-mac",
    }
    await device.hosts.hand([mac])
    const told = await new Promise<HostState[]>((take) =>
      device.hosts.follow(take)
    )
    return told.map((one) => one.state === "live" && one.own)
  }
  expect(await own("0.1791.0")).toEqual([{ build: null, version: "0.1791.0" }])
  for (const byHand of ["", "0.1.0", "0.0.0-local"])
    expect(await own(byHand)).toEqual([{ build: null, version: null }])
})

test("two machines of one name are two hosts, one handed twice is one, and one by its relay alone is none", () => {
  const machine = (host_key: string) => ({
    name: "arc",
    host_key,
    door: `https://${host_key}.example.ts.net`,
    device: "device",
  })
  const relayed = {
    name: "away",
    host_key: "c",
    relay: "https://relay.example.net",
    device: "device",
  }
  const by = keyedMachines([machine("a"), relayed, machine("b"), machine("a")])
  expect([...by].map(([key, one]) => [key, one.host_key])).toEqual([
    ["arc", "a"],
    ["arc 2", "b"],
  ])
  // Each keeps its key, whatever its place in the list, with no door for
  // now, or as none is handed for a moment (#5219).
  const named = new Map()
  const keys = (list: Parameters<typeof keyedMachines>[0]) =>
    [...keyedMachines(list, named)].map(([key, one]) => [key, one.host_key])
  const [a, b, c] = [machine("a"), machine("b"), machine("c")]
  const first = keys([a, b])
  expect(keys([c, b, a])).toEqual([["arc 3", "c"], ...first.toReversed()])
  expect(keys([])).toEqual([])
  expect(keys([{ ...a, door: undefined }, c, b])).toEqual([
    ["arc 3", "c"],
    ["arc 2", "b"],
  ])
  expect(keys([b, a])).toEqual(first.toReversed())
  // One that goes frees its own, and one renamed takes its new name.
  expect(keys([{ ...b, name: "box" }, c])).toEqual([
    ["box", "b"],
    ["arc", "c"],
  ])
})

test("two machines of one name keep their keys as the page is loaded again, handed in another order too (#5219)", async () => {
  const mine = kept()
  const arc = (host_key: string) => ({
    name: "arc",
    host_key,
    door: `https://${host_key}.example.ts.net`,
    device: "device",
  })
  const page = () => browserDevice(mine, () => "wss://here.example.ts.net/ws")
  const at = async (device: ReturnType<typeof page>, name: string) =>
    (await device.hosts.engine(name)).url
  // As a page from before kept them: with no names.
  mine.held.set("machines", [arc("a"), arc("b")])
  const first = page()
  expect(await at(first, "arc 2")).toBe("wss://b.example.ts.net/ws")
  await first.hosts.hand([arc("b"), arc("a")])
  expect(await at(first, "arc 2")).toBe("wss://b.example.ts.net/ws")
  const again = page()
  expect(await at(again, "arc")).toBe("wss://a.example.ts.net/ws")
  expect(await again.hosts.hand([arc("b"), arc("a")])).toBe(false)
  expect(await at(again, "arc 2")).toBe("wss://b.example.ts.net/ws")
})

/** A machine's look by a mark of its own, over glass with a picture, as
 * a machine with a desk serves it. */
const lookOf = (config: string) =>
  ({
    config,
    desk: {
      glass: true,
      material: "banda",
      sidebar: "desk",
      wallpaper: { path: "/home/person/wall.png", modified: 1 },
      wallpaper_dark: { path: "/home/person/night.png", modified: 1 },
    },
  }) as unknown as Look

/** Once what was answered has reached who waited for it. */
const answered = () => new Promise((done) => setTimeout(done))

/** An engine whose look the test answers: each `look.read` waits to be
 * `answer`ed, and `say` is the stream `look.changed`. */
function lookEngine() {
  const reads: {
    done: (look: Look) => void
    failed: (error: Error) => void
  }[] = []
  let say: (changed: { rev: string }) => void = () => undefined
  const stop = vi.fn()
  const heard: string[] = []
  const engine = {
    call: (method: string) => {
      heard.push(method)
      return new Promise<Look>((done, failed) => reads.push({ done, failed }))
    },
    stream: (
      _project: undefined,
      method: string,
      _params: object,
      onPiece: (changed: { rev: string }) => void
    ) => {
      heard.push(method)
      say = onPiece
      return stop
    },
  } as unknown as Parameters<typeof machineLook>[0]
  return { engine, reads, heard, stop, say: (rev: string) => say({ rev }) }
}

test("a browser's look is its machine's, read of its engine, with no glass and no picture: a tab has no desk (ADR 0146, decision 4)", async () => {
  const { engine, reads, heard } = lookEngine()
  const look = machineLook(engine)
  const first = look.current()
  expect(heard).toEqual(["look.read"])
  reads[0]!.done(lookOf("arc"))
  expect(await first).toEqual({
    config: "arc",
    desk: { glass: false, material: "banda", sidebar: "desk" },
  })
  // A machine that serves none, as one from before it did: no look, and
  // the page keeps Banda's own.
  const none = look.current()
  reads[1]!.failed(new Error("no such method"))
  expect(await none).toBeNull()
})

test("a browser follows its machine's look: each new rev is read again and told, the same rev said again, as after a reconnect, reads nothing, and the last read wins", async () => {
  const { engine, reads, heard, stop, say } = lookEngine()
  const told: string[] = []
  const end = machineLook(engine).listen((look) => {
    told.push(look.config)
    expect(look.desk.glass).toBe(false)
  })
  expect(heard).toEqual(["look.changed"])
  // First as it is, then on each change.
  say("r1")
  reads[0]!.done(lookOf("first"))
  await answered()
  expect(told).toEqual(["first"])
  // Heard again from its start once the connection is back: nothing new.
  say("r1")
  expect(reads).toHaveLength(1)
  // Two changes, the first answered after the second: only what the
  // machine shows now is told.
  say("r2")
  say("r3")
  reads[2]!.done(lookOf("third"))
  reads[1]!.done(lookOf("second"))
  await answered()
  expect(told).toEqual(["first", "third"])
  // One that did not read is asked again when it is said again.
  say("r4")
  reads[3]!.failed(new Error("lost"))
  await answered()
  say("r4")
  reads[4]!.done(lookOf("fourth"))
  await answered()
  expect(told).toEqual(["first", "third", "fourth"])
  end!()
  expect(stop).toHaveBeenCalled()
})

test("a browser opened by an invitation's link asks with its proof", async () => {
  const at = await door()
  const secret = base64url(crypto.getRandomValues(new Uint8Array(32)))
  const device = browserDevice(
    kept(),
    () => "ws://door/ws",
    () => ({
      hostKey: at.host.key,
      secret,
    })
  )
  await new Promise<void>((done) => {
    const stop = device.pair(
      { name: "Chrome on iPhone", kind: "phone" },
      (asking) => {
        if (asking.state !== "asked") return
        stop()
        done()
      }
    )
  })
  // Its proof of the secret, made over the door's nonce and its key.
  expect(at.heard.ask!.invited).toMatch(/^[\w-]{43}$/)
})

test("an invitation the door says is being used right now is kept to ask by again, and one refused for good is not (#2771)", async () => {
  const at = await door()
  const secret = base64url(crypto.getRandomValues(new Uint8Array(32)))
  // The page's link is read once: what it held is the device's to keep.
  let link: { hostKey: string; secret: string } | undefined = {
    hostKey: at.host.key,
    secret,
  }
  const device = browserDevice(
    kept(),
    () => "ws://door/ws",
    () => {
      const held = link
      link = undefined
      return held
    }
  )
  /** Asks, is refused by `code`, and says whether it held a proof. */
  const refused = (code: string) =>
    new Promise<boolean>((done) => {
      device.pair({ name: "Chrome on iPhone", kind: "phone" }, (asking) => {
        if (asking.state === "asked") at.refuse(code)
        if (asking.state === "refused")
          done(at.heard.ask!.invited !== undefined)
      })
    })
  expect(await refused("busy")).toBe(true)
  expect(await refused("forbidden")).toBe(true)
  expect(await refused("forbidden")).toBe(false)
})

test("an invitation of another machine than the one paired at this address asks anew, and forgets the old one only once paired", async () => {
  const at = await door()
  const mine = kept()
  mine.held.set("door", { device: "old", hostKey: "the-old-machine" })
  mine.held.set("machines", [{ name: "arc" }])
  const secret = base64url(crypto.getRandomValues(new Uint8Array(32)))
  const invited = { hostKey: at.host.key, secret }
  const device = browserDevice(
    mine,
    () => "ws://door/ws",
    () => invited
  )
  expect(await device.paired()).toBeUndefined()
  // Nothing is forgotten on the link's word alone.
  expect(mine.held.get("door")).toEqual({
    device: "old",
    hostKey: "the-old-machine",
  })
  await new Promise<void>((done) => {
    device.pair({ name: "Chrome on iPhone", kind: "phone" }, (asking) => {
      if (asking.state === "asked") void at.allow("device-9")
      if (asking.state === "paired") done()
    })
  })
  expect(mine.held.get("door")).toEqual({
    device: "device-9",
    hostKey: at.host.key,
  })
  expect(mine.held.has("machines")).toBe(false)
  expect(mine.held.has("names")).toBe(false)
  // One of the machine it paired with keeps the pairing.
  const same = kept()
  same.held.set("door", { device: "d", hostKey: "k" })
  const again = browserDevice(
    same,
    () => "ws://door/ws",
    () => ({ hostKey: "k", secret })
  )
  expect(await again.paired()).toEqual({ device: "d", hostKey: "k" })
})

test("a page that forgets its pairing keeps the one another tab has made since (#2057)", async () => {
  const mine = kept()
  mine.held.set("door", { device: "old", hostKey: "the-old-machine" })
  const device = browserDevice(mine, () => "ws://door/ws")
  expect(await device.paired()).toMatchObject({ device: "old" })
  const made = { device: "new", hostKey: "the-machine-there-now" }
  mine.held.set("door", made)
  await device.forget()
  expect(mine.held.get("door")).toEqual(made)
  // The page starts over, and comes in by it.
  const again = browserDevice(mine, () => "ws://door/ws")
  expect(await again.paired()).toEqual(made)
})

/** An engine whose road the test drives: `ask` is a request on
 * `window.requests`, and `calls` what the page called. */
function roadEngine() {
  const calls: [string, unknown][] = []
  const held: { method: string; params: unknown }[] = []
  let ask: (request: object) => void = () => undefined
  let status: (status: { state: string }) => void = () => undefined
  const stop = vi.fn()
  const engine = {
    watch: (watcher: typeof status) => {
      status = watcher
      watcher({ state: "open" })
      return () => (status = () => undefined)
    },
    call: (method: string, params: unknown) => {
      calls.push([method, params])
      return Promise.resolve(null)
    },
    stream: (
      _project: undefined,
      method: string,
      params: unknown,
      onPiece: (request: object) => void
    ) => {
      held.push({ method, params })
      ask = onPiece
      return stop
    },
  } as unknown as Engine
  const request = (id: number, method: string, params: unknown) =>
    ask({
      id,
      method,
      params,
      project: "p",
      by: { person: "ann" },
      within: 10_000,
    })
  const now = (state: string) => status({ state })
  return { engine, calls, held, stop, request, now }
}

/** What hears a tab's events, by their names alone: Node's own
 * `EventTarget` forgets no listener added to be heard on its way down. */
function heard() {
  const by = new Map<string, Set<() => void>>()
  return {
    addEventListener: (name: string, listener: () => void) =>
      by.set(name, (by.get(name) ?? new Set()).add(listener)),
    removeEventListener: (name: string, listener: () => void) =>
      by.get(name)?.delete(listener),
    fire: (name: string) => by.get(name)?.forEach((listener) => listener()),
  }
}

/** A tab's window, as far as its touches go. */
function tabOf() {
  const document = Object.assign(heard(), {
    visibilityState: "hidden" as DocumentVisibilityState,
  })
  return Object.assign(heard(), { document })
}

test("a tab at a door holds its machine's road, saying it can act, and runs what keys.act asks as the Window's action, answered by the request it came as (P1-7, #4185)", async () => {
  const { engine, calls, held, stop, request } = roadEngine()
  const act = browserAct(tabOf() as unknown as Window)
  const asked: ActAsk[] = []
  const stopped = act.asked((one) => asked.push(one), engine)
  expect(held).toEqual([
    { method: "window.requests", params: { can: ["act"] } },
  ])

  request(7, "keys.act", { action: "pane.pick", args: { project: "a" } })
  request(8, "keys.act", { action: "no.such" })
  // Each by the tab's own number: a request's starts again with its engine.
  expect(asked).toEqual([
    { id: 0, action: "pane.pick", args: { project: "a" } },
    { id: 1, action: "no.such" },
  ])
  act.answer({ id: 1, refused: "Banda's window has no action no.such." })
  act.answer({ id: 0 })
  // Answered once: a second answer of the same goes nowhere.
  act.answer({ id: 0 })
  // What a tab cannot do, as drive Banda's browser, is refused by name;
  // args that are no action's are refused as main refuses them.
  request(9, "browser.tabs", null)
  request(10, "keys.act", { action: "pane.pick", args: ["a"] })
  await answered()
  expect(calls).toEqual([
    [
      "window.answer",
      {
        request: 8,
        error: {
          code: "conflict",
          message: "Banda's window has no action no.such.",
        },
      },
    ],
    ["window.answer", { request: 7, ok: null }],
    [
      "window.answer",
      {
        request: 9,
        error: {
          code: "not_found",
          message: 'Banda\'s window answers no "browser.tabs".',
        },
      },
    ],
    [
      "window.answer",
      {
        request: 10,
        error: { code: "invalid", message: "keys.act names no action." },
      },
    ],
  ])
  expect(asked).toHaveLength(2)
  stopped?.()
  expect(stop).toHaveBeenCalledOnce()
})

test("what a tab was asked is forgotten as its asker stops waiting, or the connection it came on goes: an answer after it is said to no one (P1-7, #4185)", () => {
  vi.useFakeTimers()
  try {
    const { engine, calls, request, now } = roadEngine()
    const act = browserAct(tabOf() as unknown as Window)
    act.asked(() => undefined, engine)
    request(1, "keys.act", { action: "overview.toggle" })
    vi.advanceTimersByTime(10_000)
    request(2, "keys.act", { action: "overview.toggle" })
    now("lost")
    act.answer({ id: 0 })
    act.answer({ id: 1 })
    expect(calls).toEqual([])
  } finally {
    vi.useRealTimers()
  }
})

test("a tab says the Person touched it at most once in five seconds, the last never lost, and nothing once it stops holding (P1-7, #4185)", () => {
  vi.useFakeTimers()
  try {
    const { engine, calls } = roadEngine()
    const tab = tabOf()
    const stopped = browserAct(tab as unknown as Window).asked(
      () => undefined,
      engine
    )
    const touches = () =>
      calls.filter(([method]) => method === "window.touched").length
    tab.fire("pointerdown")
    tab.fire("keydown")
    tab.fire("focus")
    expect(touches()).toBe(1)
    vi.advanceTimersByTime(TOUCH)
    expect(touches()).toBe(2)
    vi.advanceTimersByTime(TOUCH)
    // A tab that is hidden is not touched by being so; shown, it is.
    tab.document.fire("visibilitychange")
    expect(touches()).toBe(2)
    tab.document.visibilityState = "visible"
    tab.document.fire("visibilitychange")
    expect(touches()).toBe(3)
    vi.advanceTimersByTime(TOUCH)
    stopped?.()
    tab.fire("pointerdown")
    tab.document.fire("visibilitychange")
    expect(touches()).toBe(3)
  } finally {
    vi.useRealTimers()
  }
})

test("a tab saves a copy as a download, and says it began: this door's token and a data: URL straight to the disk, another door's fetched once, and one refused says so (#4447)", async () => {
  const links: { href: string; download: string; clicked: number }[] = []
  const on = {
    location: { href: "http://door/", origin: "http://door" },
    document: {
      createElement: () => {
        const link = { href: "", download: "", clicked: 0 }
        links.push(link)
        return Object.assign(link, { click: () => link.clicked++ })
      },
    },
    setTimeout: vi.fn(),
  } as unknown as Window
  const fetching = vi.fn(() => Promise.resolve(new Response("bytes")))
  vi.stubGlobal("fetch", fetching)
  for (const [url, name] of [
    ["data:text/csv;base64,YQ==", "a.csv"],
    ["http://door/b/t1", "b.txt"],
  ] as const) {
    expect(await download(url, name, on)).toBe("downloading")
    expect(links.at(-1)).toMatchObject({
      href: url,
      download: name,
      clicked: 1,
    })
  }
  expect(fetching).not.toHaveBeenCalled()
  // Another door's bytes: the browser downloads no other origin's link.
  expect(await download("http://arc/b/t2", "c.txt", on)).toBe("downloading")
  expect(fetching).toHaveBeenCalledOnce()
  expect(links.at(-1)).toMatchObject({ download: "c.txt", clicked: 1 })
  expect(links.at(-1)!.href).toMatch(/^blob:/)
  vi.stubGlobal("fetch", () =>
    Promise.resolve(new Response("", { status: 404 }))
  )
  await expect(download("http://arc/b/t3", "d.txt", on)).rejects.toThrow(
    "d.txt was not saved."
  )
  expect(links).toHaveLength(3)
})

test("a tab says it is shown again as its document is, and not as it is hidden (#4457)", () => {
  const heard = new Set<() => void>()
  vi.stubGlobal("document", {
    visibilityState: "hidden",
    addEventListener: (_: string, listener: () => void) => heard.add(listener),
    removeEventListener: (_: string, listener: () => void) =>
      heard.delete(listener),
  })
  const take = vi.fn()
  const stop = browserDevice(kept(), () => "ws://door/ws").hosts.shown(take)
  for (const listener of heard) listener()
  expect(take).not.toHaveBeenCalled()
  ;(document as { visibilityState: string }).visibilityState = "visible"
  for (const listener of heard) listener()
  expect(take).toHaveBeenCalledOnce()
  stop()
  expect(heard.size).toBe(0)
})
