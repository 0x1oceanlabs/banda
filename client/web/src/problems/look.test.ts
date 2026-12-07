import { describe, expect, it, vi } from "vitest"
import {
  type Engine,
  type ProjectId,
  type ProjectSummary,
  Refused,
} from "@banda/contract"
import { lookInto, lookingInto } from "./look"

const said = vi.hoisted(() => vi.fn())
vi.mock("@banda/ui/components/sonner", () => ({ toast: { error: said } }))

const project = (
  id: string,
  folder: string,
  missing = false
): ProjectSummary => ({
  id: id as ProjectId,
  name: id,
  folder,
  pinned: false,
  archived: false,
  sees_others: false,
  sign: { kind: "letters", text: "W", picked: false },
  trusted: true,
  scratch: false,
  missing,
})

describe("looking into a Problem", () => {
  const projects = [
    project("work", "/home/p/work"),
    project("banda", "/home/p/code/banda"),
  ]

  const machine = "laptop-machine" as ProjectId

  it("asks to read it and follow the skill's topic, in the No Project of the machine that keeps it", () => {
    expect(lookInto("3124d1bf35ad", null, projects, machine)).toEqual({
      project: machine,
      ask: "Look into Banda's Problem 3124d1bf35ad: read it with the `problem` tool, and follow the Banda skill's `problems` topic.",
    })
  })

  it("opens in the Project of the checkout Banda runs from", () => {
    expect(
      lookInto("3124", "/home/p/code/banda", projects, machine).project
    ).toBe("banda")
  })

  // Never where a New Thread starts: the Project in front may be another
  // machine's, whose `problem` tool has not this one (#2421).
  it("opens in that machine's No Project when no Project is the checkout's, or its folder is gone", () => {
    expect(
      lookInto("3124", "/home/p/code/other", projects, machine).project
    ).toBe(machine)
    const gone = [project("banda", "/home/p/code/banda", true)]
    expect(lookInto("3124", "/home/p/code/banda", gone, machine).project).toBe(
      machine
    )
  })
})

describe("looking into a Problem as it is clicked", () => {
  it("says the engine's refusal, and asks for no Task (#2421)", async () => {
    const message =
      'No Problem "703f" on this machine: another machine\'s is read there.'
    const engine = {
      call: () => Promise.reject(new Refused({ code: "not_found", message })),
    } as unknown as Engine
    const asked = vi.fn()
    lookingInto(engine, "laptop-machine" as ProjectId, asked)("703f")
    await vi.waitFor(() => expect(said).toHaveBeenCalledWith(message))
    expect(asked).not.toHaveBeenCalled()
  })
})
