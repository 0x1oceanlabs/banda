import type { Status } from "@banda/contract"
import type { ListedThread } from "@banda/contract/agents"
import { expect, test } from "vitest"

import { invitation } from "./pairing"
import { agoSaid, linkSaid, linksSaid, notAsked, rowSaid } from "./words"

const task = (over: object) =>
  ({ id: "a", title: "a", asking: [], ...over }) as unknown as ListedThread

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

test("of several machines the link is said only when none is reached", () => {
  const open = { state: "open" } as unknown as Status
  const lost = { state: "lost" } as unknown as Status
  // One machine reads as it did.
  expect(linksSaid([{ status: lost }], "no route")).toBe(
    linkSaid(lost, "no route")
  )
  expect(linksSaid([{ status: open, failed: "busy" }])).toBe("busy")
  expect(linksSaid([{ status: open }])).toBeUndefined()
  // One reached: nothing of the other's link, only a list that did not read.
  expect(linksSaid([{ status: lost }, { status: open }])).toBeUndefined()
  expect(linksSaid([{ status: lost }, { status: open, failed: "busy" }])).toBe(
    "busy"
  )
  // None reached: the first's.
  expect(linksSaid([{ status: lost }, { status: lost }])).toBe(linkSaid(lost))
  expect(linksSaid([])).toBeUndefined()
})
