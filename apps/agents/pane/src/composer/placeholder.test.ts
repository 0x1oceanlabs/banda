import { TASK_ASKS } from "../thread/new-arc"
import { expect, test } from "vitest"
import { placeholder, whileWaiting } from "./placeholder"

test("while a turn runs the composer steers the Thread", () => {
  expect(placeholder("Claude Code", true, true)).toBe("Steer this Task…")
  expect(placeholder("Claude Code", true, false)).toBe("Steer this Task…")
  expect(placeholder("Claude Code", true, true, "arc")).toBe("Steer this Task…")
})

test("else it says whom it writes to, and $ only once there are skills", () => {
  expect(placeholder("Fake AI", false, true)).toBe(
    "Write to Fake AI. @ files, / commands, $ skills"
  )
  expect(placeholder("Fake AI", false, false)).toBe(
    "Write to Fake AI. @ files, / commands"
  )
})

test("where Enter queues, the new window does not call it steering", () => {
  expect(placeholder("Fake AI", true, true, undefined, true)).toBe(
    "Write what comes next…"
  )
})

test("to an Arc it says whom one writes to, by its name and its machine, at work too (#5597)", () => {
  const to = (arc: string, machine?: string, steering = false) =>
    placeholder("Claude", steering, true, machine, true, arc)
  expect(to("banda arc")).toBe("Write to banda arc…")
  expect(to("banda arc", "devbox")).toBe("Write to banda arc on devbox…")
  expect(to("banda arc", undefined, true)).toBe("Write to banda arc…")
})

test("what waits says its own: the machine in the new window, a Question, a plan", () => {
  const waits = { planned: false }
  expect(whileWaiting("Fake AI", waits)).toBeUndefined()
  // A new one's says what its first message is for (ADR 0231), or why
  // Send waits.
  const starts = { ...waits, asks: TASK_ASKS }
  expect(whileWaiting("Fake AI", starts)).toBe("What do you need?")
  expect(whileWaiting("Fake AI", { ...starts, held: "Choose one" })).toBe(
    "Choose one"
  )
  expect(
    whileWaiting("Fake AI", {
      ...waits,
      unreached: "devbox is away",
      comesBack: true,
      asking: "own",
    })
  ).toBe("devbox is away. Yours goes when it is back.")
  // Under an Arc's line, which names the machine, the second alone.
  expect(
    whileWaiting("Fake AI", {
      ...waits,
      unreached: "devbox is away",
      comesBack: true,
      lined: true,
    })
  ).toBe("Yours goes when it is back.")
  // Stopped or on another build, it does not come back by itself.
  expect(
    whileWaiting("Fake AI", { ...waits, unreached: "devbox: update it there." })
  ).toBe("devbox: update it there. Your message waits for it.")
  // Nothing waits for it, and Send does nothing.
  expect(
    whileWaiting("Fake AI", { ...waits, held: "Connecting to arc…" })
  ).toBe("Connecting to arc…")
  expect(whileWaiting("Fake AI", { ...waits, asking: "own" })).toBe(
    "Answer above, or write to say no"
  )
  expect(whileWaiting("Fake AI", { ...waits, asking: "other" })).toBe(
    "Answer above, or write to Fake AI"
  )
  expect(whileWaiting("Fake AI", { ...waits, planned: true })).toBe(
    "Write to refine the plan, or implement it"
  )
})

test("on another machine's Thread it names the machine too", () => {
  expect(placeholder("Personal", false, true, "arc")).toBe(
    "Write to Personal on arc. @ files, / commands, $ skills"
  )
  expect(placeholder("Fake AI", false, false, "Mac mini")).toBe(
    "Write to Fake AI on Mac mini. @ files, / commands"
  )
})
