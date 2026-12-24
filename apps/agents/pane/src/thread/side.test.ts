import { beforeEach, expect, test, vi } from "vitest"
import type { Engine, ProjectId } from "@banda/contract"
import * as drafts from "./ask-about"
import {
  destinationOf,
  followDiscussions,
  openedSide,
  switching,
} from "./Outcome"
import { threadArgs } from "./session"
import { openSide, sideOf } from "./side"

let project: ProjectId
beforeEach(({ task }) => {
  project = task.id as ProjectId
})
const setup = () => {
  const command = vi.fn(async (...args: unknown[]) =>
    args[0] === "agents.side_chat" ? { thread: "s" } : {}
  )
  let made = false
  const commandAt = async (...args: unknown[]) => {
    const answer = await command(...args)
    const at = made ? null : 1
    made = true
    return { answer, at }
  }
  const open = vi.fn()
  const send = vi.fn(async () => true)
  const told = vi.fn()
  const props = {
    engine: { command, commandAt } as unknown as Engine,
    project,
    open,
    args: threadArgs({ thread: "t" }),
    writes: {
      tabs: "front" as const,
      put: vi.fn(),
      takes: () => () => {},
      asking: vi.fn(),
    },
  }
  const side = sideOf(props, {})
  const write = (text: string) => side.writing(send)(text, [], false, told)
  return { command, open, send, told, props, side, write }
}

test("the place sends /side words only to the engine's side chat", async () => {
  const { command, open, send, write } = setup()
  expect(await write(" /side why two? ")).toBe(true)
  expect(command.mock.calls).toEqual([
    ["agents.side_chat", { thread: "t" }, project],
    ["agents.send", { thread: "s", text: "why two?" }, project],
  ])
  expect(send).not.toHaveBeenCalled()
  expect(open).toHaveBeenCalledWith(
    { kind: "agents.side", args: { thread: "s" } },
    "group"
  )
  expect(await write("/side")).toBe(true)
  expect(command).toHaveBeenCalledTimes(3)
  expect(await write("/sides")).toBe(true)
  expect(send).toHaveBeenCalledTimes(1)
})

test("the window hands a quote to the side action without asking or sending", () => {
  const { props, command } = setup()
  const run = vi.fn()
  const window = { ...props, writes: undefined, run }
  const quote = "use `--dry-run`"
  sideOf(window, {}).onQuote?.(quote)
  expect(run.mock.calls).toEqual([
    ["agents.side.open", { project, item: "t", quote }],
  ])
  expect(command).not.toHaveBeenCalled()
  for (const state of [undefined, { sideOf: "t" }])
    expect(sideOf(window, state).onQuote).toBeUndefined()
})

function delayedSide() {
  let finish!: () => void
  const late = new Promise<{ thread: string }>((resolve) => {
    finish = () => resolve({ thread: "s" })
  })
  return { late, finish }
}

test("a quote waits for the chosen tab, leaves the discussion in place and never sends", async () => {
  const { side, props, open, command } = setup()
  const put = vi.spyOn(drafts, "quoteIn").mockImplementation(() => {})
  try {
    await openSide(props.engine, project, "t", "q", open)
    const target = destinationOf(project, "s")
    const { late, finish } = delayedSide()
    command.mockReturnValueOnce(late)
    side.onQuote?.("old")
    side.onQuote?.("**chosen**")
    await vi.waitFor(() => expect(put).toHaveBeenCalledTimes(1))
    finish()
    await late
    expect(put.mock.calls).toEqual([[project, "s", "**chosen**"]])
    expect(destinationOf(project, "s")).toBe(target)
    expect(command.mock.calls.map(([method]) => method)).toEqual([
      "agents.side_chat",
      "agents.side_chat",
      "agents.side_chat",
    ])
    command.mockRejectedValueOnce(new Error("offline"))
    await expect(
      openSide(props.engine, project, "t", undefined, open, { quote: "retry" })
    ).rejects.toThrow("offline")
    expect(put).toHaveBeenCalledTimes(1)
    expect(open).toHaveBeenCalledTimes(2)
  } finally {
    put.mockRestore()
  }
})

test("a failed, early or nested /side stays unsent, never a message to the Task", async () => {
  const { command, open, send, told, write, props } = setup()
  command.mockRejectedValueOnce(new Error("not available"))
  expect(await write("/side secret")).toBe(false)
  command
    .mockResolvedValueOnce({ thread: "s" })
    .mockRejectedValueOnce(new Error("offline"))
  expect(await write("/side secret")).toBe(false)
  for (const state of [undefined, { sideOf: "t" }]) {
    const nested = sideOf(props, state)
    expect(nested.onSide).toBeUndefined()
    expect(await nested.writing(send)("/side secret", [], false, told)).toBe(
      false
    )
  }
  expect(told).toHaveBeenCalledTimes(4)
  expect(send).not.toHaveBeenCalled()
  expect(open).not.toHaveBeenCalled()
})

test("the open card stays the target and the place can return after drafting", async () => {
  const { side, props, open, command } = setup()
  side.onSide?.("", "q")
  await vi.waitFor(() => expect(open).toHaveBeenCalledTimes(1))
  expect(command).toHaveBeenCalledTimes(1)
  expect(destinationOf(project, "s")).toEqual({ task: "t", question: "q" })
  const tab = sideOf(
    { ...props, args: threadArgs({ thread: "s" }) },
    { sideOf: "t" }
  )
  expect(tab.revealAfterDraft).toBe(true)
  tab.reveal()
  expect(open).toHaveBeenLastCalledWith(
    { kind: "agents.task", args: threadArgs({ thread: "t" }) },
    "group"
  )
})

test("the native message box stays with its first Question until a switch is confirmed", async () => {
  const { side, props, send, told, open } = setup()
  side.onSide?.("", "first")
  await vi.waitFor(() => expect(open).toHaveBeenCalledTimes(1))
  side.onSide?.("", "next")
  await vi.waitFor(() => expect(open).toHaveBeenCalledTimes(2))
  expect(switching(project, "s")).toBe(true)
  expect(destinationOf(project, "s")?.question).toBe("first")
  const tab = sideOf(
    { ...props, args: threadArgs({ thread: "s" }) },
    { sideOf: "t" }
  )
  expect(await tab.writing(send)("unsent", [], false, told)).toBe(false)
  expect(send).not.toHaveBeenCalled()
  openedSide(project, "s", "t", "next")
  expect(switching(project, "s")).toBe(false)
  expect(await tab.writing(send)("unsent", [], false, told)).toBe(true)
})

test("a reused native box is protected even after the first card closed", async () => {
  const { side, open } = setup()
  side.onSide?.("", "first")
  await vi.waitFor(() => expect(open).toHaveBeenCalledTimes(1))
  expect(switching(project, "s")).toBe(false)
  followDiscussions(project, "t", { items: [] })()
  expect(destinationOf(project, "s")).toBeUndefined()
  side.onSide?.("", "second")
  await vi.waitFor(() => expect(open).toHaveBeenCalledTimes(2))
  expect(switching(project, "s")).toBe(true)
  expect(destinationOf(project, "s")?.question).toBeUndefined()
})

test("a late opening cannot redirect the second Question's answer or reopen its tab", async () => {
  const { side, props, open, command } = setup()
  const { late, finish } = delayedSide()
  command.mockReturnValueOnce(late)
  side.onSide?.("", "first")
  // The Task rendered again while the first reply was still on its way.
  sideOf(props, {}).onSide?.("", "second")
  await vi.waitFor(() => expect(open).toHaveBeenCalledTimes(1))
  finish()
  await late
  expect(open).toHaveBeenCalledTimes(1)
  expect(destinationOf(project, "s")).toEqual({ task: "t", question: "second" })
})

test("a message keeps the Question chosen at Send even after another opens", async () => {
  const { command, props } = setup()
  const first = await openSide(props.engine, project, "t", "q1", vi.fn())
  await openSide(props.engine, project, "t", "q2", vi.fn())
  await first?.send("which layout?")
  expect(command).toHaveBeenLastCalledWith(
    "agents.send",
    { thread: "s", text: "which layout?", discusses: "q1" },
    project
  )
  expect(destinationOf(project, "s")?.question).toBe("q2")
})

test("the first message waits for the selected Question's parent to load", async () => {
  const { side, props, send, told, open } = setup()
  side.onSide?.("", "q")
  await vi.waitFor(() => expect(open).toHaveBeenCalledTimes(1))
  const tab = { ...props, args: threadArgs({ thread: "s" }) }
  const pending = sideOf(tab, undefined)
  expect(pending.forComposer(undefined, true)).toMatchObject({
    held: expect.stringContaining("load"),
    discussion: { id: "q", loading: true },
  })
  expect(pending.forComposer("Connecting…", true)).toMatchObject({
    held: "Connecting…",
    discussion: { id: "q", loading: false },
  })
  expect(await pending.writing(send)("explain", [], false, told)).toBe(false)
  expect(told).toHaveBeenCalledWith(expect.stringContaining("load"))
  expect(send).not.toHaveBeenCalled()
  const ready = sideOf(tab, { sideOf: "t" })
  expect(ready.forComposer(undefined, false)).toMatchObject({
    held: undefined,
    discussion: { id: "q", loading: false },
  })
  expect(await ready.writing(send)("explain", [], false, told)).toBe(true)
  expect(send).toHaveBeenCalledTimes(1)
})
