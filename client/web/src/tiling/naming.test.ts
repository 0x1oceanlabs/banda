/**
 * What a Pane says it shows goes to the engine once it has settled, and
 * only what the engine does not keep already (ADR 0143, decision 5).
 */
import { type Engine, Unreachable } from "@banda/contract"
import type { Named } from "@banda/contract/workspaces"
import type { Label } from "@banda/ui/pane"
import { afterEach, beforeEach, expect, test, vi } from "vitest"
import { hearLabels, sayLabel } from "../registry"
import { AGAIN, Naming, namesOf, SETTLED } from "./naming"

type Sent = { pane: string; named: Named | null }

/** The Panes drawn in a test, to be drawn no more after it. */
const gone: (() => void)[] = []

/** A Naming over the Panes of `kept`, each drawn here, and what it sent
 * the engine; `say` is a Pane's `label`, as its frame hands it on. */
function naming(
  kept: Record<string, { named?: Named }>,
  answer: () => Promise<unknown> = () => Promise.resolve({})
) {
  const sent: Sent[] = []
  const engine = {
    command: (method: string, params: Sent) => {
      expect(method).toBe("workspaces.name_pane")
      sent.push(params)
      return answer()
    },
  } as unknown as Engine
  const names = new Naming(engine, (pane) => kept[pane])
  const draw = (pane: string) => {
    const leave = hearLabels(pane)
    gone.push(leave)
    return leave
  }
  for (const pane of Object.keys(kept)) draw(pane)
  const say = (pane: string, label: Label | null) => {
    if (sayLabel(pane, label)) names.said(pane)
  }
  return { names, draw, say, sent }
}

beforeEach(() => void vi.useFakeTimers())
afterEach(() => {
  for (const leave of gone.splice(0)) leave()
  vi.useRealTimers()
})

test("a name goes once it has stood, the last one said alone", () => {
  const { say, sent } = naming({ a: {} })
  say("a", { title: "ls", detail: "~" })
  vi.advanceTimersByTime(SETTLED - 1)
  say("a", { title: "zsh", detail: "~", edits: "unsaved" })
  vi.advanceTimersByTime(SETTLED - 1)
  expect(sent).toEqual([])
  vi.advanceTimersByTime(1)
  // Its edits are the page's: no name.
  expect(sent).toEqual([{ pane: "a", named: { title: "zsh", detail: "~" } }])
})

test("what a Pane says its close ends goes with its name, for a client it said nothing to yet (#4311)", () => {
  const { say, sent } = naming({ a: {} })
  say("a", { title: "pnpm dev", detail: "~", ends: "pnpm dev" })
  vi.advanceTimersByTime(SETTLED)
  expect(sent).toEqual([
    { pane: "a", named: { title: "pnpm dev", detail: "~", ends: "pnpm dev" } },
  ])
})

test("what the engine keeps already is not sent again", () => {
  const kept = { a: { named: { title: "zsh", detail: null } }, b: {} }
  const { say, sent } = naming(kept)
  // A program that ran for a moment: back to what is kept.
  say("a", { title: "ls", detail: null })
  say("a", { title: "zsh", detail: null })
  // None said, none kept.
  say("b", null)
  vi.advanceTimersByTime(SETTLED)
  expect(sent).toEqual([])
})

test("a name taken back, or of no words, is forgotten by the engine", () => {
  const kept = {
    a: { named: { title: "zsh", detail: null } },
    b: { named: { title: "vim", detail: null } },
  }
  const { say, sent } = naming(kept)
  say("a", null)
  say("b", { title: " ", detail: "x" })
  vi.advanceTimersByTime(SETTLED)
  expect(sent).toEqual([
    { pane: "a", named: null },
    { pane: "b", named: null },
  ])
})

test("a Pane drawn no more by then, or one not drawn, forgets nothing the engine keeps", () => {
  const kept = { a: { named: { title: "zsh", detail: null } } }
  const { names, draw, say, sent } = naming(kept)
  // It says none, and is drawn no more before that has stood: as one
  // out in a window of its own.
  say("a", null)
  gone.splice(0).forEach((leave) => leave())
  vi.advanceTimersByTime(SETTLED)
  expect(sent).toEqual([])
  // What it says as it goes, after its frame, is not heard at all.
  say("a", null)
  names.said("a")
  vi.advanceTimersByTime(SETTLED)
  expect(sent).toEqual([])
  // Drawn again, it is heard.
  draw("a")
  say("a", { title: "vim", detail: null })
  vi.advanceTimersByTime(SETTLED)
  expect(sent).toEqual([{ pane: "a", named: { title: "vim", detail: null } }])
})

test("a Pane no arrangement holds, or a Naming stopped, sends nothing", () => {
  const { names, draw, say, sent } = naming({ a: {} })
  draw("gone")
  say("gone", { title: "zsh", detail: null })
  vi.advanceTimersByTime(SETTLED)
  say("a", { title: "zsh", detail: null })
  names.stop()
  vi.advanceTimersByTime(SETTLED)
  expect(sent).toEqual([])
})

test("the names kept are one map, the same while they are", () => {
  const pane = (id: string, named?: Named) => ({
    id,
    project: "p",
    kind: "a.a",
    args: {},
    ...(named && { named }),
  })
  const list = (...panes: ReturnType<typeof pane>[]) => [
    { id: "w", columns: [{ id: "c", panes, full: false }] },
  ]
  const vim = { title: "vim", detail: null }
  const first = namesOf(list(pane("a", vim), pane("b")), new Map())
  expect([...first]).toEqual([["a", vim]])
  // Read again from other objects that say the same: the same map.
  const again = namesOf(list(pane("a", { ...vim }), pane("b")), first)
  expect(again).toBe(first)
  const other = namesOf(list(pane("a"), pane("b", vim)), first)
  expect([...other]).toEqual([["b", vim]])
})

test("a name its engine could not be reached for goes again, and one it refused does not", async () => {
  const answers = [
    () => Promise.reject(new Unreachable("arc", "arc is away")),
    () => Promise.resolve({}),
  ]
  const { say, sent } = naming({ a: {} }, () => answers.shift()!())
  say("a", { title: "vim", detail: null })
  await vi.advanceTimersByTimeAsync(SETTLED)
  expect(sent).toHaveLength(1)
  await vi.advanceTimersByTimeAsync(AGAIN)
  expect(sent).toHaveLength(2)
  await vi.advanceTimersByTimeAsync(AGAIN * 2)
  expect(sent).toHaveLength(2)

  const warn = vi.spyOn(console, "warn").mockImplementation(() => {})
  const refused = naming({ b: {} }, () => Promise.reject(new Error("no")))
  refused.say("b", { title: "vim", detail: null })
  await vi.advanceTimersByTimeAsync(SETTLED + AGAIN * 2)
  expect(refused.sent).toHaveLength(1)
  warn.mockRestore()
})
