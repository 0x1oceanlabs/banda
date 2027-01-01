// @vitest-environment happy-dom
import type { Engine, ProjectId } from "@banda/contract"
import { project } from "@banda/core/testing"
import type { Listed, Report, WatchProps } from "@banda/ui/pane"
import { act, useEffect } from "react"
import { createRoot } from "react-dom/client"
import { beforeEach, expect, test, vi } from "vitest"

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

/** What each Watch drawn last says with, by its App and its Project. */
const says = new Map<string, WatchProps["report"]>()
const heard: (string | undefined)[] = []
/** Each Watch of an App's own that is drawn now, by its App and Project. */
const live = new Set<string>()
const terminals = () => [...live].filter((it) => it.startsWith("terminal "))

vi.mock("../registry", () => {
  const app = (id: string) => ({
    module: { id, engine: true },
    watch: {
      Watch: ({ host, project, report }: WatchProps) => {
        heard.push(host)
        says.set(`${id} ${project}`, report)
        useEffect(() => {
          live.add(`${id} ${project}`)
          return () => void live.delete(`${id} ${project}`)
        }, [project])
        return null
      },
    },
  })
  // The agents' and the terminals' lists come from the machine's inbox
  // where it carries them: the list is what it said of a Project last.
  // Every inbox carries the agents'.
  const inboxOf = (id: string, always?: true) => ({
    always,
    take: (_: unknown, piece: { type: string; list?: unknown }) =>
      piece.type === "listed" ? piece.list : undefined,
    Watch: ({ project, report, view }: WatchProps & { view: unknown }) => {
      fromInbox.push(`${id} ${project}`)
      says.set(`inbox ${project}`, report)
      report({ listed: view as Listed[] })
      return null
    },
  })
  return {
    runs: () => true,
    moduleOf: (kind: string) => kind.split(".")[0],
    watches: [app("agents"), app("terminal")],
    inboxed: [
      {
        module: { id: "agents", engine: true },
        inbox: inboxOf("agents", true),
      },
      { module: { id: "terminal", engine: true }, inbox: inboxOf("terminal") },
    ],
  }
})

/** The App and Project of each list drawn from the inbox, each time. */
const fromInbox: string[] = []

const { Watches } = await import("./Watches")
const { markAway, newStores, StoresContext } = await import("./stores")

const p = "p" as ProjectId
const q = "q" as ProjectId
const task = (id: string): Listed => ({
  id,
  title: id,
  mark: "idle",
  changed: 0,
  pane: { kind: "agents.task", args: { thread: id } },
})

beforeEach(() => {
  says.clear()
  live.clear()
  heard.length = 0
  fromInbox.length = 0
})

/** arc's Watches of `p` and `q`, drawn anew as it is live again. */
async function arcLive(stores = newStores()) {
  const root = createRoot(
    document.body.appendChild(document.createElement("div"))
  )
  const draw = (modules: readonly string[], projects: readonly ProjectId[]) =>
    act(() =>
      root.render(
        <StoresContext value={stores}>
          <Watches
            engine={{} as Engine}
            modules={modules}
            projects={projects.map((id) => project(id))}
            host="arc"
          />
        </StoresContext>
      )
    )
  await draw(["agents", "terminal"], [p, q])
  return {
    stores,
    draw,
    say: (app: string, project: ProjectId, listed: Report["listed"]) =>
      act(() => says.get(`${app} ${project}`)!({ listed })),
    /** Its link broke: its Watches go, and its rows stand as last heard. */
    breaks: async () => {
      await act(() => root.unmount())
      markAway(stores, ["arc"])
    },
    /** The rows, a `~` before one that stands as last heard. */
    rows: () =>
      Object.values(stores.items.get())
        .flat()
        .map((one) => `${one.away ? "~" : ""}${one.id}`)
        .sort(),
  }
}

// Another machine that refuses its list says it has no Task there only
// while its name reaches each Watch (`refused.test.tsx`).
test("another host's Watches tell each Watch the host's name", async () => {
  await arcLive()
  expect(new Set(heard)).toEqual(new Set(["arc"]))
})

test("a machine that is back keeps each App's rows as last heard until that App's own Watch said them again, so a link that breaks before it did loses none", async () => {
  const first = await arcLive()
  await first.say("agents", p, [task("a")])
  await first.say("agents", q, [task("b")])
  expect(first.rows()).toEqual(["a", "b"])
  await first.breaks()
  expect(first.rows()).toEqual(["~a", "~b"])

  // Back: its terminals speak first, then one Project's Tasks.
  const again = await arcLive(first.stores)
  await again.say("terminal", p, [])
  await again.say("terminal", q, [])
  expect(again.rows()).toEqual(["~a", "~b"])
  await again.say("agents", p, [task("a"), task("c")])
  expect(again.rows()).toEqual(["a", "c", "~b"])
  await again.breaks()
  expect(again.rows()).toEqual(["~a", "~b", "~c"])

  // What went meanwhile goes as the Watch says so.
  const last = await arcLive(first.stores)
  await last.say("agents", q, [])
  await last.say("agents", p, [task("c")])
  expect(last.rows()).toEqual(["c"])
  await last.breaks()
})

test("rows no Watch is to say again go: of an App the machine runs no more, and of a Project it has no more", async () => {
  const first = await arcLive()
  await first.say("agents", p, [task("a")])
  await first.say("agents", q, [task("b")])
  await first.breaks()

  const again = await arcLive(first.stores)
  await again.say("terminal", p, [])
  expect(again.rows()).toEqual(["~a", "~b"])
  await again.draw(["agents", "terminal"], [p])
  expect(again.rows()).toEqual(["~a"])
  await again.draw(["terminal"], [p])
  expect(again.rows()).toEqual([])
  await again.breaks()
})

/** An engine that counts what is opened on it, and says what its inbox
 * says through `say`. */
function counting() {
  const opened: string[] = []
  let say: ((piece: unknown) => void) | undefined
  let end: (() => void) | undefined
  const engine = {
    stream: (
      _: ProjectId | undefined,
      method: string,
      __: unknown,
      onPiece: (piece: unknown) => void,
      onEnd: () => void
    ) => {
      opened.push(method)
      if (method === "calls.inbox") [say, end] = [onPiece, onEnd]
      return () => {}
    },
  } as unknown as Engine
  return {
    engine,
    opened,
    say: (piece: unknown) => act(() => say!(piece)),
    end: () => act(() => end!()),
  }
}

/** Twenty Projects' Watches on `engine`, with `modules`: arc's, or this
 * machine's, where `host` is null. */
async function twenty(
  engine: Engine,
  modules: readonly string[],
  host: string | null = "arc"
) {
  const stores = newStores()
  const projects = Array.from({ length: 20 }, (_, i) => `p${i}` as ProjectId)
  const root = createRoot(
    document.body.appendChild(document.createElement("div"))
  )
  await act(() =>
    root.render(
      <StoresContext value={stores}>
        <Watches
          engine={engine}
          modules={modules}
          projects={projects.map((id) => project(id))}
          host={host ?? undefined}
        />
      </StoresContext>
    )
  )
  return { stores, projects, root }
}

test("an engine with an inbox has the agents' lists of all its Projects in one stream, and one from before a Watch of each", async () => {
  // From before: a Watch for each Project, for each App.
  const before = counting()
  const old = await twenty(before.engine, ["agents", "terminal"])
  expect(heard.length).toBe(40)
  expect(before.opened).toEqual([])
  await act(() => old.root.unmount())

  // With an inbox that says no more than the agents' lists, as the first
  // ones: one stream, and the terminals' Watches.
  heard.length = 0
  const after = counting()
  const now = await twenty(after.engine, ["agents", "terminal", "calls"])
  expect(after.opened).toEqual(["calls.inbox"])
  expect(terminals().length).toBe(20)
  expect(fromInbox).toEqual([])
  // A Project's list is drawn as the inbox says it, and its rows flow.
  await after.say({
    type: "listed",
    project: "p3",
    module: "agents",
    list: [task("a")],
  })
  expect(new Set(fromInbox)).toEqual(new Set(["agents p3"]))
  expect(terminals().length).toBe(20)
  // Once it said all, a Project it did not name goes.
  await after.say({ type: "whole", projects: ["p3"] })
  expect(
    Object.values(now.stores.items.get())
      .flat()
      .map((one) => one.id)
  ).toEqual(["a"])
  await act(() => now.root.unmount())
})

test("an inbox that says it carries the terminals' calls too leaves no Watch reading a Project it said them of", async () => {
  const after = counting()
  const now = await twenty(after.engine, ["agents", "terminal", "calls"])
  // Until it says so, the terminals' Watches read them, as from one that
  // says the agents' lists alone, and each until it said that Project's.
  expect(terminals().length).toBe(20)
  const takes = ["agents", "terminal"]
  await after.say({ type: "whole", projects: now.projects, takes })
  expect(terminals().length).toBe(20)
  const calls = (project: string, list: Listed[]) =>
    after.say({ type: "listed", project, module: "terminal", list, takes })
  await calls("p3", [task("t")])
  expect(terminals()).not.toContain("terminal p3")
  expect(terminals().length).toBe(19)
  expect(new Set(fromInbox)).toEqual(new Set(["terminal p3"]))
  for (const project of now.projects) await calls(project, [])
  expect(terminals()).toEqual([])
  expect(after.opened).toEqual(["calls.inbox"])
  // Heard anew from an engine from before, as one put back on its place:
  // its lists say nothing of the terminals', whose Watches read them.
  await after.say({
    type: "listed",
    project: "p3",
    module: "agents",
    list: [task("a")],
  })
  expect(terminals().length).toBe(20)
  await act(() => now.root.unmount())
})

test("the lists are whole once each Project's every Watch listed, and not before", async () => {
  const after = counting()
  const now = await twenty(after.engine, ["agents", "terminal", "calls"], null)
  const takes = ["agents", "terminal"]
  const pieces = now.projects.flatMap((project) =>
    takes.map((module) => ({ project, module }))
  )
  for (const [i, piece] of pieces.entries()) {
    expect(now.stores.whole.get(), String(i)).toBe(false)
    await after.say({ type: "listed", ...piece, list: [], takes })
  }
  expect(now.stores.whole.get()).toBe(true)
  await act(() => now.root.unmount())
})

test("a terminal's call its Watch listed stands as the inbox takes its Project over", async () => {
  const after = counting()
  const now = await twenty(after.engine, ["agents", "terminal", "calls"])
  const rows = () =>
    Object.values(now.stores.items.get())
      .flat()
      .map((one) => one.id)
  await act(() => says.get("terminal p3")!({ listed: [task("t")] }))
  expect(rows()).toEqual(["t"])
  const takes = ["agents", "terminal"]
  await after.say({
    type: "listed",
    project: "p3",
    module: "agents",
    list: [],
    takes,
  })
  expect(rows()).toEqual(["t"])
  const list = [task("t")]
  await after.say({
    type: "listed",
    project: "p3",
    module: "terminal",
    list,
    takes,
  })
  expect(terminals()).not.toContain("terminal p3")
  expect(rows()).toEqual(["t"])
  await act(() => now.root.unmount())
})

test("an inbox opened again for one who may no longer hear the terminals' calls says none, and what it said of them goes", async () => {
  vi.useFakeTimers()
  try {
    const after = counting()
    const now = await twenty(after.engine, ["agents", "terminal", "calls"])
    const rows = () =>
      Object.values(now.stores.items.get())
        .flat()
        .map((one) => one.id)
    await after.say({
      type: "whole",
      projects: ["p3"],
      takes: ["agents", "terminal"],
    })
    await after.say({
      type: "listed",
      project: "p3",
      module: "terminal",
      list: [task("t")],
      takes: ["agents", "terminal"],
    })
    expect(rows()).toEqual(["t"])
    // Made a viewer: the engine ends it, and opened again it says no
    // terminal calls them, and no Watch reads one.
    await after.end()
    // Until it says again, the terminals' own Watch reads them, as one
    // that may not reach it again would.
    expect(terminals()).toContain("terminal p3")
    await act(() => vi.advanceTimersByTime(2_000))
    expect(after.opened).toEqual(["calls.inbox", "calls.inbox"])
    await after.say({
      type: "listed",
      project: "p3",
      module: "terminal",
      list: [],
      takes: ["agents", "terminal"],
    })
    expect(terminals()).not.toContain("terminal p3")
    expect(rows()).toEqual([])
    await act(() => now.root.unmount())
  } finally {
    vi.useRealTimers()
  }
})

test("one that left, said again by a list read anew, is followed once, and again only as it leaves again", async () => {
  const arc = await arcLive()
  const left = (...items: [string, number][]) =>
    act(() =>
      says.get(`agents ${p}`)!({
        listed: [],
        left: items.map(([item, at]) => ({ item, to: q, at })),
      })
    )
  await left(["t9", 1])
  expect(arc.stores.moved.get().map((one) => one.item)).toEqual(["t9"])
  // The Window followed it.
  arc.stores.moved.set([])
  await left(["t9", 1])
  expect(arc.stores.moved.get()).toEqual([])
  // It came back and left again for the same Project while the link was
  // down: the list read anew says another leave.
  await left(["t9", 3])
  expect(arc.stores.moved.get().map((one) => one.item)).toEqual(["t9"])
  arc.stores.moved.set([])
  await left(["t9", 3], ["t8", 4])
  expect(arc.stores.moved.get().map((one) => one.item)).toEqual(["t8"])
  arc.stores.moved.set([])
  // An engine from before says no time: the same ones are not news.
  await act(() =>
    says.get(`agents ${p}`)!({
      listed: [],
      left: [
        { item: "t9", to: q },
        { item: "t8", to: q },
      ],
    })
  )
  expect(arc.stores.moved.get()).toEqual([])
})
