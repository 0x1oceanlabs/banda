import type { ProjectId, ProjectSummary } from "@banda/contract"
import type { Listed } from "@banda/ui/pane"
import type { Stand } from "@banda/ui/status"
import { expect, test } from "vitest"
import type { Item, Piece } from "./flat"
import { itemKey, type Row } from "./rows"
import { letIn, stillOf } from "./still"

const project = { id: "s" as ProjectId, name: "S" } as ProjectSummary
const row = (id: string, stand: Stand, title = id): Row => ({
  project,
  listed: { id, title, mark: "rest", changed: 0 } as Listed,
  stand,
})
/** The card of `one`, drawn in the part of `stand`. */
const card = (one: Row, stand: Stand = one.stand): Item => ({
  kind: "card",
  key: itemKey(one),
  region: "region:Tasks",
  block: stand,
  stand,
  entry: { row: one, at: 0 },
})
const piece = (block: Piece): Item => ({
  kind: "piece",
  key: block.key,
  region: "region:Tasks",
  piece: block,
})
const head = (count: number) =>
  piece({ kind: "head", key: "turn:head", label: "Your turn", count })
const zero = piece({ kind: "zero", key: "zero", working: 0 })
/** What `items` draw: each piece's key, and each card's part and Thread. */
const shape = (items: readonly Item[]) =>
  items.map((item) =>
    item.kind === "piece"
      ? item.key
      : `${item.block}:${item.entry.row.listed.id}`
  )

test("the order drawn is kept as the cards change places, and what each says is fresh", () => {
  const drawn = [
    head(2),
    card(row("a", "turn")),
    card(row("b", "turn")),
    card(row("c", "open")),
  ]
  const renamed = row("a", "open", "A, renamed")
  const fresh = [
    head(2),
    card(row("c", "turn")),
    card(row("b", "turn")),
    card(renamed),
  ]
  const still = stillOf(drawn, fresh)
  expect(shape(still)).toEqual(["turn:head", "turn:a", "turn:b", "open:c"])
  const [, a] = still
  expect(a?.kind === "card" && a.entry.row).toBe(renamed)
})

test("a card that left the tab goes at once, and so does a piece the list no longer has", () => {
  const drawn = [
    head(2),
    card(row("a", "turn")),
    card(row("b", "turn")),
    piece({ kind: "divider", key: "divider" }),
    card(row("c", "open")),
  ]
  const fresh = [head(1), card(row("b", "turn"))]
  const still = stillOf(drawn, fresh)
  expect(shape(still)).toEqual(["turn:head", "turn:b"])
  expect(still[0]).toBe(fresh[0])
})

test("a card put off or archived goes at once, though the list has it still in an unfolded section, and waits there for the pointer to leave; one Later or the Archive had stays (#4830)", () => {
  const drawn = [
    head(3),
    card(row("a", "turn")),
    card(row("b", "turn")),
    card(row("c", "turn")),
    card(row("old", "later")),
  ]
  const fresh = [
    head(1),
    card(row("b", "turn")),
    card(row("a", "later")),
    card(row("old", "later")),
    card(row("c", "archived")),
  ]
  expect(shape(stillOf(drawn, fresh))).toEqual([
    "turn:head",
    "turn:b",
    "later:old",
  ])
  // Woken, it stays under the hand until the pointer leaves.
  const woken = [head(2), card(row("old", "turn")), card(row("b", "turn"))]
  expect(shape(stillOf(fresh, woken))).toEqual([
    "turn:head",
    "turn:b",
    "later:old",
  ])
})

test("a card new to the tab waits for its place", () => {
  const drawn = [head(1), card(row("a", "turn"))]
  const fresh = [
    head(2),
    card(row("new", "turn")),
    card(row("a", "turn")),
    card(row("other", "open")),
  ]
  expect(shape(stillOf(drawn, fresh))).toEqual(["turn:head", "turn:a"])
})

test("with no card left, the list is drawn as it is: inbox zero shows at once, and so does what came", () => {
  const drawn = [head(1), card(row("a", "turn"))]
  expect(stillOf(drawn, [zero])).toEqual([zero])
  const came = [head(1), card(row("new", "turn"))]
  expect(stillOf(drawn, came)).toEqual(came)
  expect(itemKey(row("a", "turn"))).toBe(":a")
})

test("the Arcs alone stand as their Person dropped them, under the pointer too; one new to them waits as any (ADR 0227, decision 6)", () => {
  const arc = (id: string) => {
    const one = row(id, "open")
    return piece({
      kind: "arc",
      key: itemKey(one),
      row: one,
      look: { look: "idle" },
      calls: false,
    })
  }
  const seen = card(row("t", "turn"))
  const drawn = [arc("a"), arc("b"), arc("c"), seen]
  const fresh = [arc("c"), arc("new"), arc("a"), arc("b"), seen]
  expect(shape(stillOf(drawn, fresh))).toEqual(
    shape([arc("c"), arc("a"), arc("b"), seen])
  )
})

/** `item`, in the section `name`. */
const within = (name: string, item: Item): Item => ({
  ...item,
  region: `section:${name}`,
})
const section = (name: string, count: number) =>
  within(
    name,
    piece({
      kind: "section",
      key: `section:${name}`,
      label: name,
      count,
      folded: false,
    })
  )
const turnOf = (id: string) => within("turn", card(row(id, "turn")))
const openOf = (id: string) => within("open", card(row(id, "open")))
const workOf = (id: string) => within("working", card(row(id, "working")))
const anywhere = () => true
/** What `letIn` draws of `drawn`, with nothing come before. */
const held = (items: readonly Item[]) => ({ items, came: new Set<string>() })
const into = (
  drawn: readonly Item[],
  fresh: readonly Item[],
  below: Parameters<typeof letIn>[2]
) => letIn(held(drawn), fresh, below).items

test("a new card comes at its part's end, and the rest keep their order (#5778)", () => {
  const drawn = [
    section("turn", 2),
    turnOf("b"),
    turnOf("a"),
    section("open", 1),
    openOf("o"),
  ]
  const fresh = [
    section("turn", 3),
    turnOf("new"),
    turnOf("a"),
    turnOf("b"),
    section("open", 2),
    openOf("late"),
    openOf("o"),
  ]
  const came = into(drawn, fresh, anywhere)
  const order = [
    "section:turn",
    "turn:b",
    "turn:a",
    "turn:new",
    "section:open",
    "open:o",
    "open:late",
  ]
  expect(shape(came)).toEqual(order)
  // It stays there, whatever comes next.
  expect(shape(stillOf(came, fresh))).toEqual(order)
  expect(into(came, fresh, anywhere)).toBe(came)
})

test("a part not drawn yet comes whole with its first card, after the part before it", () => {
  const drawn = [section("turn", 1), turnOf("a"), section("panes", 1)]
  const fresh = [
    section("turn", 1),
    turnOf("a"),
    section("working", 2),
    workOf("w"),
    workOf("x"),
    section("panes", 1),
  ]
  expect(shape(into(drawn, fresh, anywhere))).toEqual(shape(fresh))
  const first = [section("turn", 1), turnOf("a"), ...drawn.slice(2)]
  expect(shape(into(drawn.slice(2), first, anywhere))).toEqual(shape(first))
})

test("a new card waits where it would move what is at the pointer, and is asked of the row it follows", () => {
  const drawn = [
    section("turn", 1),
    turnOf("a"),
    section("open", 1),
    openOf("o"),
  ]
  const fresh = [
    section("turn", 2),
    turnOf("a"),
    turnOf("new"),
    section("open", 2),
    openOf("o"),
    openOf("late"),
  ]
  const asked: (string | undefined)[] = []
  const came = into(drawn, fresh, (key) => {
    asked.push(key)
    return key === ":o"
  })
  expect(asked).toEqual([":a", ":o"])
  expect(shape(came)).toEqual([...shape(drawn), "open:late"])
  expect(into(drawn, fresh, () => false)).toBe(drawn)
})

test("what is put off or archived, a child at work and an Arc's line wait as before", () => {
  const drawn = [section("working", 1), workOf("a")]
  const child = workOf("child")
  const fresh = [
    section("working", 2),
    workOf("a"),
    child.kind === "card"
      ? {
          ...child,
          entry: {
            ...child.entry,
            child: { parent: "a", under: true as const },
          },
        }
      : child,
    within("later", card(row("later", "later"))),
    within("archive", card(row("old", "archived"))),
  ]
  expect(into(drawn, fresh, anywhere)).toBe(drawn)
})

test("one that came goes on to its next part's end, and no other does, unless the pointer is at it or below it", () => {
  const drawn = [
    section("turn", 1),
    turnOf("a"),
    section("working", 1),
    workOf("w"),
  ]
  const begun = [
    section("turn", 1),
    turnOf("a"),
    section("working", 2),
    workOf("w"),
    workOf("new"),
  ]
  const came = letIn(held(drawn), begun, anywhere)
  expect(shape(came.items)).toEqual(shape(begun))
  // Both are done: the one that was there before the pointer came stays.
  const done = [
    section("turn", 3),
    turnOf("new"),
    turnOf("w"),
    turnOf("a"),
    section("working", 1),
    workOf("x"),
  ]
  const items = stillOf(came.items, done)
  const next = letIn({ ...came, items }, done, anywhere)
  expect(shape(next.items)).toEqual([
    "section:turn",
    "turn:a",
    "turn:new",
    "section:working",
    "working:w",
    "working:x",
  ])
  const at = letIn({ ...came, items }, done, (key) => key !== ":w")
  expect(shape(at.items)).not.toContain("turn:new")
  expect(shape(at.items)).toContain("working:new")
})

test("one that came goes on though its next part is not drawn and it was the last of the part before (#5778)", () => {
  const drawn = [section("pinned", 0), section("turn", 1), turnOf("a")]
  const first = [
    section("pinned", 0),
    section("turn", 2),
    turnOf("a"),
    turnOf("new"),
  ]
  const came = letIn(held(drawn), first, anywhere)
  const then = [
    section("pinned", 0),
    section("turn", 1),
    turnOf("a"),
    section("open", 1),
    openOf("new"),
  ]
  const items = stillOf(came.items, then)
  expect(shape(letIn({ ...came, items }, then, anywhere).items)).toEqual(
    shape(then)
  )
})

test("many that come at once are let in in one go, each asked by the drawn row it stands after", () => {
  const drawn = [section("open", 1), openOf("o")]
  const many = Array.from({ length: 80 }, (_, i) => openOf(`n${i}`))
  const fresh = [section("open", 81), openOf("o"), ...many]
  const came = letIn(held(drawn), fresh, (key) => key === ":o")
  expect(came.items).toHaveLength(82)
  expect(letIn(came, fresh, anywhere)).toBe(came)
})

test("in a group, a part not drawn yet stands after the one before it, not under what works", () => {
  const at = (item: Item) => ({ ...item, region: "group:s" })
  const group = at(
    piece({
      kind: "group",
      key: "group:s",
      folded: false,
      mark: "rest",
      waiting: 0,
      working: 1,
    })
  )
  const drawn = [group, at(card(row("w", "working")))]
  const fresh = [
    group,
    at(card(row("asks", "turn"))),
    at(card(row("w", "working"))),
  ]
  expect(shape(into(drawn, fresh, anywhere))).toEqual(shape(fresh))
})

test("the open Task comes with its Panes' rows, as one block", () => {
  const paneOf = (id: string): Item => ({
    kind: "piece",
    key: `pane:${id}`,
    region: "section:turn",
    piece: {
      kind: "pane",
      key: `pane:${id}`,
      pane: { id } as never,
      under: "block",
    },
  })
  const open = { ...turnOf("new"), open: { folded: false } } as Item
  const drawn = [section("turn", 1), turnOf("a")]
  const fresh = [
    section("turn", 2),
    turnOf("a"),
    open,
    paneOf("p"),
    paneOf("q"),
  ]
  const came = into(drawn, fresh, anywhere)
  expect(shape(came)).toEqual(shape(fresh))
  expect(shape(stillOf(came, fresh))).toEqual(shape(fresh))
})

test("a part that comes stands after the cards held from a part that is no more", () => {
  const drawn = [
    section("turn", 1),
    turnOf("a"),
    section("open", 1),
    openOf("o"),
  ]
  const fresh = [
    section("turn", 2),
    turnOf("a"),
    turnOf("o"),
    section("working", 1),
    workOf("w"),
  ]
  const items = stillOf(drawn, fresh)
  expect(shape(into(items, fresh, anywhere))).toEqual([
    "section:turn",
    "turn:a",
    "open:o",
    "section:working",
    "working:w",
  ])
})
