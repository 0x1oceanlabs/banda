import { Refused, type Refusal } from "@banda/contract"
import { expect, test } from "vitest"
import { sendSaying } from "./say-no"

const NO = { item: "q", choice: "reject" }

/** Sends with `no` to an engine that refuses `asked` with `refusal`, if
 * given; what it was asked, in order, and how it ended. */
async function sent(no: typeof NO | undefined, refusal?: Refusal) {
  const calls: unknown[] = []
  const ended = await sendSaying(
    no,
    async (asked) => {
      calls.push(["send", asked])
      if (asked && refusal) throw new Refused(refusal)
      return "sent"
    },
    async (no) => calls.push(["answer", no])
  ).catch((error: unknown) => error)
  return { calls, ended }
}

test("a message says its no with it, and with none just goes", async () => {
  expect(await sent(NO)).toEqual({ calls: [["send", "q"]], ended: "sent" })
  expect(await sent(undefined)).toEqual({
    calls: [["send", undefined]],
    ended: "sent",
  })
})

test("to an engine from before, the no goes first and the message after", async () => {
  const older = { code: "invalid", message: "No.", unknown: "asked" } as const
  expect(await sent(NO, older)).toEqual({
    calls: [
      ["send", "q"],
      ["answer", NO],
      ["send", undefined],
    ],
    ended: "sent",
  })
})

test("a message refused for another reason says no to nothing", async () => {
  const closed = { code: "conflict", message: "It is closed." } as const
  const { calls, ended } = await sent(NO, closed)
  expect(calls).toEqual([["send", "q"]])
  expect(ended).toBeInstanceOf(Refused)
})
