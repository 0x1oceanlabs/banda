// @vitest-environment happy-dom
/**
 * One Pane with no window (ADR 0202, decision 2): a Task's Thread, named
 * by its ID by the place that shows it, with nothing of the window's shell
 * and no composer, drawn without a Pane made in the machine's workspaces.
 */
import type {
  Engine,
  Event,
  EventFilter,
  ProjectId,
  Status,
} from "@banda/contract"
import type { StartsOnNow } from "@banda/contract/harnesses"
import { FORGETTING, type HostsDevice, KeptHosts } from "@banda/core"
import { HostsContext } from "@banda/core/react"
import { act } from "react"
import { createRoot } from "react-dom/client"
import { afterEach, expect, test, vi } from "vitest"
import { One, type Said } from "./One"
import { NEW, oneOf, oneRoute, type Shown } from "@banda/contract/one"

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })
// A Thread clears Find's highlights as it opens. Happy DOM has no registry.
vi.stubGlobal("CSS", { supports: () => false, highlights: new Map() })

// Its machine lists Project p1 alone.
const LISTED = vi.hoisted(() => ({
  state: "ready" as const,
  value: [{ id: "p1", name: "p1", sign: { kind: "letters", text: "P" } }],
}))
vi.mock("@banda/ui/hooks/use-projects", async (original) => ({
  ...(await original<typeof import("@banda/ui/hooks/use-projects")>()),
  useProjects: () => ({
    listed: LISTED,
    said: undefined,
    put: () => undefined,
  }),
}))

afterEach(() => document.body.replaceChildren())

const OPEN: Status = {
  state: "open",
  engine: "0.0.0",
  modules: ["agents"],
  boot: "b1",
} as Status

/** An engine open with the agents module. It answers only where a new
 * Task starts, when given, and records what the page asks by name. */
function quiet(starts?: Promise<StartsOnNow>) {
  const status = starts ? { ...OPEN, machine: "here" as ProjectId } : OPEN
  const asked: string[] = []
  const sent = vi.fn()
  let changed: ((event: Event) => void) | undefined
  const pending = () => new Promise<never>(() => undefined)
  const engine = new Proxy(
    {},
    {
      get: (_, name) => {
        if (name === "status") return status
        if (name === "stale") return !starts
        if (name === "then") return undefined
        if (name === "in") return () => engine
        if (name === "watch")
          return (watcher: (status: Status) => void) => {
            watcher(status)
            return () => undefined
          }
        if (name === "follow")
          return (
            _project: ProjectId,
            _at: number,
            filter: EventFilter,
            hear: (event: Event) => void
          ) => {
            if (
              filter?.module === "harnesses" &&
              filter.kinds?.includes("account_changed")
            )
              changed = hear
            return () => {
              if (changed === hear) changed = undefined
            }
          }
        return (method?: unknown, args?: unknown) => {
          if (typeof method === "string") asked.push(method)
          if (method === "harnesses.starts_on" && starts) return starts
          if (method === "agents.send") sent(args)
          return name === "read" ||
            name === "command" ||
            name === "run" ||
            name === "call"
            ? pending()
            : () => undefined
        }
      },
    }
  ) as Engine
  const changeAccount = (next: Promise<StartsOnNow>) => {
    starts = next
    changed!({ seq: 2, kind: "account_changed" } as Event)
  }
  return { engine, asked, sent, changeAccount }
}

const NO_HOSTS: HostsDevice = {
  follow: () => undefined,
  engine: () => Promise.reject(new Error("No other machine here.")),
  start: () => undefined,
}

async function drawn(
  said: Said,
  shown: Shown = THREAD,
  starts?: Promise<StartsOnNow>
) {
  const { engine, ...calls } = quiet(starts)
  const hosts = new KeptHosts(NO_HOSTS, FORGETTING, engine)
  const root = createRoot(
    document.body.appendChild(document.createElement("div"))
  )
  await act(async () =>
    root.render(
      <HostsContext value={hosts}>
        <One engine={engine} shown={shown} said={said} />
      </HostsContext>
    )
  )
  return { ...calls, root }
}

/** A Task's Thread with no composer, as the phone's frame names it. */
const THREAD: Shown = {
  project: "p1" as ProjectId,
  kind: "agents.task",
  shows: "t1",
  writes: true,
}

const said = () => ({
  title: vi.fn(),
  opens: vi.fn(),
  writes: {
    put: vi.fn(),
    takes: vi.fn<Said["writes"]["takes"]>(() => () => {}),
    asking: vi.fn(),
  },
})

test("the route names a Pane by its Project, its kind and the ID of what it shows, and nothing else", () => {
  expect(oneOf(oneRoute(THREAD))).toEqual(THREAD)
  const writing: Shown = {
    project: THREAD.project,
    kind: "agents.task",
    shows: "t1",
  }
  expect(oneOf(oneRoute(writing))).toEqual(writing)
  expect(oneOf("#pane/abc")).toBeUndefined()
  expect(oneOf("#one/p1/agents.task")).toBeUndefined()
  expect(oneOf("#one/p1/agents.task/t1/shell")).toBeUndefined()
  expect(oneOf("#one/p1/agents.task/%E0%A4%A")).toBeUndefined()
})

test("it draws the Pane alone: no tile, header or sidebar, nothing in focus, no Pane made (#4283)", async () => {
  const told = said()
  const { asked, root } = await drawn(told)
  const one = document.querySelector("[data-one]")
  expect(one).not.toBeNull()
  for (const shell of ["[data-tile]", "[data-stack]", "header", "nav", "aside"])
    expect(document.querySelector(shell), shell).toBeNull()
  expect(document.activeElement).toBe(document.body)
  expect(asked).not.toContain("workspaces.open")
  expect(told.title).toHaveBeenCalledWith("New Task")
  expect(document.querySelector("[contenteditable]")).toBeNull()
  // Its Thread hands the place its send, for what the place writes (#4422).
  expect(told.writes.takes).toHaveBeenCalledWith(expect.any(Function))
  // No Question stands open: the place keeps its box (#4513).
  expect(told.writes.asking).toHaveBeenLastCalledWith(false)
  // What the place wrote goes as the composer's Send does, and is held
  // as it is: this test's machine is away, and no queue keeps it.
  const [send] = told.writes.takes.mock.calls[0]!
  let sent: unknown
  await act(async () => void (sent = await send("hello")))
  expect(sent).toEqual({
    unsent: expect.stringContaining("it would wait until"),
  })
  expect(asked).not.toContain("agents.send")
  act(() => root.unmount())
})

test.each(["terminal.terminal", "browser.browser", "files.file", "nothing"])(
  "a link shows only a kind made by its ID: %s is drawn as nothing (#4283)",
  async (kind) => {
    const { asked, root } = await drawn(said(), { ...THREAD, kind })
    expect(document.querySelector("[data-one]")).toBeNull()
    expect(document.body.textContent).toContain(
      "This place shows one thing that is there"
    )
    expect(asked).toEqual([])
    act(() => root.unmount())
  }
)

test("a Project no machine has is said to be so, not waited for (#4283)", async () => {
  const { root } = await drawn(said(), {
    ...THREAD,
    project: "p2" as ProjectId,
  })
  expect(document.body.textContent).toContain(
    "No machine Banda reaches has this Project."
  )
  act(() => root.unmount())
})

test("a new Task where the place writes is the Thread its first send makes, and a link makes none (#4452)", async () => {
  const told = said()
  const fresh = { ...THREAD, shows: NEW }
  expect(oneOf(oneRoute(fresh))).toEqual(fresh)
  const { asked, root } = await drawn(told, fresh)
  expect(document.querySelector("[data-one]")).not.toBeNull()
  expect(told.title).toHaveBeenCalledWith("New Task")
  expect(told.writes.takes).toHaveBeenCalledWith(expect.any(Function))
  expect(asked).not.toContain("agents.send")
  expect(told.opens).not.toHaveBeenCalled()
  act(() => root.unmount())
})

test("a new Task takes the phone's first message once it knows the Account (#5019)", async () => {
  // The previous Task on that machine knew an Account. The draft can
  // show it, but a first message must wait for the machine's answer.
  const previous = await drawn(
    said(),
    { ...THREAD, shows: NEW },
    Promise.resolve({
      at: 1,
      starts: { id: "old", default: "old", fallback: false },
    })
  )
  act(() => previous.root.unmount())
  const told = said()
  let answer!: (now: StartsOnNow) => void
  const starts = new Promise<StartsOnNow>((resolve) => (answer = resolve))
  const { asked, root } = await drawn(told, { ...THREAD, shows: NEW }, starts)
  expect(asked).toContain("harnesses.starts_on")
  expect(told.writes.takes).not.toHaveBeenCalled()
  await act(async () =>
    answer({ at: 2, starts: { id: "fake", default: "fake", fallback: false } })
  )
  expect(told.writes.takes).toHaveBeenCalledTimes(1)
  expect(asked).not.toContain("agents.send")
  act(() => root.unmount())
})

test("the first message waits for a new Account while the same Task stays open (#5019)", async () => {
  const told = said()
  const release = vi.fn()
  told.writes.takes.mockReturnValue(release)
  const { changeAccount, sent, root } = await drawn(
    told,
    { ...THREAD, shows: NEW },
    Promise.resolve({
      at: 1,
      starts: { id: "A", default: "A", fallback: false },
    })
  )
  expect(told.writes.takes).toHaveBeenCalledTimes(1)
  let answer!: (now: StartsOnNow) => void
  await act(async () =>
    changeAccount(new Promise((resolve) => (answer = resolve)))
  )
  expect(release).toHaveBeenCalledTimes(1)
  expect(told.writes.takes).toHaveBeenCalledTimes(1)
  expect(sent).not.toHaveBeenCalled()
  await act(async () =>
    answer({ at: 2, starts: { id: "B", default: "B", fallback: false } })
  )
  const [send] = told.writes.takes.mock.calls[1]!
  await act(async () => void send("hello"))
  expect(sent).toHaveBeenCalledExactlyOnceWith(
    expect.objectContaining({ harness: "B", text: "hello" })
  )
  act(() => root.unmount())
})

test("a machine with no Account on gives the first message back with why (#5019)", async () => {
  const told = said()
  const { asked, root } = await drawn(
    told,
    { ...THREAD, shows: NEW },
    Promise.resolve({ at: 2 })
  )
  const [send] = told.writes.takes.mock.calls[0]!
  expect(await send("hello")).toMatchObject({
    unsent: expect.stringContaining("Settings → Agents"),
  })
  expect(asked).not.toContain("agents.send")
  act(() => root.unmount())
})

test.each([
  ["with no place that writes", { shows: NEW, writes: undefined }],
  ["of a kind a link names none of", { shows: NEW, kind: "terminal.terminal" }],
])("a new one %s is drawn as nothing (#4452)", async (_, shown) => {
  const { asked, root } = await drawn(said(), { ...THREAD, ...shown })
  expect(document.querySelector("[data-one]")).toBeNull()
  expect(document.body.textContent).toContain(
    "This place shows one thing that is there"
  )
  expect(asked).toEqual([])
  act(() => root.unmount())
})
