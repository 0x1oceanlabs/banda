// @vitest-environment happy-dom
/**
 * The Problems section (ADR 0234): what "Copy report" copies holds no line
 * of a log, for an admin, who is given them apart, and from an engine from
 * before, which wrote them in the text too. Every word here is made up.
 */
import type { Engine } from "@banda/contract"
import type { Listed, Problem, Report } from "@banda/contract/problems"
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, expect, test, vi } from "vitest"
import type { SectionProps } from "@banda/ui/settings"
import type { Live } from "@banda/ui/hooks/use-live"

const kept: Problem = {
  fingerprint: "7f3a91c0de12",
  source: "engine",
  kind: "panic",
  message: "it broke",
  frames: [],
  version: "0.1.0",
  first: 0,
  last: 0,
  times: 1,
}

vi.mock("../problems/live", async (original) => ({
  ...(await original<typeof import("../problems/live")>()),
  useProblems: (): Live<Listed> => ({
    state: "ready",
    view: { at: 1, problems: [kept] },
  }),
}))
vi.mock("@banda/ui/hooks/use-status", () => ({ useMachine: () => undefined }))
vi.mock("../boot", () => ({ device: { has: () => false } }))

const { ProblemsSettings } = await import("./ProblemsSettings")

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const roots: Root[] = []

afterEach(async () => {
  for (const root of roots.splice(0)) await act(async () => root.unmount())
  document.body.replaceChildren()
  vi.restoreAllMocks()
})

/** What "Copy report" copies, as `problems.problem` answers `text`, with a
 * line of the log beside it, as an admin is given it. */
async function copies(text: string): Promise<string> {
  const report: Report = {
    problem: kept,
    system: "linux x86_64",
    logs: [{ name: "engine.log", lines: ["made-up line"] }],
    checkout: "/home/p/made-up",
    text,
  }
  const engine = { call: async () => report } as unknown as Engine
  const write = vi.spyOn(navigator.clipboard, "writeText").mockResolvedValue()
  write.mockClear()
  const props = { engine, lit: kept.fingerprint } as SectionProps
  const host = document.body.appendChild(document.createElement("div"))
  const root = createRoot(host)
  roots.push(root)
  await act(async () => root.render(<ProblemsSettings {...props} />))
  const copy = [...host.querySelectorAll("button")].find(
    (button) => button.textContent === "Copy report"
  )
  await act(async () => copy?.click())
  expect(write).toHaveBeenCalledOnce()
  return write.mock.calls[0][0]
}

const broke = "# Problem 7f3a91c0de12\n\n## What broke\n\n`panic`: it broke\n"

test("Copy report copies the report's text whole, and none of the lines or the folder given beside it", async () => {
  expect(await copies(broke)).toBe(broke)
})

test("Copy report leaves out the lines an engine from before wrote in the text", async () => {
  const end =
    "\n## The last lines of engine.log\n\n```text\nmade-up line\n```\n"
  expect(await copies(broke + end)).toBe(broke)
})
