import { expect, test } from "vitest"
import { looks, outcome, said, sawScreen } from "./calls"
import type { Tool } from "../../thread/state"

const call = (title: string, over: Partial<Tool> = {}): Tool => ({
  kind: "tool",
  title,
  tool: "execute",
  status: "done",
  content: [],
  ...over,
})

test("a command its Harness says the purpose of says it, and keeps the command for its opening", () => {
  const command = call("cd /home/me/app && pnpm vitest", {
    about: "Run the app's tests",
  })
  for (const now of ["done", "running", "waiting"] as const)
    expect(said(command, now)).toEqual({
      subject: "Run the app's tests",
      command: "cd /home/me/app && pnpm vitest",
    })
})

test("a card shortens a long file argument only after success and keeps the command to open", () => {
  const path =
    "/home/me/.local/share/banda/projects/01234567-89ab-cdef/files/review.zip"
  const title = "unzip -l " + path
  expect(said(call(title), "done", true)).toEqual({
    verb: "Ran",
    subject: "unzip -l …/review.zip",
    command: title,
  })
  expect(said(call(title), "done").subject).toBe(title)
  for (const state of ["failed", "waiting", "running", "stopped"] as const)
    expect(said(call(title), state, true).subject).toBe(title)
  for (const other of ["ls /tmp/file", title + " && ls", 'cat "' + path + '"'])
    expect(said(call(other), "done", true).subject).toBe(other)
})

test("a call says its verb in the tense of how it stands, and what it acted on", () => {
  const command = call("pnpm vitest writer")
  expect(said(command, "done")).toEqual({
    verb: "Ran",
    subject: "pnpm vitest writer",
  })
  expect(said(command, "running")).toEqual({
    verb: "Running",
    subject: "pnpm vitest writer",
  })
  expect(said(command, "waiting")).toEqual({
    verb: "Run",
    subject: "pnpm vitest writer",
  })
  // The verb a Harness gave its title becomes the line's.
  expect(said(call("Run the tests"), "done").verb).toBe("Ran")
  expect(
    said(call("Read settings/src/writer.ts", { tool: "read" }), "done")
  ).toEqual({ verb: "Read", subject: "settings/src/writer.ts" })
  expect(said(call("Edit `writer.ts`", { tool: "edit" }), "done")).toEqual({
    verb: "Edited",
    subject: "writer.ts",
  })
  expect(
    said(call('Search "writeFile" in settings/', { tool: "search" }), "done")
  ).toEqual({ verb: "Searched for", subject: '"writeFile" in settings/' })
})

test("a call that made its file says it created it", () => {
  const made = call("Write lock.ts", {
    tool: "edit",
    content: [{ kind: "diff", path: "lock.ts", new: "x\n" }],
  })
  expect(said(made, "done")).toEqual({ verb: "Created", subject: "lock.ts" })
  const kept = call("Write lock.ts", {
    tool: "edit",
    content: [{ kind: "diff", path: "lock.ts", old: "y\n", new: "x\n" }],
  })
  expect(said(kept, "done").verb).toBe("Wrote")
})

test("a title with no verb Banda knows says itself; a command's always runs", () => {
  expect(said(call("Screenshot result", { tool: "fetch" }), "done")).toEqual({
    subject: "Screenshot result",
  })
  // "find" leads a command, not a search.
  expect(said(call("find . -name '*.ts'"), "done")).toEqual({
    verb: "Ran",
    subject: "find . -name '*.ts'",
  })
  expect(said(call("`ls -la`"), "done").subject).toBe("ls -la")
})

test("a call fails by its status or its exit code; a signal or a stop stops it", () => {
  expect(outcome(call("x"))).toBe("done")
  expect(outcome(call("x", { status: "failed" }))).toBe("failed")
  expect(
    outcome(call("x", { output: { text: "", exit: { code: 1 }, cut: false } }))
  ).toBe("failed")
  expect(
    outcome(
      call("x", {
        status: "failed",
        output: { text: "", exit: { signal: "SIGTERM" }, cut: false },
      })
    )
  ).toBe("stopped")
  // Its Person stopped the turn while it ran.
  expect(outcome(call("x", { status: "failed" }), "stopped")).toBe("stopped")
  expect(outcome(call("x", { status: "running" }), "stopped")).toBe("stopped")
  expect(outcome(call("x", { status: "running" }), "done")).toBe("done")
})

test("a call that has not started waits for its Person only while asked", () => {
  const pending = call("x", { status: "pending" })
  expect(outcome(pending, "running", true)).toBe("waiting")
  expect(outcome(pending, "running")).toBe("running")
  expect(outcome(call("x", { status: "running" }), "running", true)).toBe(
    "running"
  )
})

test("a look at the screen says so, by either Harness's name for Banda's tool, with the screen's size once it answered", () => {
  const image = {
    kind: "image" as const,
    image: { id: "i", mime: "image/png", size: 1 },
  }
  const answer = {
    kind: "text" as const,
    text: '{"part":"the whole screen","screen_width":2880,"screen_height":1800,"width":1920,"height":1200,"taken":"2026-12-04 21:40:12 UTC"}',
  }
  const claude = call("mcp__banda__screen_shot", {
    tool: "other",
    content: [answer, image],
  })
  expect(said(claude, "done")).toEqual({
    verb: "Looked at the screen",
    subject: "",
    note: "2880 × 1800",
  })
  expect(sawScreen(claude)).toBe(true)
  // Codex names it so, and as a command.
  const codex = call("mcp.banda.screen_shot")
  expect(said(codex, "running")).toEqual({
    verb: "Looking at the screen",
    subject: "",
  })
  expect(said(codex, "waiting").verb).toBe("Look at the screen")
  // It answered no picture yet, or was refused one.
  expect(sawScreen(codex)).toBe(false)
  // Another tool of Banda's, or another server's of that name, is not it.
  const tab = call("mcp__banda__browser_screenshot", { content: [image] })
  expect(looks(tab)).toBe(false)
  expect(sawScreen(tab)).toBe(false)
  expect(looks(call("mcp__other__screen_shot"))).toBe(false)
})
