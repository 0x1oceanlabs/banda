import { expect, test } from "vitest"
import type { ProjectSummary } from "@banda/contract"
import { type Entry, entriesOf, machinesTo } from "./CardMenu"

/** Another Project to move to, from one of the Person's own. */
const MOVES = { moves: true }

test("the card's menu by place: Open, its acts, its names, Copy and Show folder; Delete… in the Archive alone (ADR 0098, decision 14)", () => {
  const base: Entry[][] = [
    ["open", "beside", "side"],
    ["archive", "later", "unread"],
    ["rename", "fork", "move"],
    ["copy", "folder"],
  ]
  // Done and seen, in Open.
  expect(entriesOf("open", { mark: "done", seen: true }, MOVES)).toEqual(base)
  // A window of its own in place of beside, on the desktop's new window.
  expect(
    entriesOf("open", { mark: "done" }, { ...MOVES, windows: "window" })[0]
  ).toEqual(["open", "window", "side"])
  // Done and unseen, in Your turn: Mark as read.
  expect(entriesOf("turn", { mark: "done", seen: false }, MOVES)[1]).toEqual([
    "archive",
    "later",
    "read",
  ])
  // Nothing finished to see: no Mark as unread.
  expect(entriesOf("turn", { mark: "failed" }, MOVES)[1]).toEqual([
    "archive",
    "later",
  ])
  // No other Project to go to: no Move to Project, and nothing greyed.
  expect(
    entriesOf("open", { mark: "done", seen: true }, { moves: false })[2]
  ).toEqual(["rename", "fork"])
})

test("an asking card has no Archive, as its engine archives none that asks, nor Mark as unread, and does not fork; it moves, once its turn ends", () => {
  expect(entriesOf("turn", { mark: "asking", seen: true }, MOVES)).toEqual([
    ["open", "beside", "side"],
    ["later"],
    ["rename", "move"],
    ["copy", "folder"],
  ])
})

test("a working card: Later…, Later — when done and Stop, in Archive's place; it does not fork, and moves once its turn ends", () => {
  expect(entriesOf("working", { mark: "working" }, MOVES)).toEqual([
    ["open", "beside", "side"],
    ["later", "done", "stop"],
    ["rename", "move"],
    ["copy", "folder"],
  ])
})

test("a card its Person only reads has what changes nothing, wherever it stands (#4286)", () => {
  const all = { ...MOVES, scratch: true, pins: true, arc: true }
  const read = {
    seen: true,
    manages: false,
    waitsOn: [{ label: "#7", since: 0 }],
  }
  for (const [stand, mark] of [
    ["turn", "asking"],
    ["turn", "done"],
    ["open", "idle"],
    ["working", "working"],
    ["later", "done"],
    ["archived", "done"],
  ] as const)
    expect(entriesOf(stand, { mark, ...read }, all), stand).toEqual([
      ["open", "beside"],
      ["copy", "folder"],
    ])
})

test("in Later, Wake now, then Later… for another time", () => {
  expect(entriesOf("later", { mark: "done", seen: true }, MOVES)[1]).toEqual([
    "wake",
    "later",
  ])
  // Put off at work, it does not fork.
  expect(entriesOf("later", { mark: "working" }, MOVES)[2]).toEqual([
    "rename",
    "move",
  ])
})

test("Stop waiting, after Later…, only while the Task waits on something (#3323)", () => {
  const waitsOn = [{ label: "#7", since: 0 }]
  expect(entriesOf("waits_on", { mark: "done", waitsOn }, MOVES)[1]).toEqual([
    "archive",
    "later",
    "stop-waiting",
  ])
  expect(entriesOf("working", { mark: "working", waitsOn }, MOVES)[1]).toEqual([
    "later",
    "done",
    "stop-waiting",
    "stop",
  ])
  expect(entriesOf("turn", { mark: "done" }, MOVES).flat()).not.toContain(
    "stop-waiting"
  )
  expect(
    entriesOf("archived", { mark: "done", waitsOn }, MOVES).flat()
  ).not.toContain("stop-waiting")
})

test("in the Archive: Unarchive, and Delete… last, on its own", () => {
  expect(entriesOf("archived", { mark: "done", seen: true }, MOVES)).toEqual([
    ["open", "beside"],
    ["unarchive"],
    ["rename", "fork", "move"],
    ["copy", "folder"],
    ["delete"],
  ])
  for (const stand of ["turn", "open", "working", "later"] as const)
    expect(entriesOf(stand, { mark: "done" }, MOVES).flat()).not.toContain(
      "delete"
    )
})

test("Pin, or Unpin on one pinned, on its own after its acts, where the list has Pinned alone; none in the Archive (#3773)", () => {
  const pins = { ...MOVES, pins: true }
  const pinned = { mark: "done", seen: true, pinned: 1 } as const
  expect(entriesOf("open", { mark: "done", seen: true }, pins)).toEqual([
    ["open", "beside", "side"],
    ["archive", "later", "unread"],
    ["pin"],
    ["rename", "fork", "move"],
    ["copy", "folder"],
  ])
  for (const stand of ["turn", "open", "working", "later"] as const)
    expect(entriesOf(stand, pinned, pins)[2]).toEqual(["unpin"])
  expect(entriesOf("archived", pinned, pins).flat()).not.toContain("unpin")
  // The old window's list has no section for it.
  expect(entriesOf("open", pinned, MOVES).flat()).not.toContain("unpin")
})

test("what its engine says may not be done is not offered: a viewer's card has no Archive, Pin nor Delete… (P1-11)", () => {
  const pins = { ...MOVES, pins: true }
  const can = { archive: false, delete: false, pin: false }
  const viewer = { mark: "done", seen: true, can } as const
  for (const stand of ["turn", "open", "archived"] as const) {
    const offered = entriesOf(stand, viewer, pins).flat()
    for (const entry of ["archive", "pin", "unpin", "delete"] as const)
      expect(offered).not.toContain(entry)
  }
  // Where it says yes, as of an archived Task that came back since.
  const back = { ...viewer, can: { ...can, archive: true, pin: true } }
  expect(entriesOf("open", back, pins)[1]).toContain("archive")
  expect(entriesOf("open", back, pins)[2]).toEqual(["pin"])
})

test("another machine's card: what its host does, and nothing of this machine's folders nor the title's field (#3773)", () => {
  const far = { moves: true, scratch: true, pins: true, far: true }
  expect(entriesOf("open", { mark: "done", seen: true }, far)).toEqual([
    ["open", "beside", "side"],
    ["archive", "later", "unread"],
    ["pin"],
    ["fork"],
    ["copy"],
  ])
  expect(entriesOf("working", { mark: "working" }, far)).toEqual([
    ["open", "beside", "side"],
    ["later", "done", "stop"],
    ["pin"],
    ["copy"],
  ])
})

test("in No Project: Make a Project from it…, last of its names, whatever it does (ADR 0046)", () => {
  const scratch = { moves: true, scratch: true }
  expect(entriesOf("open", { mark: "done", seen: true }, scratch)[2]).toEqual([
    "rename",
    "fork",
    "move",
    "make",
  ])
  expect(entriesOf("turn", { mark: "asking" }, scratch)[2]).toEqual([
    "rename",
    "move",
    "make",
  ])
})

test("Make this Arc… where the menu offers it, after Make a Project, on another machine's Task too (#2742, row 74)", () => {
  const rest = { mark: "done", seen: true } as const
  const here = { moves: true, scratch: true, arc: true }
  expect(entriesOf("open", rest, here)[2]).toEqual([
    "rename",
    "fork",
    "move",
    "make",
    "arc",
  ])
  expect(entriesOf("open", rest, { ...here, far: true })[2]).toEqual([
    "fork",
    "arc",
  ])
})

test("an Arc's line: what fits a chat its folder keeps, and the main one is never archived; an archived one, and a list with no folder, have a Task's (#3924)", () => {
  const folder = { moves: true, scratch: true, pins: true, arc: true }
  const rest = { mark: "done", seen: true } as const
  const arc = { ...rest, arc: {} }
  const main = { ...rest, arc: { main: true } } as const
  expect(entriesOf("open", arc, folder)).toEqual([
    ["open", "beside", "side"],
    ["archive", "unread"],
    ["rename", "arc"],
    ["copy", "folder"],
  ])
  expect(entriesOf("open", main, { ...folder, arc: false })).toEqual([
    ["open", "beside", "side"],
    ["unread"],
    ["rename"],
    ["copy", "folder"],
  ])
  expect(entriesOf("working", { ...arc, mark: "working" }, folder)[1]).toEqual([
    "stop",
  ])
  expect(entriesOf("later", arc, folder)[1]).toEqual(["wake"])
  // One that asks is neither archived nor unread, and has no Later to say.
  expect(entriesOf("turn", { ...arc, mark: "asking" }, folder)[1]).toEqual([
    "rename",
    "arc",
  ])
  expect(entriesOf("archived", arc, folder)).toEqual(
    entriesOf("archived", rest, folder)
  )
  expect(entriesOf("open", arc, MOVES)).toEqual(entriesOf("open", rest, MOVES))
})

test("Move to Project lists each other machine under its name, an away one with no Projects", () => {
  const project = (id: string) => ({ id, name: id }) as ProjectSummary
  const arc = { name: "arc", icon: "server" as const }
  const mini = { name: "mini", icon: "desktop" as const }
  expect(
    machinesTo([
      { state: "live", projects: [project("s1")] },
      { host: "arc", named: arc, state: "live", projects: [project("a1")] },
      { host: "mini", named: mini, state: "away", projects: [project("m1")] },
    ])
  ).toEqual([
    { host: "arc", named: arc, away: false, projects: [project("a1")] },
    { host: "mini", named: mini, away: true, projects: [] },
  ])
  // With this machine alone, or outside a Window, there is none.
  expect(machinesTo([{ state: "live", projects: [] }])).toEqual([])
  expect(machinesTo(undefined)).toEqual([])
})

test("Close gets a group of its own only when offered, and there is no Unarchive for a closed Task (#3425)", () => {
  const can = { archive: true, pin: true, delete: false, close: true }
  const shared = entriesOf(
    "turn",
    { mark: "done", can },
    { ...MOVES, pins: true }
  )
  expect(shared.slice(1, 4)).toEqual([["archive", "later"], ["close"], ["pin"]])
  const closed = entriesOf(
    "archived",
    {
      mark: "done",
      archived: "closed",
      can: { ...can, close: false, reopen: true },
    },
    MOVES
  ).flat()
  expect(closed).not.toContain("unarchive")
  expect(closed).not.toContain("close")
  expect(closed).not.toContain("move")
  // Held on a closed Task: the call can be read but the Task stays closed.
  const held = entriesOf(
    "turn",
    { mark: "asking", archived: "closed", can },
    { ...MOVES, pins: true }
  ).flat()
  expect(held).toContain("open")
  for (const act of [
    "unarchive",
    "close",
    "archive",
    "later",
    "side",
    "pin",
    "move",
  ])
    expect(held).not.toContain(act)
  // Undo must not take a previous personal archive off.
  expect(
    entriesOf("archived", { mark: "done", archived: "mine", can }, MOVES).flat()
  ).not.toContain("close")
})
