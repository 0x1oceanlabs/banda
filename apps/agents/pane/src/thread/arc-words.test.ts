import { expect, test } from "vitest"
import type { Listed } from "@banda/ui/pane"
import type { ProjectId } from "@banda/contract"
import { asItWas, awayWords, headWords, hearsNext, heardBy } from "./arc-words"

const now = new Date(2026, 11, 17, 18, 0).getTime()

test("an Arc away says since when, and how many messages wait for it, if any", () => {
  const since = new Date(2026, 11, 17, 14, 2).getTime()
  expect(awayWords("devbox arc", since, 3, now)).toBe(
    "devbox arc away since 14:02 · 3 waiting"
  )
  expect(awayWords("devbox arc", since, 0, now)).toBe(
    "devbox arc away since 14:02"
  )
  // Never heard by this window, as one restored with its machine away.
  expect(awayWords("devbox arc", undefined, 1, now)).toBe(
    "devbox arc is away · 1 waiting"
  )
})

test("an Arc's head says in one line how it stands: what it does, that it waits for its Person, that it is away, else that it is here (#5597)", () => {
  const says = (more: Partial<Listed>, by?: Parameters<typeof headWords>[2]) =>
    headWords(
      {
        id: "t",
        title: "banda arc",
        mark: "rest",
        changed: 1,
        pane: { kind: "agents.task", args: {} },
        ...more,
      },
      now,
      by
    )
  const does = { doing: "read", kind: "read", on: "card.ts" } as const
  expect(says({ mark: "working" }, { does })).toBe("Reads card.ts")
  expect(
    says(
      {
        mark: "working",
        subagents: { working: 2, failed: 0, said: "2 sub-agents at work" },
      },
      { does }
    )
  ).toBe("2 sub-agents at work")
  expect(says({ mark: "asking" })).toBe("Waits for your answer")
  // Put off with its Question open, it sleeps.
  expect(
    says({
      mark: "asking",
      stands: { stand: "later" } as Listed["stands"],
    })
  ).toBe("Later")
  // A step of its Plan is its Person's, with no Question.
  expect(
    says({ stands: { stand: "turn", calls: "held" } as Listed["stands"] })
  ).toBe("Waits for you")
  expect(says({ mark: "failed" })).toBe("Failed")
  expect(says({})).toBe("Here")
  expect(says({ mark: "done" })).toBe("Here")
  // Away, whatever it did as it was last heard.
  const since = new Date(2026, 11, 17, 14, 2).getTime()
  expect(says({ mark: "working", away: true }, { does, since })).toBe(
    "Away since 14:02"
  )
  expect(says({ mark: "asking", away: true })).toBe("Away")
})

test("an Arc hears the Projects it names, every one, or none while its own is not trusted; where the window does not know that, no one knows (#3912)", () => {
  const projects = ["p", "q"] as ProjectId[]
  expect(heardBy({ projects }, true)).toEqual(projects)
  expect(heardBy("every", true)).toBeNull()
  expect(heardBy("every", false)).toEqual([])
  expect(heardBy({ projects }, false)).toEqual([])
  expect(heardBy("every", undefined)).toBeUndefined()
})

test("a Project pressed in what an Arc hears is heard too, or no more, and the last one stays, as none named would be every Project (#5769)", () => {
  const [p, q] = ["p", "q"] as ProjectId[]
  expect(hearsNext(null, p)).toEqual([p])
  expect(hearsNext([p], q)).toEqual([p, q])
  expect(hearsNext([p, q], p)).toEqual([q])
  expect(hearsNext([q], q)).toBeUndefined()
})

test("an Arc's details say as of when they are while its machine is away (#5769)", () => {
  const since = new Date(2026, 11, 17, 14, 2).getTime()
  expect(asItWas(since, now)).toBe("As it was at 14:02")
  expect(asItWas(undefined, now)).toBe("As last heard")
})
