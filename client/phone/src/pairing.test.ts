import { runsOn } from "@banda/contract"
import { challengeMessage, pairedMessage } from "@banda/contract/door"
import { afterEach, expect, test } from "vitest"

import { drafts, type Drafts } from "./drafts"
import { link } from "./link"
import {
  type Asking,
  invitation,
  kept,
  owner,
  pair,
  scanned,
  type Paired,
} from "./pairing"
import { type Fake, fakeNative, keyPair } from "./testing"
import { notPaired } from "./words"

const SECRET = "s".repeat(43)
let restore: (() => void) | undefined
afterEach(() => restore?.())

/** A machine's door on the fake link: it challenges, and pairs who asks. */
function door(native: Fake, host = keyPair(), says = host.key) {
  const protocol = { min: 1, max: 1 }
  native.door = (socket, sent) => {
    const say = (frame: object) =>
      native.heard({ socket, ev: "text", text: JSON.stringify(frame) })
    if (sent === undefined) {
      native.heard({ socket, ev: "open", road: "relay" })
      const sig = host.sign(challengeMessage("nonce", says, 1, protocol))
      return say({
        type: "challenge",
        nonce: "nonce",
        host_key: says,
        time: 1,
        protocol,
        sig,
      })
    }
    const asks = JSON.parse(sent) as { type: string; key: string }
    if (asks.type !== "ask") return
    say({ type: "asked", code: "1234", until: 2 })
    const sig = host.sign(pairedMessage("nonce", asks.key, "device-1"))
    say({ type: "paired", device: "device-1", sig })
  }
  return host
}

type Step = {
  state: Asking["state"]
  paired: Paired | undefined
  said: string | undefined
}

const asked = (
  native: Fake,
  text: string,
  previous?: Drafts,
  onAsked?: () => void
) =>
  new Promise<Step[]>((done) => {
    const started = link(native)
    restore = runsOn(started.runs)
    const states: Step[] = []
    const stop = pair(
      native,
      started,
      text,
      "Phone",
      (asking, relay, paired) => {
        states.push({
          state: asking.state,
          paired,
          said: notPaired(asking, relay, started.why()),
        })
        if (asking.state === "asked") onAsked?.()
        else done(states)
      },
      previous
    )
    if (typeof stop !== "function") done(states)
  })

test("an invitation's link names the relay, the machine and the secret", () => {
  const key = "k".repeat(43)
  expect(invitation(` https://relay.example/#${key}.${SECRET} `)).toEqual({
    relay: "https://relay.example",
    invited: { hostKey: key, secret: SECRET },
  })
  expect(invitation(`https://relay.example/#${key}.short`)).toBe("cut")
  expect(
    invitation(`https://relay.example/settings#${key}.${SECRET}`)
  ).toBeUndefined()
  expect(invitation(`#${key}.${SECRET}`)).toBeUndefined()
  expect(invitation("https://relay.example/")).toBeUndefined()
})

test("the phone pairs by an invitation and keeps the pairing", async () => {
  const native = fakeNative()
  const host = door(native)
  const states = await asked(native, `http://relay:1/#${host.key}.${SECRET}`)

  expect(states.map((asking) => asking.state)).toEqual(["asked", "paired"])
  const address = native.machine(host.key, "http://relay:1")
  expect(kept(native)).toEqual({
    device: "device-1",
    hostKey: host.key,
    address,
    scoped: true,
  })
  expect(states[1]?.paired).toEqual(kept(native))
  expect(native.opened.get(1)).toMatchObject({
    address,
    invitation: SECRET,
    closed: true,
  })
  expect(native.read("paired.json")).not.toContain(SECRET)
  const asks = JSON.parse(native.opened.get(1)!.sent[0]) as Record<
    string,
    unknown
  >
  expect(asks).toMatchObject({
    type: "ask",
    kind: "phone",
    name: "Phone",
    key: native.start("test"),
  })
  expect(asks.invited).toBe(
    native.hmac(SECRET, `banda-door/invited/1\nnonce\n${String(asks.key)}`)
  )
})

test("a door that proves another machine's key pairs nothing", async () => {
  const native = fakeNative()
  const invited = keyPair()
  door(native)
  const states = await asked(native, `http://relay:1/#${invited.key}.${SECRET}`)

  expect(states.map((asking) => asking.state)).toEqual(["refused"])
  expect(kept(native)).toBeUndefined()
})

test("a text that is no invitation asks no door", async () => {
  const native = fakeNative()
  expect(await asked(native, "hello")).toEqual([])
  expect(native.opened.size).toBe(0)
})

test("a link the link's crate refuses is said mistyped, and asks no door", () => {
  const native = fakeNative()
  native.machine = () => {
    throw Object.assign(new Error("not a key"), { code: "ERR_LINK_FAILED" })
  }
  const text = `https://relay.example/#${keyPair().key}.${SECRET}`
  expect(pair(native, link(native), text, "Phone", () => {})).toBe("cut")
  expect(native.opened.size).toBe(0)
})

test("what fails for another reason than the link's text is not called its fault", () => {
  const native = fakeNative()
  native.machine = () => {
    throw new Error("the link's module is not in this build")
  }
  const text = `https://relay.example/#${keyPair().key}.${SECRET}`
  expect(() => pair(native, link(native), text, "Phone", () => {})).toThrow(
    "not in this build"
  )
})

test("what was kept is read only when it is whole", () => {
  const native = fakeNative()
  native.write("paired.json", "{not json")
  expect(kept(native)).toBeUndefined()
  native.write("paired.json", JSON.stringify({ device: "d", hostKey: "h" }))
  expect(kept(native)).toBeUndefined()
})

test("Pair explains the old relay’s manual list (#4971)", async () => {
  const native = fakeNative()
  native.door = (socket) =>
    native.heard({
      socket,
      ev: "closed",
      why: "the relay refuses this device (not authorized)",
    })
  const text = `https://relay.banda.so/#${keyPair().key}.${SECRET}`
  const states = await asked(native, text)
  expect(states.map((step) => step.state)).toEqual(["lost"])
  expect(states[0]?.said).toBe(
    "This phone is not let in yet. Ask whoever set up your machines to add it, then scan a new invitation."
  )
  expect(kept(native)).toBeUndefined()
})

test("cancel, refusal and a failed write leave the current pairing usable", async () => {
  const native = fakeNative()
  const old = { hostKey: "before", address: "from before", device: "phone" }
  native.write("paired.json", JSON.stringify(old))
  const previous = drafts(native, owner(old), true)
  const host = door(native)
  const url = `http://relay:1/#${host.key}.${SECRET}`
  const started = link(native)
  restore = runsOn(started.runs)
  const stop = pair(
    native,
    started,
    url,
    "Phone",
    () => {
      throw new Error("cancelled")
    },
    previous
  )
  expect(typeof stop).toBe("function")
  if (typeof stop === "function") stop()
  await new Promise((resolve) => setTimeout(resolve, 0))
  expect(kept(native)).toEqual(old)
  restore()
  const refused = await asked(
    native,
    `http://relay:1/#${keyPair().key}.${SECRET}`,
    previous
  )
  expect(refused.at(-1)?.state).toBe("refused")
  expect(kept(native)).toEqual(old)
  restore?.()
  const write = native.write
  native.write = () => {
    throw new Error("read-only")
  }
  const failed = await asked(native, url, previous)
  expect(failed.at(-1)?.paired).toBeUndefined()
  expect(kept(native)).toEqual(old)
  restore?.()
  native.write = write
  const allowed = await asked(native, url, previous)
  expect(allowed.at(-1)?.paired?.hostKey).toBe(host.key)
  expect(kept(native)?.hostKey).toBe(host.key)
})

test("cancelling after asked ignores a paired answer already in the queue", async () => {
  const native = fakeNative()
  const old = { hostKey: "before", address: "from before", device: "phone" }
  native.write("paired.json", JSON.stringify(old))
  const previous = drafts(native, owner(old), true)
  previous.keep("new", "before")
  const host = door(native)
  const started = link(native)
  restore = runsOn(started.runs)
  const heard: Asking["state"][] = []
  const stop = pair(
    native,
    started,
    `http://relay:1/#${host.key}.${SECRET}`,
    "Phone",
    ({ state }) => {
      heard.push(state)
      if (state === "asked" && typeof stop === "function") stop()
    },
    previous
  )
  await new Promise((resolve) => setTimeout(resolve, 0))
  expect(heard).toEqual(["asked"])
  expect(kept(native)).toEqual(old)
  previous.keep("new", "after")
  expect(drafts(native, owner(old), true).of("new")).toBe("after")
})

test("a draft returned while pairing follows its old owner only", async () => {
  const native = fakeNative()
  const previous = drafts(native, "old", true)
  const host = door(native)
  const states = await asked(
    native,
    `http://relay:1/#${host.key}.${SECRET}`,
    previous,
    () => previous.keep("new", "returned")
  )
  const paired = states.at(-1)!.paired!
  expect(previous.afterPair(owner(paired)).of("new")).toBe("")
  expect(drafts(native, "old").of("new")).toBe("returned")
})

test("an unreadable or unsaved legacy draft spends no invitation", async () => {
  const native = fakeNative()
  const old = { hostKey: "before", address: "from before", device: "phone" }
  native.write("paired.json", JSON.stringify(old))
  const previous = drafts(native, owner(old), true)
  previous.keep("new", "private")
  const host = door(native)
  const url = `http://relay:1/#${host.key}.${SECRET}`
  const { read, write } = native
  native.read = () => {
    throw new Error("locked")
  }
  await expect(asked(native, url, previous)).rejects.toThrow("locked")
  restore?.()
  native.read = read
  native.write = () => {
    throw new Error("full")
  }
  await expect(asked(native, url, previous)).rejects.toThrow("full")
  restore?.()
  expect(native.opened.size).toBe(0)
  expect(kept(native)).toEqual(old)
  expect(drafts(native, owner(old), true).of("new")).toBe("private")
  native.write = write
  native.read = (name) => {
    if (name === "paired.json") throw new Error("already read")
    return read(name)
  }
  const allowed = await asked(native, url, previous)
  native.read = read
  const next = kept(native)!
  expect(allowed.at(-1)?.paired).toEqual(next)
  expect(next.scoped).toBe(true)
  expect(drafts(native, owner(old)).of("new")).toBe("private")
  expect(drafts(native, owner(next)).of("new")).toBe("")
})

test("the first QR frame fixes the address being confirmed without dialling", () => {
  const key = keyPair().key
  const text = `https://relay.example/#${key}.${SECRET}`
  const visit = { camera: true } as const
  const first = scanned(visit, visit, text)
  expect(first).toEqual({ text, relay: "https://relay.example" })
  expect(scanned(first, visit, text.replace("relay.", "other."))).toBe(first)
  const next = { camera: true } as const
  for (const current of ["start", "paste", "invalid", next] as const)
    expect(scanned(current, visit, text)).toBe(current)
  for (const other of [
    "not an invitation",
    "https://relay.example/",
    text.slice(0, -1),
    text.replace("https:", "http:"),
    text.replace("relay.", "user@relay."),
    text.replace("/#", "/other/../#"),
    text + "\n",
  ]) {
    expect(scanned(visit, visit, other)).toBe("invalid")
  }
})
