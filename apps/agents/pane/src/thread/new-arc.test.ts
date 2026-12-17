import { type Engine, Refused } from "@banda/contract"
import { expect, test, vi } from "vitest"
import { arcNamed, draftsProject } from "./new-arc"

test("an Arc is named by the Project it hears, cut where an engine would not take it", () => {
  expect(arcNamed({ name: "banda" })).toBe("banda arc")
  const long = arcNamed({ name: "я".repeat(300) })
  expect([...long]).toHaveLength(120)
  expect(long.endsWith(" arc")).toBe(true)
})

test("the first Arc's draft makes the Project Arc, trusted, by its one command, and takes none of the Person's by its name (#3892)", async () => {
  const command = vi.fn(() => Promise.resolve({ id: "made" }))
  const engine = { command } as unknown as Engine
  expect(await draftsProject(engine, "c1", true)).toBe("made")
  expect(command).toHaveBeenCalledOnce()
  expect(command).toHaveBeenCalledWith(
    "projects.create",
    { name: "Arc", trusted: true },
    undefined,
    "c1"
  )
})

test("where a folder Arc is there already, the first Arc starts in No Project, by the same command; another refusal is the draft's (#3892)", async () => {
  const taken = new Refused({ code: "conflict", message: "taken" })
  const command = vi
    .fn()
    .mockRejectedValueOnce(taken)
    .mockResolvedValueOnce({ id: "s1" })
  const engine = { command } as unknown as Engine
  expect(await draftsProject(engine, "c1", true)).toBe("s1")
  expect(command).toHaveBeenLastCalledWith(
    "projects.create",
    { scratch: true },
    undefined,
    "c1"
  )
  const denied = new Refused({ code: "forbidden", message: "no" })
  const refusing = vi.fn().mockRejectedValue(denied)
  await expect(
    draftsProject({ command: refusing } as unknown as Engine, "c2", true)
  ).rejects.toBe(denied)
  expect(refusing).toHaveBeenCalledOnce()
})

test("a draft that is no first Arc's makes a scratch Project by its command (ADR 0046)", async () => {
  const command = vi.fn(() => Promise.resolve({ id: "s1" }))
  const engine = { command } as unknown as Engine
  expect(await draftsProject(engine, "c2")).toBe("s1")
  expect(command).toHaveBeenCalledWith(
    "projects.create",
    { scratch: true },
    undefined,
    "c2"
  )
})
