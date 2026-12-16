import type { WindowApi } from "@banda/ui/module"
import { expect, test } from "vitest"
import { arrangeDetails } from "./arrange"

const ran = async (args: Record<string, string>) => {
  const wrote: string[][] = []
  const window = {
    writeSetting: (...one: string[]) => {
      wrote.push(one)
      return Promise.resolve([])
    },
  } as unknown as WindowApi
  await arrangeDetails.run(window, args)
  return wrote
}

test("the sections' order and the hidden ones are written to agents.toml, each where it is said (#3835)", async () => {
  expect(await ran({ order: "pulls.linked  agents.plan" })).toEqual([
    ["agents.toml", "details.order", '["pulls.linked", "agents.plan"]'],
  ])
  expect(await ran({ order: "a.b", hidden: "a.b a.b" })).toEqual([
    ["agents.toml", "details.order", '["a.b"]'],
    ["agents.toml", "details.hidden", '["a.b"]'],
  ])
})

test("none hidden is said by an empty one", async () => {
  expect(await ran({ hidden: "" })).toEqual([
    ["agents.toml", "details.hidden", "[]"],
  ])
})

test("a write that is refused is the last", async () => {
  let many = 0
  const window = {
    writeSetting: () => Promise.resolve([`refused ${++many}`]),
  } as unknown as WindowApi
  await arrangeDetails.run(window, { order: "a.b", hidden: "a.b" })
  expect(many).toBe(1)
})
