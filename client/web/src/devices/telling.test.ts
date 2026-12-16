import type { Said } from "@banda/contract/notifications"
import { expect, test } from "vitest"
import { Telling } from "./telling"

const FIRST: Said = { calling: [] }

test("a machine decides from its first word until it is heard no more", () => {
  const telling = new Telling()
  expect(telling.decides()).toBe(false)
  telling.say(undefined, FIRST)
  expect(telling.decides()).toBe(true)
  expect(telling.decides("arc")).toBe(false)
  telling.say("arc", FIRST)
  expect(telling.decides("arc")).toBe(true)
  telling.gone("arc")
  expect(telling.decides("arc")).toBe(false)
  expect(telling.decides()).toBe(true)
})

test("what a machine says is heard once, by who hears then", () => {
  const telling = new Telling()
  const heard: Said[] = []
  const stop = telling.hear((said) => heard.push(said))
  const said: Said = { tell: [{ task: "t1", chime: "done" }] }
  telling.say("arc", said)
  stop()
  telling.say("arc", said)
  expect(heard).toEqual([said])
})
