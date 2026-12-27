/**
 * What the place that writes the messages sends (#4422): by the Thread's
 * Send, as its composer does, refused as the composer refuses, with why
 * one did not go said to the place.
 */
import { expect, test, vi } from "vitest"
import { LONGEST } from "../composer/message"
import { handsTo, type Send, sendThere } from "./placed"

const sends = (go: Send = async () => true) => vi.fn(go)

test("what goes is sent by the Thread's Send, steered as asked", async () => {
  const send = sends()
  expect(await sendThere(send, "hello", true, undefined)).toEqual({
    sent: true,
  })
  expect(send).toHaveBeenCalledWith("hello", [], true, expect.any(Function))
})

test("one that did not go answers why, in the Thread's words", async () => {
  const refused = sends(async (_text, _images, _steer, told) => {
    told("arc refused your message.")
    return false
  })
  expect(await sendThere(refused, "hello", false, undefined)).toEqual({
    unsent: "arc refused your message.",
  })
  // Where nothing said why, it says it was not sent.
  const silent = sends(async () => false)
  expect(await sendThere(silent, "hello", false, undefined)).toEqual({
    unsent: "Your message was not sent.",
  })
})

test("what the composer would not send goes not: nothing written, too long, or held", async () => {
  const send = sends()
  expect(await sendThere(send, "  \n", false, undefined)).toEqual({
    unsent: "There is nothing to send.",
  })
  expect(
    await sendThere(send, "a".repeat(LONGEST + 1), false, undefined)
  ).toEqual({ unsent: "Your message is too long to send: shorten it." })
  expect(await sendThere(send, "hello", false, "arc is away.")).toEqual({
    unsent: "arc is away.",
  })
  expect(send).not.toHaveBeenCalled()
})

test("one at a time, as the composer's Send waits for the last", async () => {
  const send = sends()
  expect(await sendThere(send, "hello", false, undefined, true)).toEqual({
    unsent: "Your last message is still on its way.",
  })
  expect(send).not.toHaveBeenCalled()
})

test("an example's words, as a first Arc's, go to the place's box, as words put back and a quote do (#5597)", () => {
  const put = vi.fn()
  const composer = handsTo({ put })
  composer.example("Plan my week")
  composer.putBack("put back", [])
  composer.quote("a line")
  expect(put.mock.calls).toEqual([
    [{ text: "Plan my week" }],
    [{ text: "put back" }],
    [{ text: "a line", quote: true }],
  ])
})
