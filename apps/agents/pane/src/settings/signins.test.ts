import { expect, test } from "vitest"
import type { AccountSignIn, HarnessView } from "@banda/contract/harnesses"
import { endingSoon, signInSaid, stripWords } from "./signins"

const DAY = 24 * 60 * 60 * 1000
// Monday, December 7, 2026, at noon, this machine's time.
const NOW = new Date(2026, 11, 7, 12).getTime()
const name = (id: string) => id.toUpperCase()
const signIn = (account: string, more: Partial<AccountSignIn> = {}) =>
  ({ account, copies: [], ...more }) as AccountSignIn
const entry = (id: string) =>
  ({ id, name: id.toUpperCase(), enabled: true }) as HarnessView

test("a healthy card says nothing; one far from its end says nothing", () => {
  expect(signInSaid(undefined, name, NOW)).toBeUndefined()
  expect(signInSaid(signIn("c1"), name, NOW)).toBeUndefined()
  expect(
    signInSaid(signIn("c1", { ends: NOW + 30 * DAY }), name, NOW)
  ).toBeUndefined()
})

test("five days ahead the card says the day, and red once it ended", () => {
  const said = (ends: number) => signInSaid(signIn("c2", { ends }), name, NOW)
  expect(said(NOW + 2 * DAY)).toEqual({
    tone: "warn",
    line: "Sign-in ends on Wednesday",
  })
  expect(said(NOW + 3 * 60 * 60 * 1000)?.line).toBe("Sign-in ends today")
  expect(said(NOW + DAY)?.line).toBe("Sign-in ends tomorrow")
  expect(said(NOW - 1)).toEqual({ tone: "ended", line: "Sign-in has ended" })
})

test("another login offers Keep and says who it was; a copy says whose", () => {
  const was = { id: "uuid-1", email: "romaocean1@gmail.com" }
  expect(signInSaid(signIn("c3", { was, ends: NOW + DAY }), name, NOW)).toEqual(
    {
      tone: "warn",
      line: "Another login",
      more: "It was romaocean1@gmail.com",
      keep: true,
    }
  )
  expect(signInSaid(signIn("c4", { copies: ["c1"] }), name, NOW)).toEqual({
    tone: "warn",
    line: "A copy of C1's sign-in",
    more: "One of the two will drop",
  })
})

test("the strip names the Accounts on whose sign-ins end soon, soonest first", () => {
  const on = [entry("c1"), entry("c2")]
  const soon = endingSoon(
    [
      signIn("c1", { ends: NOW + 5 * DAY }),
      signIn("c2", { ends: NOW + 2 * DAY }),
      signIn("off", { ends: NOW + DAY }),
      signIn("c3", { ends: NOW + 9 * DAY }),
    ],
    on,
    NOW
  )
  expect(soon.map((one) => one.account.id)).toEqual(["c2", "c1"])
  expect(stripWords(soon, NOW)).toEqual({
    title: "2 sign-ins end this week",
    line: "C2 on Wednesday · C1 on Saturday",
  })
  expect(stripWords(soon.slice(0, 1), NOW)?.title).toBe(
    "1 sign-in ends on Wednesday"
  )
  expect(
    stripWords([{ account: entry("c2"), ends: NOW - 1 }], NOW)?.title
  ).toBe("C2's sign-in has ended")
  expect(stripWords([], NOW)).toBeUndefined()
})
