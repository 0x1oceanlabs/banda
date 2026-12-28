import type { Input } from "@banda/contract/browser"
import { expect, test } from "vitest"
import {
  Acts,
  buttonOf,
  Clicks,
  inPage,
  keyOf,
  modsOf,
  pastes,
  pointsOf,
  textOf,
} from "./acting"
import { fit } from "./watching"

const NONE = { altKey: false, ctrlKey: false, metaKey: false, shiftKey: false }

test("a place in the Pane is a place in the page, in its pixels, and none in the bars beside the picture", () => {
  // The Pane the page is laid out for: one to one.
  const whole = fit({ width: 800, height: 600 }, { width: 800, height: 600 })!
  expect(inPage({ x: 10, y: 20 }, whole)).toEqual({ x: 10, y: 20 })
  expect(inPage({ x: 800, y: 20 }, whole)).toBeNull()
  // A wider box: bars at the sides, and the page drawn at half its size.
  const sides = fit({ width: 400, height: 800 }, { width: 800, height: 400 })!
  expect(inPage({ x: 300, y: 0 }, sides)).toEqual({ x: 0, y: 0 })
  expect(inPage({ x: 350, y: 100 }, sides)).toEqual({ x: 100, y: 200 })
  expect(inPage({ x: 299, y: 100 }, sides)).toBeNull()
  expect(inPage({ x: 500, y: 100 }, sides)).toBeNull()
  // A taller one: bars above and below, the page drawn larger.
  const ends = fit({ width: 1280, height: 640 }, { width: 1600, height: 1000 })!
  expect(inPage({ x: 800, y: 500 }, ends)).toEqual({ x: 640, y: 320 })
  expect(inPage({ x: 800, y: 99 }, ends)).toBeNull()
  // A drag that left the picture is at the page's nearest place.
  expect(inPage({ x: 0, y: 500 }, sides, true)).toEqual({ x: 0, y: 799 })
  expect(inPage({ x: 900, y: -5 }, sides, true)).toEqual({ x: 399, y: 0 })
})

test("the keys held are CDP's bits, and a button is named", () => {
  expect(modsOf(NONE)).toBe(0)
  expect(modsOf({ ...NONE, altKey: true })).toBe(1)
  expect(modsOf({ ...NONE, ctrlKey: true })).toBe(2)
  expect(modsOf({ ...NONE, metaKey: true })).toBe(4)
  expect(modsOf({ ...NONE, shiftKey: true })).toBe(8)
  expect(modsOf({ ...NONE, ctrlKey: true, shiftKey: true })).toBe(10)
  expect([0, 1, 2, 3].map(buttonOf)).toEqual([
    "left",
    "middle",
    "right",
    "none",
  ])
})

test("a press soon after the last, where it was, is one click more", () => {
  const clicks = new Clicks()
  const at = { x: 100, y: 100 }
  expect(clicks.down("left", at, 0)).toBe(1)
  expect(clicks.count).toBe(1)
  expect(clicks.down("left", { x: 102, y: 99 }, 200)).toBe(2)
  expect(clicks.count).toBe(2)
  expect(clicks.down("left", at, 350)).toBe(3)
  // Too late, somewhere else, or another button: the first again.
  expect(clicks.down("left", at, 1000)).toBe(1)
  expect(clicks.down("left", { x: 140, y: 100 }, 1100)).toBe(1)
  expect(clicks.down("right", { x: 140, y: 100 }, 1200)).toBe(1)
})

test("on an Apple device ⌘ with A, C, X, V or Z goes as Ctrl, and no other key does", () => {
  const press = (code: string, key: string, held: Partial<typeof NONE>) => ({
    ...NONE,
    ...held,
    code,
    key,
    repeat: false,
  })
  for (const letter of ["A", "C", "X", "V", "Z"]) {
    const sent = keyOf(
      press(`Key${letter}`, letter.toLowerCase(), { metaKey: true }),
      "down",
      true
    )
    expect(sent).toEqual({
      kind: "key",
      what: "down",
      key: letter.toLowerCase(),
      code: `Key${letter}`,
      mods: 2,
      repeat: false,
    })
  }
  // By its place on a Cyrillic layout, by its letter on another Latin
  // one, and never by a sign (#5734).
  const mods = (code: string, key: string) =>
    keyOf(press(code, key, { metaKey: true }), "down", true).mods
  expect(mods("KeyC", "с")).toBe(2)
  expect(mods("KeyY", "z")).toBe(2)
  expect(mods("KeyZ", "y")).toBe(4)
  expect(mods("KeyZ", ";")).toBe(4)
  // Shift stays: ⌘⇧Z is redo.
  const redo = press("KeyZ", "Z", { metaKey: true, shiftKey: true })
  expect(keyOf(redo, "down", true).mods).toBe(10)
  // Another key keeps ⌘, and so does every key on another system.
  expect(keyOf(press("KeyL", "l", { metaKey: true }), "down", true).mods).toBe(
    4
  )
  expect(keyOf(press("KeyC", "c", { metaKey: true }), "down", false).mods).toBe(
    4
  )
  // A lift says no repeat.
  expect(
    keyOf({ ...press("KeyA", "a", {}), repeat: true }, "up", false).repeat
  ).toBe(false)
  expect(
    keyOf({ ...press("KeyA", "a", {}), repeat: true }, "down", false).repeat
  ).toBe(true)
})

test("Ctrl or ⌘ with V pastes, and so does Shift with Insert", () => {
  const v = { ...NONE, key: "v", code: "KeyV" }
  const insert = { ...NONE, key: "Insert", code: "Insert" }
  expect(pastes({ ...v, ctrlKey: true })).toBe(true)
  expect(pastes({ ...v, metaKey: true })).toBe(true)
  expect(pastes({ ...insert, shiftKey: true })).toBe(true)
  expect(pastes(v)).toBe(false)
  expect(pastes(insert)).toBe(false)
  expect(pastes({ ...v, ctrlKey: true, altKey: true })).toBe(false)
  // On a Cyrillic layout, and on Dvorak, where V is at another place and
  // K at its own (#5734).
  expect(pastes({ ...v, ctrlKey: true, key: "м" })).toBe(true)
  expect(pastes({ ...v, ctrlKey: true, code: "Period" })).toBe(true)
  expect(pastes({ ...v, ctrlKey: true, key: "k" })).toBe(false)
  // With Shift an Arabic layout has a sign there.
  expect(pastes({ ...v, ctrlKey: true, shiftKey: true, key: "{" })).toBe(true)
})

test("a touch says the fingers still on the page after it: none once the last lifted", () => {
  const drawn = fit({ width: 400, height: 800 }, { width: 200, height: 400 })!
  const corner = { x: 10, y: 50 }
  const finger = (identifier: number, clientX: number, clientY: number) => ({
    identifier,
    clientX,
    clientY,
  })
  // Two down: both, each where it is in the page.
  expect(
    pointsOf([finger(0, 60, 150), finger(1, 110, 250)], corner, drawn)
  ).toEqual([
    { id: 0, x: 100, y: 200 },
    { id: 1, x: 200, y: 400 },
  ])
  // One lifted: the other alone; the last lifted: none.
  expect(pointsOf([finger(1, 110, 250)], corner, drawn)).toEqual([
    { id: 1, x: 200, y: 400 },
  ])
  expect(pointsOf([], corner, drawn)).toEqual([])
  // A finger that slid off the picture is at the page's edge.
  expect(pointsOf([finger(0, 0, 150)], corner, drawn)).toEqual([
    { id: 0, x: 0, y: 200 },
  ])
})

test("a long text goes in pieces a call can carry, never cut inside a character", () => {
  expect(textOf("")).toEqual([])
  expect(textOf("abc")).toEqual([{ kind: "text", text: "abc" }])
  const long = "a".repeat(15_999) + "😀" + "b".repeat(10)
  const pieces = textOf(long) as Extract<Input, { kind: "text" }>[]
  expect(pieces.map((piece) => piece.text.length)).toEqual([15_999, 12])
  expect(pieces.map((piece) => piece.text).join("")).toBe(long)
})

const move = (x: number, buttons = 0): Input => ({
  kind: "pointer",
  what: "move",
  x,
  y: 0,
  button: "none",
  buttons,
  count: 0,
  mods: 0,
})
const press = (what: "down" | "up", x: number): Input => ({
  kind: "pointer",
  what,
  x,
  y: 0,
  button: "left",
  buttons: what === "down" ? 1 : 0,
  count: 1,
  mods: 0,
})
const wheel = (dx: number, dy: number, mods = 0): Input => ({
  kind: "wheel",
  x: 5,
  y: 5,
  dx,
  dy,
  mods,
})
const key = (name: string): Input => ({
  kind: "key",
  what: "down",
  key: name,
  code: name,
  mods: 0,
  repeat: false,
})

/** Acts whose calls the test ends itself. */
function sending() {
  const sent: Input[][] = []
  const ends: ((failed?: boolean) => void)[] = []
  const acts = new Acts(
    (inputs) =>
      new Promise<void>((done, fail) => {
        sent.push(inputs)
        ends.push((failed) => (failed ? fail(new Error("away")) : done()))
      })
  )
  /** Ends the call that flies, and lets the next begin. */
  const land = async (failed = false) => {
    ends.shift()!(failed)
    await new Promise((soon) => setTimeout(soon))
  }
  return { acts, sent, land }
}

test("one call flies at a time, and what happens meanwhile goes as the next, in order", async () => {
  const { acts, sent, land } = sending()
  acts.did(key("a"))
  expect(sent).toEqual([[key("a")]])
  acts.did(key("b"))
  acts.did(key("c"), key("d"))
  // Nothing more leaves while the first flies.
  expect(sent).toHaveLength(1)
  await land()
  expect(sent).toEqual([[key("a")], [key("b"), key("c"), key("d")]])
  await land()
  expect(sent).toHaveLength(2)
  // Idle again, an act goes at once.
  acts.did(key("e"))
  expect(sent[2]).toEqual([key("e")])
})

test("the moves that wait become the last one, and the wheel's turns one sum", async () => {
  const { acts, sent, land } = sending()
  acts.did(move(1))
  for (const x of [2, 3, 4, 5]) acts.did(move(x))
  acts.did(wheel(0, 10), wheel(2, 30), wheel(0, -5))
  for (const x of [6, 7]) acts.did(move(x))
  await land()
  expect(sent[1]).toEqual([move(5), wheel(2, 35), move(7)])
  // A wheel turned with another key held is another act, and so is a
  // move with another button held.
  acts.did(wheel(0, 1), wheel(0, 1, 2), move(8), move(9, 1))
  await land()
  expect(sent[2]).toEqual([wheel(0, 1), wheel(0, 1, 2), move(8), move(9, 1)])
})

test("a press and a lift are never dropped, and keep their place among the moves", async () => {
  const { acts, sent, land } = sending()
  acts.did(move(0))
  acts.did(move(1), move(2))
  acts.did(press("down", 2))
  acts.did(move(3, 1), move(4, 1), move(5, 1))
  acts.did(press("up", 5))
  acts.did(press("down", 5), press("up", 5))
  acts.did(move(6))
  await land()
  expect(sent[1]).toEqual([
    move(2),
    press("down", 2),
    move(5, 1),
    press("up", 5),
    press("down", 5),
    press("up", 5),
    move(6),
  ])
})

test("a finger's slides that wait become the last, between its touch and its lift", async () => {
  const touch = (
    what: "start" | "move" | "end",
    ...points: [number, number][]
  ): Input => ({
    kind: "touch",
    what,
    points: points.map(([id, x]) => ({ id, x, y: 0 })),
  })
  const { acts, sent, land } = sending()
  acts.did(key("a"))
  acts.did(touch("start", [0, 1]))
  acts.did(touch("move", [0, 2]), touch("move", [0, 3]))
  // A second finger down: its own act, and the slides of two are others.
  acts.did(touch("start", [0, 3], [1, 9]))
  acts.did(touch("move", [0, 4], [1, 8]), touch("move", [0, 5], [1, 7]))
  acts.did(touch("end", [1, 7]), touch("end"))
  await land()
  expect(sent[1]).toEqual([
    touch("start", [0, 1]),
    touch("move", [0, 3]),
    touch("start", [0, 3], [1, 9]),
    touch("move", [0, 5], [1, 7]),
    touch("end", [1, 7]),
    touch("end"),
  ])
})

test("a call that fails loses its acts alone, and one call carries what the engine takes", async () => {
  const { acts, sent, land } = sending()
  acts.did(key("a"))
  acts.did(key("b"))
  await land(true)
  expect(sent[1]).toEqual([key("b")])
  // Many acts, and much text, go in calls of a size.
  for (let at = 0; at < 450; at++) acts.did(key(String(at)))
  await land()
  expect(sent[2]).toHaveLength(200)
  await land()
  expect(sent[3]).toHaveLength(200)
  await land()
  expect(sent[4]).toHaveLength(50)
  acts.did(...textOf("x".repeat(40_000)), key("z"))
  await land()
  expect(sent[5]!.map((one) => one.kind)).toEqual(["text"])
  await land()
  expect(sent[6]!.map((one) => one.kind)).toEqual(["text"])
  await land()
  expect(sent[7]!.map((one) => one.kind)).toEqual(["text", "key"])
  // What waits is forgotten as the watch ends.
  acts.did(key("q"))
  acts.drop()
  await land()
  expect(sent).toHaveLength(8)
})

test("an input method's drafts that wait become the last, and a draft flies alone (#2023)", async () => {
  const { acts, sent, land } = sending()
  const draft = (text: string): Input => ({
    kind: "draft",
    text,
    start: text.length,
    end: text.length,
  })
  acts.did(key("a"))
  acts.did(key("b"), draft("に"))
  acts.did(draft("にほ"), draft("にほん"))
  await land()
  // An engine older than drafts refuses only the call that has one.
  expect(sent[1]).toEqual([key("b")])
  await land()
  expect(sent[2]).toEqual([draft("にほん")])
  // The text composed takes the place of a draft that waits.
  acts.did(draft("にほんご"))
  acts.did({ kind: "text", text: "日本語" }, key("c"))
  await land(true)
  expect(sent[3]).toEqual([{ kind: "text", text: "日本語" }, key("c")])
})
