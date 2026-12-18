import { expect, test } from "vitest"
import { type Before, nextBefore } from "./before"

test("the Task before is the one the card showed last, the key's going back makes the one left the one before, and one closed since is passed over (#4264)", () => {
  const open = new Set(["a", "b", "c"])
  const stands = (entry: string) => open.has(entry)
  let was: Before = { follows: 0 }
  was = nextBefore(was, "a", stands, { follows: 0 })
  expect(was).toEqual({ now: "a", follows: 0 })
  was = nextBefore(was, "b", stands, { follows: 0 })
  expect(was).toEqual({ now: "b", before: "a", follows: 0 })
  // Drawn again, the same Task changes nothing.
  expect(nextBefore(was, "b", stands, { follows: 0 })).toBe(was)
  // Back to a: b is the one before, so the key goes forth again.
  was = nextBefore(was, "a", stands, { follows: 0 })
  expect(was).toEqual({ now: "a", before: "b", follows: 0 })
  // a closes and the card shows c: the way back is to b, still open.
  open.delete("a")
  was = nextBefore(was, "c", stands, { follows: 0 })
  expect(was).toEqual({ now: "c", before: "b", follows: 0 })
})

test("a Task a link opened has the way back until the card leaves it, by anything (#4264)", () => {
  const stands = () => true
  let was: Before = { follows: 3 }
  was = nextBefore(was, "a", stands, { follows: 3 })
  expect(was.linked).toBeUndefined()
  // A link in a's chat opens b.
  was = nextBefore(was, "b", stands, { to: "b", follows: 4 })
  expect(was).toEqual({ now: "b", before: "a", linked: "b", follows: 4 })
  // Left, by the way back or another, it is quiet again.
  was = nextBefore(was, "a", stands, { to: "b", follows: 4 })
  expect(was.linked).toBeUndefined()
  was = nextBefore(was, "b", stands, { to: "b", follows: 4 })
  expect(was.linked).toBeUndefined()
})

test("a link to the Task the card shows already, or one that opened nothing, marks no Task the card turns to after (#4264)", () => {
  const stands = () => true
  let was: Before = { follows: 0 }
  was = nextBefore(was, "a", stands, { follows: 0 })
  // A link in a tab's chat to a, the lead: seen, and spent.
  was = nextBefore(was, "a", stands, { to: "a", follows: 1 })
  expect(was).toEqual({ now: "a", follows: 1 })
  was = nextBefore(was, "b", stands, { to: "a", follows: 1 })
  expect(was.linked).toBeUndefined()
  // A link that went to a Pane the card does not lead with.
  was = nextBefore(was, "c", stands, { to: "d", follows: 2 })
  expect(was.linked).toBeUndefined()
})
