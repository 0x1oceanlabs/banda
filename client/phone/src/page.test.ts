import { base64url } from "@banda/contract"
import { phoneSaid, type PhoneSays } from "@banda/contract/phone"
import { expect, test } from "vitest"

import { link, ORIGIN } from "./link"
import { bridge, deaths } from "./page"
import { fakeNative, keyPair } from "./testing"

const bytes = (text: string) => new TextEncoder().encode(text)
const later = () => new Promise((resolve) => setTimeout(resolve, 0))

/** A page's bridge over a link with no phone under it, paired with the
 * machine of the host key `H0ST`; what the view was given to write, by
 * the token it was written for. */
function shown() {
  const native = fakeNative()
  const made = link(native)
  const paired = {
    device: "device-1",
    hostKey: "H0ST",
    address: native.machine("H0ST", "http://relay"),
  }
  const said: { token: string; says: PhoneSays }[] = []
  const told: unknown[] = []
  const page = bridge(made, paired, {
    say: (token, line) => {
      const says = phoneSaid(line)
      if (!says) throw new Error(`the phone wrote what does not read: ${line}`)
      said.push({ token, says })
    },
    told: (tells) => told.push(tells),
  })
  const heard = (token: string, message: object) =>
    page.heard(JSON.stringify({ ...message, token }))
  return { native, link: made, paired, page, said, told, heard }
}

const hello = (hostKey: string, origin: string) =>
  `banda-door/hello/1\ndoor-nonce\n${hostKey}\n${origin}\nmine`

test("the page is told its place: the machine the phone paired with, at the link's origin", async () => {
  const { page, heard, said, paired, link } = shown()
  page.loaded("t1")
  heard("t1", { says: "place", id: 1 })
  await later()
  expect(said).toEqual([
    {
      token: "t1",
      says: {
        says: "answer",
        id: 1,
        ok: {
          url: paired.address,
          // One origin, said by the frame's sessions and the page's: the
          // link's (ADR 0202, decision 5).
          origin: link.runs.origin(),
          device: "device-1",
          hostKey: "H0ST",
        },
      },
    },
  ])
  expect(link.runs.origin()).toBe(ORIGIN)
})

test("a line with no token, another's, or before any load is answered with nothing", async () => {
  const { page, heard, said, told, native } = shown()
  heard("t1", { says: "place", id: 1 })
  page.loaded("t1")
  page.heard(JSON.stringify({ says: "place", id: 2 }))
  heard("guess", { says: "place", id: 3 })
  heard("", { says: "title", title: "from a nested document" })
  heard("guess", { says: "open", socket: 1, url: "anything" })
  page.heard("not json")
  await later()
  expect(said).toEqual([])
  expect(told).toEqual([])
  expect(native.opened.size).toBe(0)
})

test("the device's key signs only the page's hello to its machine's door, from the link's origin", async () => {
  const { page, heard, said, native } = shown()
  page.loaded("t1")
  const asked = [
    hello("H0ST", ORIGIN),
    // Another machine's door, another origin, another message, or one
    // with more to it: none.
    hello("0THER", ORIGIN),
    hello("H0ST", "https://page.banda.invalid"),
    hello("H0ST", ""),
    "banda-door/welcome/1\nmine\ndevice",
    "banda-door/ask/1\na\nb\nc\nd\nphone\ne",
    `${hello("H0ST", ORIGIN)}\nmore`,
    "pay Bob",
  ]
  asked.forEach((message, at) => heard("t1", { says: "sign", id: at, message }))
  await later()
  // Each answers by its ask's `id`, in whatever order.
  const answers = said
    .map(({ says }) => says as Extract<PhoneSays, { says: "answer" }>)
    .sort((one, other) => one.id - other.id)
  expect(answers[0]).toEqual({
    says: "answer",
    id: 0,
    ok: native.sign(asked[0]!),
  })
  expect(answers.slice(1).map((says) => "refused" in says)).toEqual(
    asked.slice(1).map(() => true)
  )
})

test("a socket opens to the paired machine alone, and carries text both ways", async () => {
  const { page, heard, said, native, paired } = shown()
  page.loaded("t1")
  heard("t1", { says: "open", socket: 7, url: "machine:0THER@http://relay" })
  heard("t1", { says: "open", socket: 8, url: "wss://elsewhere.example" })
  await later()
  expect(native.opened.size).toBe(0)
  expect(said.map(({ says }) => says)).toEqual([
    { says: "closed", socket: 7 },
    { says: "closed", socket: 8 },
  ])
  said.length = 0

  heard("t1", { says: "open", socket: 1, url: paired.address })
  const [[id, opened]] = [...native.opened]
  expect(opened!.address).toBe(paired.address)
  native.heard({ socket: id!, ev: "open", road: "relay" })
  native.heard({ socket: id!, ev: "text", text: "a challenge" })
  heard("t1", { says: "send", socket: 1, text: "a hello" })
  // A number the page gave no socket sends nowhere.
  heard("t1", { says: "send", socket: 2, text: "nowhere" })
  heard("t1", { says: "close", socket: 1 })
  expect(opened!.sent).toEqual(["a hello"])
  expect(opened!.closed).toBe(true)
  expect(said.map(({ says }) => says)).toEqual([
    { says: "opened", socket: 1 },
    { says: "text", socket: 1, text: "a challenge" },
    { says: "closed", socket: 1 },
  ])
})

test("a page whose renderer dies again and again is not loaded without end", () => {
  const life = deaths()
  // Two deaths in a row load it anew; the third asks the Person.
  expect([life.died(0), life.died(1_000), life.died(2_000)]).toEqual([
    true,
    true,
    false,
  ])
  expect(life.died(3_000)).toBe(false)
  // The Person asked again: the row starts anew.
  life.again()
  expect(life.died(4_000)).toBe(true)
  expect(life.died(5_000)).toBe(true)
  // A page that lived a while died of something new.
  expect(life.died(5_000 + 61_000)).toBe(true)
  expect(life.died(5_000 + 62_000)).toBe(true)
  expect(life.died(5_000 + 63_000)).toBe(false)
})

test("a document holds a few sockets and no more, and a number in use opens none", () => {
  const { page, heard, said, native, paired } = shown()
  page.loaded("t1")
  for (const socket of [1, 2, 3, 4, 4, 5])
    heard("t1", { says: "open", socket, url: paired.address })
  expect(native.opened.size).toBe(4)
  // The second `open` of 4 is dropped with no word: a `closed` for it
  // the page would take for the first's, which is open.
  expect(said.map(({ says }) => says)).toEqual([{ says: "closed", socket: 5 }])
})

test("a load ends the sockets and the asks of the document before it", async () => {
  const { page, heard, said, native, paired } = shown()
  page.loaded("t1")
  heard("t1", { says: "open", socket: 1, url: paired.address })
  heard("t1", { says: "sign", id: 1, message: hello("H0ST", ORIGIN) })
  // The page loads again before the answer is written.
  page.loaded("t2")
  await later()
  const [[id, old]] = [...native.opened]
  expect(old!.closed).toBe(true)
  // What the old socket still hears, and the old document's token, reach
  // no one.
  native.heard({ socket: id!, ev: "text", text: "late" })
  heard("t1", { says: "place", id: 2 })
  await later()
  expect(said).toEqual([])

  // The new document counts from the start, and is answered as itself.
  heard("t2", { says: "open", socket: 1, url: paired.address })
  heard("t2", { says: "place", id: 1 })
  await later()
  expect(native.opened.size).toBe(2)
  expect(said.map(({ token }) => token)).toEqual(["t2"])

  // The page gone, its renderer dead or its screen closed: the same end.
  page.gone()
  expect([...native.opened.values()].every(({ closed }) => closed)).toBe(true)
  heard("t2", { says: "place", id: 2 })
  await later()
  expect(said).toHaveLength(1)
})

test("the checks a WebView cannot make are the link's, with bytes as base64url", async () => {
  const { page, heard, said } = shown()
  const host = keyPair()
  page.loaded("t1")
  const message = base64url(bytes("a challenge"))
  heard("t1", {
    says: "verify",
    id: 1,
    publicKey: host.key,
    message,
    sig: host.sign("a challenge"),
  })
  heard("t1", {
    says: "verify",
    id: 2,
    publicKey: host.key,
    message,
    sig: host.sign("another"),
  })
  await later()
  const answers = new Map(
    said.map(({ says }) => [
      "id" in says ? says.id : -1,
      says as Extract<PhoneSays, { says: "answer" }>,
    ])
  )
  expect(answers.get(1)).toMatchObject({ ok: true })
  expect(answers.get(2)).toMatchObject({ ok: false })
})

test("what the page says of its Pane is told to the place that shows it", () => {
  const { page, heard, told } = shown()
  page.loaded("t1")
  heard("t1", { says: "title", title: "Fix the door" })
  heard("t1", {
    says: "opens",
    project: "p1",
    pane: { kind: "files.file", args: { path: "a.md" } },
  })
  expect(told).toEqual([
    { says: "title", title: "Fix the door" },
    {
      says: "opens",
      project: "p1",
      pane: { kind: "files.file", args: { path: "a.md" } },
    },
  ])
})
