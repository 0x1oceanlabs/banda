import { base64url } from "@banda/contract"
import { phoneSaid, type PhoneSays } from "@banda/contract/phone"
import { expect, test, vi } from "vitest"

import { link, ORIGIN } from "./link"
import { bridge, deaths } from "./page"
import { fakeNative, keyPair } from "./testing"

const bytes = (text: string) => new TextEncoder().encode(text)
/** A Task's route, as the frame gives the page: without its `#`. */
const ROUTE = "one/p/t"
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
  /** What the view was given to write, in order. */
  const says = () => said.map(({ says }) => says)
  /** The answer to the ask `id`. */
  const answer = (id: number) =>
    says().find(
      (says): says is Extract<PhoneSays, { says: "answer" }> =>
        says.says === "answer" && says.id === id
    )
  return { native, link: made, paired, page, said, says, answer, told, heard }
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
  heard("", {
    says: "title",
    route: `#${ROUTE}`,
    title: "from a nested document",
  })
  heard("guess", { says: "open", socket: 1, url: "anything" })
  page.heard("not json")
  await later()
  expect(said).toEqual([])
  expect(told).toEqual([])
  expect(native.opened.size).toBe(0)
})

test("the device's key signs only the page's hello to its machine's door, from the link's origin", async () => {
  const { page, heard, answer, native } = shown()
  page.loaded("t1")
  // What is a hello and what is none is `helloTo`'s, with its own test
  // in the contract: here, that the phone asks it of the machine it
  // paired with and of the link's origin, not the document's.
  const own = hello("H0ST", ORIGIN)
  heard("t1", { says: "sign", id: 0, message: own })
  heard("t1", {
    says: "sign",
    id: 1,
    message: hello("H0ST", "https://page.banda.invalid"),
  })
  heard("t1", { says: "sign", id: 2, message: hello("0THER", ORIGIN) })
  await later()
  expect(answer(0)).toEqual({ says: "answer", id: 0, ok: native.sign(own) })
  expect(answer(1)).toHaveProperty("refused")
  expect(answer(2)).toHaveProperty("refused")
})

test("a socket opens to the paired machine alone, and carries text both ways", async () => {
  const { page, heard, said, says, native, paired } = shown()
  page.loaded("t1")
  heard("t1", { says: "open", socket: 7, url: "machine:0THER@http://relay" })
  heard("t1", { says: "open", socket: 8, url: "wss://elsewhere.example" })
  await later()
  expect(native.opened.size).toBe(0)
  expect(says()).toEqual([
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
  expect(says()).toEqual([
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
  const { page, heard, says, native, paired } = shown()
  page.loaded("t1")
  for (const socket of [1, 2, 3, 4, 4, 5])
    heard("t1", { says: "open", socket, url: paired.address })
  expect(native.opened.size).toBe(4)
  // The second `open` of 4 is dropped with no word: a `closed` for it
  // the page would take for the first's, which is open.
  expect(says()).toEqual([{ says: "closed", socket: 5 }])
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
  const { page, heard, answer } = shown()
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
  expect(answer(1)).toMatchObject({ ok: true })
  expect(answer(2)).toMatchObject({ ok: false })
})

test("what the page says of its Pane is told to the place that shows it", () => {
  const { page, heard, told } = shown()
  page.loaded("t1")
  heard("t1", { says: "title", route: `#${ROUTE}`, title: "Fix the door" })
  heard("t1", {
    says: "opens",
    route: `#${ROUTE}`,
    project: "p1",
    pane: { kind: "files.file", args: { path: "a.md" } },
  })
  expect(told).toEqual([
    { says: "title", route: `#${ROUTE}`, title: "Fix the door" },
    {
      says: "opens",
      route: `#${ROUTE}`,
      project: "p1",
      pane: { kind: "files.file", args: { path: "a.md" } },
    },
  ])
})

test("what the Person wrote is told to the document there now, and the page says what became of it", async () => {
  const { page, heard, says, told } = shown()
  // No document yet: nothing is told.
  expect(await page.written("early", ROUTE)).toEqual({
    unsent: expect.any(String),
  })
  page.loaded("t1")
  // A document that has said nothing may not listen yet: what is written
  // waits for its first word.
  const first = page.written("hello", ROUTE)
  expect(says()).toEqual([])
  heard("t1", { says: "title", route: `#${ROUTE}`, title: "A Task" })
  const second = page.written("again", ROUTE)
  expect(says()).toEqual([
    { says: "written", id: 1, text: "hello", route: `#${ROUTE}` },
    { says: "written", id: 2, text: "again", route: `#${ROUTE}` },
  ])
  heard("t1", { says: "unsent", id: 2, why: "The machine is away." })
  heard("t1", { says: "sent", id: 1 })
  // A second word of one, and a word of none, are nothing.
  heard("t1", { says: "unsent", id: 1, why: "late" })
  heard("t1", { says: "sent", id: 9 })
  expect(await first).toEqual({ sent: true })
  expect(await second).toEqual({ unsent: "Not sent · The machine is away." })
  // What the page would write reaches the place, as its title does.
  heard("t1", {
    says: "writes",
    route: `#${ROUTE}`,
    text: "a line",
    quote: true,
  })
  expect(told).toEqual([
    { says: "title", route: `#${ROUTE}`, title: "A Task" },
    { says: "writes", route: `#${ROUTE}`, text: "a line", quote: true },
  ])
})

test("what waits for the page's word is unsent when the document goes, and a new one counts anew", async () => {
  const { page, heard, said } = shown()
  page.loaded("t1")
  const lost = page.written("hello", ROUTE)
  page.loaded("t2")
  // The page was not heard to say it went, nor that it did not.
  expect(await lost).toEqual({ unsent: expect.stringMatching(/^Not sure/) })
  // The old document's word of it is no word to the new one.
  heard("t2", { says: "title", route: `#${ROUTE}`, title: "A Task" })
  const anew = page.written("hello", ROUTE)
  heard("t1", { says: "sent", id: 1 })
  expect(said.at(-1)).toEqual({
    token: "t2",
    says: { says: "written", id: 1, text: "hello", route: `#${ROUTE}` },
  })
  page.gone()
  expect(await anew).toEqual({ unsent: expect.any(String) })
})

test("a page that says nothing of what was written leaves it unsent in time", async () => {
  vi.useFakeTimers()
  try {
    const { page, heard, says } = shown()
    page.loaded("t1")
    const slow = page.written("hello", ROUTE)
    vi.advanceTimersByTime(15_000)
    // The document never spoke, so it was never told: it did not go.
    expect(await slow).toEqual({ unsent: expect.stringMatching(/^Not sent/) })
    // What the box has back is not told to a document that speaks only now.
    heard("t1", { says: "title", route: `#${ROUTE}`, title: "A Task" })
    expect(says()).toEqual([])
    // One it was told and says nothing of may have gone all the same.
    const told = page.written("again", ROUTE)
    vi.advanceTimersByTime(15_000)
    expect(await told).toEqual({ unsent: expect.stringMatching(/^Not sure/) })
    // Its late word changes nothing.
    heard("t1", { says: "sent", id: 2 })
  } finally {
    vi.useRealTimers()
  }
})

test("the page is told what lies under the place's controls: each document as it first speaks, and again only as it changes", () => {
  const { page, heard, said } = shown()
  const unders = () =>
    said.filter(({ says }) => says.says === "under").map((one) => one)
  // No document yet, then one that has not spoken: nothing is told.
  page.under(95.6, 0)
  page.loaded("t1")
  page.under(96.4, 118.5)
  expect(unders()).toEqual([])
  // Its first word: the latest, in whole pixels, once.
  heard("t1", { says: "title", route: `#${ROUTE}`, title: "A Task" })
  heard("t1", { says: "title", route: `#${ROUTE}`, title: "A Task" })
  expect(unders()).toEqual([
    { token: "t1", says: { says: "under", top: 96, bottom: 119 } },
  ])
  // The same again is not told; the keyboard coming up is.
  page.under(96, 119.2)
  page.under(96, 410)
  expect(unders().map(({ says }) => says)).toEqual([
    { says: "under", top: 96, bottom: 119 },
    { says: "under", top: 96, bottom: 410 },
  ])
  // A new document is told as it first speaks, with no new measure.
  page.loaded("t2")
  expect(unders()).toHaveLength(2)
  heard("t2", { says: "place", id: 1 })
  expect(unders().at(-1)).toEqual({
    token: "t2",
    says: { says: "under", top: 96, bottom: 410 },
  })
})

test("whether a Question stands open reaches the place, as the Pane's title does", () => {
  const { page, heard, told } = shown()
  page.loaded("t1")
  heard("t1", { says: "asking", route: `#${ROUTE}`, open: true })
  heard("t1", { says: "asking", route: `#${ROUTE}`, open: false })
  heard("t1", { says: "asking", route: `#${ROUTE}` })
  expect(told).toEqual([
    { says: "asking", route: `#${ROUTE}`, open: true },
    { says: "asking", route: `#${ROUTE}`, open: false },
  ])
})
