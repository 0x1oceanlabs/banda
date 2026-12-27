import { describe, expect, it, vi } from "vitest"
import {
  type Engine,
  type ProjectId,
  type ProjectSummary,
  Refused,
} from "@banda/contract"
import type { Log, Report } from "@banda/contract/problems"
import { lookInto, lookingInto, reportToCopy } from "./look"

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

  it("opens in the Project of the checkout Banda runs from, and says so with no path", () => {
    const looks = lookInto("3124", "/home/p/code/banda", projects, machine)
    expect(looks.project).toBe("banda")
    expect(looks.ask).toContain(
      "This Banda runs from the source in this Project's folder."
    )
    expect(looks.ask).not.toContain("/home")
  })

  // Never where a New Thread starts: the Project in front may be another
  // machine's, whose `problem` tool has not this one (#2421).
  it("opens in that machine's No Project when no Project is the checkout's, or its folder is gone", () => {
    const gone = [project("banda", "/home/p/code/banda", true)]
    for (const looks of [
      lookInto("3124", "/home/p/code/other", projects, machine),
      lookInto("3124", "/home/p/code/banda", gone, machine),
    ]) {
      expect(looks.project).toBe(machine)
      // Nothing of the source, which that Task's folder is not.
      expect(looks.ask).not.toContain("source")
      expect(looks.ask).not.toContain("/home")
    }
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

// Every word here is made up.
describe("a report as it is copied", () => {
  const broke = "# Problem 7f3a91c0de12\n\n## What broke\n\n`panic`: it broke\n"
  /** `name`'s lines as an engine from before wrote them in the text. */
  const wrote = (name: string, ...lines: string[]) =>
    `\n## The last lines of ${name}\n\n\`\`\`text\n${lines.join("\n")}\n\`\`\`\n`
  const line = [{ name: "engine.log", lines: ["made-up line"] }]
  const copied = (text: string, logs: Log[] = line) =>
    reportToCopy({ text, logs } as Report)

  it("leaves out the lines an engine from before wrote at the text's end, whatever is in them", () => {
    const odd = ["made-up line", "```", "## The last lines of engine.log", ""]
    const logs = [
      { name: "engine.log", lines: odd },
      { name: "window.log", lines: [] },
    ]
    const ends = wrote("engine.log", ...odd) + wrote("window.log")
    expect(copied(broke + ends, logs)).toBe(broke)
    // A Problem's own words with such a heading stay before it.
    const words = `${broke}\n## The last lines of engine.log\n\nit says\n`
    expect(copied(words + ends, logs)).toBe(words)
  })

  it("keeps a Problem's words that only look like a log's", () => {
    const words = `${broke}\n## The last lines of engine.log\n\n## Where\n\n- \`a.rs:1\`\n`
    expect(copied(words)).toBe(words)
    // With no log given, as to one who may not read it, nothing is one.
    const quoted = broke + wrote("engine.log", "its own words")
    expect(copied(quoted, [])).toBe(quoted)
  })

  it("leaves out what may be a log where the end is not quite one", () => {
    const other = wrote("engine.log", "made-up line", "made-up too") + "more\n"
    expect(copied(broke + other)).toBe(broke)
  })
})
