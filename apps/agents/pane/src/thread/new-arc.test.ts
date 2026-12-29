import { type Engine, type ProjectId, Refused } from "@banda/contract"
import { expect, test, vi } from "vitest"
import { arcNamed, asArc, draftsFolder } from "./new-arc"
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

/** An engine that answers `projects.list` with `projects`, and names
 * `person` as who asks, beside another member. */
const answers =
  (projects: () => unknown, person = "roma") =>
  (method: string) =>
    Promise.resolve(
      method === "members.list"
        ? [{ person: "ann" }, { person, you: true }]
        : projects()
    )

test("an Arc is named by the Project it hears, cut where an engine would not take it", () => {
  expect(arcNamed({ name: "banda" })).toBe("banda arc")
  const long = arcNamed({ name: "я".repeat(300) })
  expect([...long]).toHaveLength(120)
  expect(long.endsWith(" arc")).toBe(true)
})

test("the first Arc's draft makes the Project Arc, trusted, by one command every first draft of its Person asks by, and takes none of the Person's by its name (#3892)", async () => {
  const made = { id: "made", name: "Arc", archived: false, trusted: true }
  const command = vi.fn((_: string, asked: object) =>
    Promise.resolve("name" in asked ? made : { id: "s1" })
  )
  const listed = vi.fn(() => [made])
  const engine = { command, call: answers(listed) } as unknown as Engine
  expect(await draftsFolder(engine, first)).toEqual(kept("made", "c1"))
  // Another first draft, as after this one closed with nothing sent, asks
  // by the same command, so it finds the same Project: from another of the
  // Person's devices too, which keeps nothing of the first (#5495).
  const next = { ...first, scratchCommand: "c2" }
  expect(await draftsFolder(engine, next)).toEqual(kept("made", "c2"))
  const asked = (by: string) => [
    "projects.create",
    { name: "Arc", trusted: true },
    undefined,
    by,
  ]
  expect(command.mock.calls).toEqual([asked("roma"), asked("roma")])
  // Another member's is by a command of their own.
  const member = {
    command,
    call: answers(listed, "kim"),
  } as unknown as Engine
  await draftsFolder(member, first)
  expect(command).toHaveBeenLastCalledWith(...asked("kim"))
  // An older engine does not say who asks: by the draft's, sent again too.
  const older = {
    command,
    call: () => Promise.resolve([{ person: "roma" }]),
  } as unknown as Engine
  await draftsFolder(older, first)
  expect(command).toHaveBeenLastCalledWith(...asked("c1"))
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
  listed.mockReturnValueOnce([{ ...made, name: "Shop" }])
  expect(await draftsFolder(engine, keeps)).toEqual({ project: "made" })
  for (const since of [{ archived: true }, { trusted: false }]) {
    listed.mockReturnValueOnce([{ ...made, ...since }])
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
  const call = answers(() => [])
  const engine = { command, call } as unknown as Engine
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
    draftsFolder({ command: refusing, call } as unknown as Engine, first)
  ).rejects.toBe(denied)
  expect(refusing).toHaveBeenCalledOnce()
  // A machine that does not say who asks makes nothing for them.
  const away = vi.fn().mockRejectedValue(denied)
  await expect(
    draftsFolder({ command, call: away } as unknown as Engine, first)
  ).rejects.toBe(denied)
  expect(command).toHaveBeenCalledTimes(2)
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

test("an Arc in no Project, not its Person's first, lives in a folder of its own, as a Task", async () => {
  const command = vi.fn(() => Promise.resolve({ id: "s1" }))
  const engine = { command } as unknown as Engine
  const args = { ...draft, scratchCommand: "c1" }
  expect(await draftsFolder(engine, { ...args, arc: true })).toEqual(
    kept("s1", "c1")
  )
  // First, but a Task since: no Project "Arc" either.
  expect(await draftsFolder(engine, { ...args, first: true })).toEqual(
    kept("s1", "c1")
  )
})

test("the switch changes which it is, and nothing else", () => {
  const args = { ...draft, draft: "d1", copy: true, harness: "claude" }
  expect(asArc(args, true)).toEqual({ ...args, arc: true })
  expect(asArc(args, true, true)).toEqual({ ...args, arc: true, first: true })
  expect(asArc(asArc(args, true, true), false)).toEqual(args)
})
