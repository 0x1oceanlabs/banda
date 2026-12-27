import type { Status } from "@banda/contract"
import type { ListedThread } from "@banda/contract/agents"
import { keyNamed } from "@banda/core"
import { expect, test } from "vitest"

import { invitation } from "./pairing"
import {
  agoSaid,
  linkSaid,
  linksSaid,
  machineLabels,
  machineLines,
  notAsked,
  notPaired,
  rowSaid,
} from "./words"

const task = (over: object) =>
  ({ id: "a", title: "a", asking: [], ...over }) as unknown as ListedThread

test("a number given to a machine never hides one with that actual name", () => {
  const labels = machineLabels([
    { name: "first", named: keyNamed("arc") },
    { name: "second", named: keyNamed("arc") },
    { name: "third", named: keyNamed("arc (1)") },
  ])
  expect([...labels]).toEqual([
    ["first", "arc (2)"],
    ["second", "arc (3)"],
  ])
})

test("a time is short and still: now, minutes, hours, days", () => {
  const now = 1_000_000_000
  const ago = (seconds: number) => agoSaid(now - seconds * 1000, now)
  expect(ago(0)).toBe("now")
  expect(ago(59)).toBe("now")
  expect(ago(14 * 60 + 5)).toBe("14m")
  expect(ago(2 * 3600 + 59 * 60)).toBe("2h")
  expect(ago(3 * 86_400 + 5)).toBe("3d")
  // A clock that is behind the machine's says now, never a time to come.
  expect(ago(-30)).toBe("now")
})

test("a row says the word of what calls and what it is about, from what the Task carries", () => {
  expect(
    rowSaid(
      task({
        stands: { stand: "turn", calls: "asking" },
        asking: [{ item: "i", title: "Send 4 invoices to clients?" }],
        message: "Make the invoices",
      })
    )
  ).toEqual({ word: "Asks", text: "Send 4 invoices to clients?" })
  expect(
    rowSaid(
      task({
        stands: { stand: "turn", calls: "held" },
        asking: [{ item: "i", title: "Let it in?", held: "Site: the copy" }],
      })
    )
  ).toEqual({ word: "Held", text: "Site: the copy" })
  // Done, failed and woke say what the Task was last asked to do: its
  // first line.
  expect(
    rowSaid(
      task({
        stands: { stand: "turn", calls: "done" },
        message: "Rewrite the hero\nand the three plans",
      })
    )
  ).toEqual({ word: "Done", text: "Rewrite the hero" })
  expect(rowSaid(task({ stands: { stand: "turn", calls: "failed" } }))).toEqual(
    { word: "Failed", text: "" }
  )
  // A Question and a held message on one Task: the word's own is said.
  const both = [
    { item: "h", title: "Let it in?", held: "Site: the copy" },
    { item: "q", title: "Send 4 invoices?" },
  ]
  expect(
    rowSaid(task({ stands: { stand: "turn", calls: "asking" }, asking: both }))
  ).toEqual({ word: "Asks", text: "Send 4 invoices?" })
  expect(
    rowSaid(task({ stands: { stand: "turn", calls: "held" }, asking: both }))
  ).toEqual({ word: "Held", text: "Site: the copy" })
  expect(rowSaid(task({ message: "  " }))).toBeUndefined()
  expect(rowSaid(task({ message: "Read the mail" }))).toEqual({
    text: "Read the mail",
  })
})

const KEY = "k".repeat(43)
const SECRET = "s".repeat(43)
const said = (text: string) => {
  const read = invitation(text)
  return typeof read === "object" ? undefined : notAsked(read)
}

test("a link that does not read is said to be cut short or mistyped, never one of the two alone (#4345)", () => {
  const unread = /cut short or mistyped/
  // Cut short on its way.
  expect(said(`https://relay.example/#${KEY}.${SECRET.slice(0, 20)}`)).toMatch(
    unread
  )
  // Whole, with a character no key has.
  expect(said(`https://relay.example/#${KEY.slice(1)}!.${SECRET}`)).toMatch(
    unread
  )
})

test("a text that is no door's link is said to be no invitation's link", () => {
  for (const text of ["hello", `#${KEY}.${SECRET}`, "https://relay.example/"])
    expect(said(text)).toBe("This is not an invitation's link.")
  // A whole link that reads is asked, and nothing is said of it.
  expect(said(`https://relay.example/#${KEY}.${SECRET}`)).toBeUndefined()
})

test("other relays, other link failures and the machine keep their own reasons", () => {
  const banda = "https://relay.banda.so"
  const unknown =
    "the relay refuses this device (this relay does not know this key)"
  const lost = { state: "lost" } as const
  expect(notPaired(lost, "https://relay.banda.so.example", unknown)).toContain(
    unknown
  )
  const other = "the relay refuses this device (not authorized)"
  expect(notPaired(lost, "https://relay.example", other)).toContain(other)
  expect(notPaired(lost, banda, unknown)).toContain("Scan a new invitation.")
  expect(notPaired(lost, banda, unknown)).not.toContain("add it")
  expect(notPaired(lost, banda)).toMatch(/^The machine did not answer\./)
  const refusal = { code: "expired", message: "Invitation expired." } as const
  expect(notPaired({ state: "refused", refusal }, banda, unknown)).toBe(
    refusal.message
  )
})

test("of several machines the link is said only when none is reached", () => {
  const open = { state: "open" } as unknown as Status
  const lost = { state: "lost" } as unknown as Status
  // One machine reads as it did.
  expect(linksSaid([{ status: lost }], "no route")).toEqual({
    text: linkSaid(lost, "no route"),
    action: "retry",
  })
  expect(linksSaid([{ status: open, failed: "busy" }])).toEqual({
    text: "busy",
  })
  expect(linksSaid([{ status: open }])).toBeUndefined()
  // One reached: nothing of the other's link, only a list that did not read.
  expect(linksSaid([{ status: lost }, { status: open }])).toBeUndefined()
  expect(
    linksSaid([{ status: lost }, { status: open, failed: "busy" }])
  ).toEqual({ text: "busy" })
  const refused: Status = {
    state: "refused",
    refusal: { code: "revoked", message: "Device removed." },
  }
  expect(
    linksSaid([{ status: refused }, { status: open, failed: "busy" }])
  ).toEqual({ text: linkSaid(refused), action: "pair" })
  // Never claim to have a snapshot when neither has been heard.
  expect(linksSaid([{ status: lost }, { status: lost }])).toEqual({
    text: "Can't reach your machines. Trying again…",
    action: "retry",
  })
  expect(
    linksSaid([{ status: lost, asOf: Date.now() }, { status: lost }])?.text
  ).toContain("Inbox as it was at")
  expect(
    linksSaid([
      { status: { state: "connecting" } },
      { status: { state: "connecting" } },
    ])
  ).toEqual({ text: "Connecting to your machines…" })
  expect(linksSaid([])).toBeUndefined()
})

test("the Inbox names the machines reached together, and the one away separately", () => {
  const status = { state: "open" } as Status
  expect(
    machineLines([
      { name: "arc", status },
      { name: "devbox", status },
      { name: "mac", status: { state: "away" } },
    ])
  ).toEqual([
    { name: "arc, devbox", open: true },
    { name: "mac away", open: false },
  ])
})
