import { type Engine, type ProjectId, Refused } from "@banda/contract"
import { expect, test, vi } from "vitest"
import { arcNamed, draftsFolder } from "./new-arc"
import { threadArgs } from "./session"

const draft = threadArgs({})
/** The first Arc's draft. */
const first = {
  ...draft,
  arc: true as const,
  first: true as const,
  scratchCommand: "c1",
}
/** What a draft keeps of the folder `scratch` its `command` made. */
const kept = (scratch: string, scratchCommand: string) => ({
  project: scratch,
  keeps: { scratch, scratchCommand },
})

test("an Arc is named by the Project it hears, cut where an engine would not take it", () => {
  expect(arcNamed({ name: "banda" })).toBe("banda arc")
  const long = arcNamed({ name: "я".repeat(300) })
  expect([...long]).toHaveLength(120)
  expect(long.endsWith(" arc")).toBe(true)
})

test("the first Arc's draft makes the Project Arc, trusted, by one command every first draft asks by, and takes none of the Person's by its name (#3892)", async () => {
  const made = { id: "made", name: "Arc", archived: false, trusted: true }
  const command = vi.fn((_: string, asked: object) =>
    Promise.resolve("name" in asked ? made : { id: "s1" })
  )
  const call = vi.fn(() => Promise.resolve([made]))
  const engine = { command, call } as unknown as Engine
  expect(await draftsFolder(engine, first)).toEqual(kept("made", "c1"))
  // Another first draft, as after this one closed with nothing sent, asks
  // by the same command, so it finds the same Project.
  const next = { ...first, scratchCommand: "c2" }
  expect(await draftsFolder(engine, next)).toEqual(kept("made", "c2"))
  expect(command).toHaveBeenCalledTimes(2)
  const [one, other] = command.mock.calls
  expect(one).toEqual([
    "projects.create",
    { name: "Arc", trusted: true },
    undefined,
    expect.any(String),
  ])
  expect(other).toEqual(one)
  // Its Person's own since, renamed, archived or not trusted, which no Arc
  // starts in: the draft leaves it.
  for (const since of [
    { name: "Shop" },
    { archived: true },
    { trusted: false },
  ]) {
    command.mockResolvedValueOnce({ ...made, ...since })
    expect(await draftsFolder(engine, first)).toEqual(kept("s1", "c1"))
  }
  // Kept already, by a Pane beside it, it is the draft's by any name; one
  // archived or not trusted takes no Arc.
  const keeps = { ...first, scratch: "made" as ProjectId }
  call.mockResolvedValueOnce([{ ...made, name: "Shop" }])
  expect(await draftsFolder(engine, keeps)).toEqual({ project: "made" })
  for (const since of [{ archived: true }, { trusted: false }]) {
    call.mockResolvedValueOnce([{ ...made, ...since }])
    command.mockResolvedValueOnce({ ...made, ...since })
    expect(await draftsFolder(engine, keeps)).toEqual(kept("s1", "made"))
  }
})

test("where a folder Arc is there already, the first Arc starts in No Project, by the draft's own command; another refusal is the draft's (#3892)", async () => {
  const taken = new Refused({ code: "conflict", message: "taken" })
  const command = vi
    .fn()
    .mockRejectedValueOnce(taken)
    .mockResolvedValueOnce({ id: "s1" })
  const engine = { command } as unknown as Engine
  expect(await draftsFolder(engine, first)).toEqual(kept("s1", "c1"))
  expect(command).toHaveBeenLastCalledWith(
    "projects.create",
    { scratch: true },
    undefined,
    "c1"
  )
  const denied = new Refused({ code: "forbidden", message: "no" })
  const refusing = vi.fn().mockRejectedValue(denied)
  await expect(
    draftsFolder({ command: refusing } as unknown as Engine, first)
  ).rejects.toBe(denied)
  expect(refusing).toHaveBeenCalledOnce()
})

test("a draft that is no first Arc's makes a scratch Project by its command (ADR 0046)", async () => {
  const command = vi.fn(() => Promise.resolve({ id: "s1" }))
  const call = vi.fn(() =>
    Promise.resolve<{ id: string; missing?: boolean }[]>([{ id: "s1" }])
  )
  const engine = { command, call } as unknown as Engine
  const made = kept("s1", "c2")
  const args = { ...draft, scratchCommand: "c2" }
  expect(await draftsFolder(engine, args)).toEqual(made)
  expect(command).toHaveBeenCalledWith(
    "projects.create",
    { scratch: true },
    undefined,
    "c2"
  )
  // Made already, by its message or a Pane beside it: that one, with
  // nothing new to keep.
  expect(await draftsFolder(engine, { ...args, ...made.keeps })).toEqual({
    project: "s1",
  })
  expect(command).toHaveBeenCalledOnce()
  // Asked as an act is, never kept for a machine that is away.
  expect(call).toHaveBeenCalledWith("projects.list", {}, { once: true })
  // Removed since: another by the same command. Listed with its folder
  // gone, it holds that place still: by a new one, the same whoever asks.
  command.mockResolvedValue({ id: "s2" })
  const again = { ...args, ...made.keeps }
  call.mockResolvedValueOnce([])
  expect(await draftsFolder(engine, again)).toEqual(kept("s2", "c2"))
  call.mockResolvedValueOnce([{ id: "s1", missing: true }])
  expect(await draftsFolder(engine, again)).toEqual(kept("s2", "s1"))
})

test("no folder is made for an Arc whose Person has not said which Project it hears", async () => {
  const command = vi.fn()
  const engine = { command } as unknown as Engine
  await expect(
    draftsFolder(engine, { ...draft, arc: true as const })
  ).rejects.toThrow()
  expect(command).not.toHaveBeenCalled()
})
