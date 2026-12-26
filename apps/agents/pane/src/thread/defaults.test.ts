import { expect, test } from "vitest"
import type { Offer } from "@banda/contract/agents"
import { inNoProject } from "./defaults"

const command = (name: string) => ({ name, description: "" })
const skill = (name: string) => ({ name, description: "" })

const read = {
  plans: true,
  options: [],
  slash_commands: [command("deploy"), command("clear")],
  skills: [skill("theirs")],
} as unknown as Offer

test("a draft in No Project offers the Harness's own commands, none of the Project it was read in", () => {
  const own = {
    slash_commands: [command("mine"), command("clear")],
    skills: [skill("my-skill")],
  }
  expect(inNoProject(read, own)).toEqual({ ...read, ...own })
})

test("before its Harness says its own, it offers none, and its models stay", () => {
  const offer = inNoProject(read, undefined)
  expect(offer).toEqual({ ...read, slash_commands: [], skills: [] })
})
