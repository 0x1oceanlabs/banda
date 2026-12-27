import type { Look } from "@banda/contract/look"
import type { Engine, Event, ProjectId } from "@banda/contract"
import type { ListedThread } from "@banda/contract/agents"
import { keyNamed } from "@banda/core"
import { expect, test, vi } from "vitest"

import {
  followMachines,
  followTasks,
  type Listed,
  type Named,
  type Row,
  TASKS,
} from "./tasks"

const task = (id: string, updated_at: number, more: object = {}) =>
  ({
    id,
    title: id,
    updated_at,
    asking: [],
    ...more,
  }) as unknown as ListedThread

/** An engine with two Projects, whose lists a test changes and says;
 * with `rows`, one that says each row whole (P4-5). */
function machine(rows = false) {
  const lists = new Map<string, ListedThread[]>([
    ["a", [task("a1", 10), task("a2", 30, { archived: { at: 1 } })]],
    ["b", [task("b1", 20)]],
  ])
  /** What `projects.listed` says of each Project beyond its name. */
  const projects = new Map<string, object>([
    ["a", {}],
    ["b", {}],
  ])
  const following = new Map<
    string,
    {
      filter: object
      onEvent: (event?: Event) => void
      onEnd: (refusal?: object) => void
    }
  >()
  const stopped: string[] = []
  /** Set, the next `agents.tasks` fails as a read lost with the link. */
  const lost = { next: false }
  let changed: ((value: { rev: string }) => void) | undefined
  let mode: Look["mode"] = "light"
  const paint = (next: Look["mode"]) => {
    mode = next
    changed?.({ rev: next })
  }
  const call = vi.fn(
    (method: string, _params: object, options?: { project?: string }) => {
      if (method === "look.read") return Promise.resolve({ mode, desk: {} })
      if (method === "projects.listed")
        return Promise.resolve({
          at: 5,
          projects: [...projects].map(([id, more]) => ({
            id,
            name: `Project ${id}`,
            ...more,
          })),
        })
      if (lost.next) {
        lost.next = false
        return Promise.reject(new Error("lost"))
      }
      return Promise.resolve({
        at: 7,
        tasks: lists.get(options!.project!) ?? [],
        ...(rows && { rows: true, reader: "p" }),
      })
    }
  )
  const watchers = new Set<(status: object) => void>()
  let status: object = { state: "open", machine: "m" }
  const say = (next: object) => {
    status = next
    for (const watcher of watchers) watcher(status)
  }
  const engine = {
    call,
    stream: (_: unknown, name: string, _args: object, hear: typeof changed) => {
      expect(name).toBe("look.changed")
      changed = hear
      paint(mode)
      return () => stopped.push(name)
    },
    get status() {
      return status
    },
    watch: (heard: (status: object) => void) => {
      watchers.add(heard)
      heard(status)
      return () => {
        watchers.delete(heard)
        stopped.push("watch")
      }
    },
    follow: (
      project: string,
      _after: number,
      filter: object,
      onEvent: (event?: Event) => void,
      onEnd: () => void
    ) => {
      following.set(project, { filter, onEvent, onEnd })
      return () => stopped.push(project)
    },
  } as unknown as Engine
  const reads = (project: string) =>
    call.mock.calls.filter(
      ([method, , options]) =>
        method === "agents.tasks" && options?.project === project
    ).length
  /** The link drops and opens again. */
  const again = () => {
    say({ state: "lost", retryIn: 0 })
    say({ state: "open", machine: "m" })
  }
  return {
    engine,
    paint,
    lists,
    projects,
    following,
    stopped,
    reads,
    lost,
    again,
    say,
    call,
  }
}

const settled = () => new Promise((done) => setTimeout(done, 0))
const ids = (rows: Row[] | undefined) => rows?.map((row) => row.task.id)

test("every Project's Tasks are one list, the latest first, with none archived", async () => {
  const { engine } = machine()
  let rows: Row[] | undefined
  let starts: Named[] | undefined
  followTasks(
    engine,
    "first",
    (now, of) => {
      rows = now
      starts = of
    },
    () => undefined
  )
  await settled()

  expect(ids(rows)).toEqual(["b1", "a1"])
  expect(rows?.[0]).toMatchObject({
    project: "b" as ProjectId,
    in: "Project b",
  })
  // A Task starts in a Project by its name, or in none: the machine's
  // own ID, last.
  expect(starts?.at(-1)).toEqual({ id: "m", name: "No Project", none: true })
  expect(starts?.map(({ id }) => id).sort()).toEqual(["a", "b", "m"])
})

test("a Project's list is read again as its Agents say anything, once for a burst", async () => {
  const { engine, lists, following, reads } = machine()
  let rows: Row[] | undefined
  followTasks(
    engine,
    "first",
    (now) => (rows = now),
    () => undefined
  )
  await settled()

  lists.set("a", [task("a1", 10), task("a3", 40)])
  for (let i = 0; i < 5; i++) following.get("a")!.onEvent()
  await settled()

  expect(ids(rows)).toEqual(["a3", "b1", "a1"])
  // The first read, one for the burst's first event, one for the rest.
  expect(reads("a")).toBe(3)
  expect(reads("b")).toBe(1)
})

test("a subscription the engine ends is read and followed again; a refused one is not", async () => {
  const { engine, following, reads } = machine()
  followTasks(
    engine,
    "first",
    () => undefined,
    () => undefined
  )
  await settled()

  const first = following.get("a")
  first!.onEnd()
  await settled()
  expect(reads("a")).toBe(2)
  expect(following.get("a")).not.toBe(first)

  following.get("b")!.onEnd({ code: "forbidden", message: "no" })
  await settled()
  expect(reads("b")).toBe(1)
})

test("stopping ends each subscription, and a read that fails is said", async () => {
  const { engine, stopped } = machine()
  const stop = followTasks(
    engine,
    "first",
    () => undefined,
    () => undefined
  )
  await settled()
  stop()
  expect(stopped.sort()).toEqual(["a", "b", "m", "watch"])

  const failed: string[] = []
  const broken = {
    watch: (heard: (status: object) => void) => {
      heard({ state: "open" })
      return () => undefined
    },
    call: () => Promise.reject(new Error("away")),
    follow: () => () => undefined,
  }
  const end = followTasks(
    broken as unknown as Engine,
    "first",
    () => undefined,
    (why) => failed.push(why)
  )
  await settled()
  expect(failed).toEqual(["away"])
  end()
})

test("a read that failed is asked again after a wait, with no act of the Person's", async () => {
  const { engine, lost } = machine()
  let rows: Row[] | undefined
  const failed: string[] = []
  lost.next = true
  const stop = followTasks(
    engine,
    "first",
    (now) => (rows = now),
    (why) => failed.push(why)
  )
  await settled()
  expect(failed).toEqual(["lost"])
  expect(ids(rows)).not.toEqual(["b1", "a1"])

  await new Promise((done) => setTimeout(done, 600))
  expect(ids(rows)).toEqual(["b1", "a1"])
  stop()
})

test("a link that opens again reads nothing while its subscriptions stand", async () => {
  const { engine, reads, again } = machine()
  const stop = followTasks(
    engine,
    "first",
    () => undefined,
    () => undefined
  )
  await settled()
  const before = vi.mocked(engine.call).mock.calls.length

  again()
  await settled()
  expect(vi.mocked(engine.call).mock.calls.length).toBe(before)
  expect(reads("a")).toBe(1)
  stop()
})

test("a Project made while the list is open shows its Tasks, and one archived leaves", async () => {
  const { engine, lists, projects, following, stopped } = machine()
  let rows: Row[] | undefined
  followTasks(
    engine,
    "first",
    (now) => (rows = now),
    () => undefined
  )
  await settled()
  expect(following.get("m")!.filter).toEqual({
    module: "projects",
    kinds: ["changed"],
  })

  // A Task with no Project has a Project of its own, with no name.
  projects.set("s", { scratch: true, name: "" })
  lists.set("s", [task("s1", 50)])
  projects.set("b", { archived: true })
  following.get("m")!.onEvent()
  await settled()

  expect(ids(rows)).toEqual(["s1", "a1"])
  expect(rows?.[0].in).toBe("")
  expect(stopped).toContain("b")
})

test("an archived Project and one whose folder is missing are not read", async () => {
  const { engine, projects, reads } = machine()
  projects.set("a", { archived: true })
  projects.set("b", { missing: true })
  let rows: Row[] | undefined
  followTasks(
    engine,
    "first",
    (now) => (rows = now),
    () => undefined
  )
  await settled()
  expect(rows).toEqual([])
  expect(reads("a") + reads("b")).toBe(0)
})

test("the list follows the kinds the window's list does, and no streamed reply", async () => {
  const { engine, following } = machine()
  followTasks(
    engine,
    "first",
    () => undefined,
    () => undefined
  )
  await settled()
  expect(following.get("a")!.filter).toBe(TASKS)
  expect(TASKS.kinds).not.toContain("reply.grew")
})

/** A fact of `kind` about `subject`, as a Project's Agents say it. */
const fact = (kind: string, payload: object, subject: string, seq = 8) =>
  ({
    seq,
    id: `e${seq}`,
    module: "agents",
    kind,
    version: 1,
    subject,
    author: { kind: "person", id: "p" },
    at: seq,
    payload,
  }) as unknown as Event

test("from an engine that says each row whole, a row is put in place with no read, and only the reader's own parts are read (P4-5)", async () => {
  const { engine, lists, following, reads, call } = machine(true)
  let rows: Row[] | undefined
  followTasks(
    engine,
    "first",
    (now) => (rows = now),
    () => undefined
  )
  await settled()
  expect(reads("a")).toBe(1)

  const a1 = task("a1", 50, { title: "herons" })
  following.get("a")!.onEvent(fact("thread.listed", { row: a1 }, "a1"))
  await settled()
  expect(ids(rows)).toEqual(["a1", "b1"])
  expect(rows?.[0]?.task.title).toBe("herons")
  // What the row says again is not read, nor another Person's mark.
  following.get("a")!.onEvent(fact("message.posted", { text: "hi" }, "a1"))
  following
    .get("a")!
    .onEvent(fact("thread.seen", { thread: "a1", person: "q" }, "a1"))
  await settled()
  expect(reads("a")).toBe(1)

  // The reader's own mark reads that row alone.
  lists.set("a", [task("a1", 50, { title: "herons", pinned: 9 })])
  following
    .get("a")!
    .onEvent(
      fact("thread.pinned", { thread: "a1", person: "p", pinned: true }, "a1")
    )
  await settled()
  expect(reads("a")).toBe(2)
  expect(call).toHaveBeenLastCalledWith(
    "agents.tasks",
    { task: "a1" },
    { project: "a" }
  )
  expect(rows?.[0]?.task).toMatchObject({ pinned: 9 })
  // A Task that moved is put in place where `thread.stands` is said for
  // the reader, and read where it is said for another (#3425).
  const moved = (person: string) =>
    fact("thread.listed", { row: a1, moved_for: person }, "a1")
  following.get("a")!.onEvent(moved("p"))
  await settled()
  expect(reads("a")).toBe(2)
  following.get("a")!.onEvent(moved("q"))
  await settled()
  expect(reads("a")).toBe(3)
  // One deleted leaves, with no read.
  following.get("a")!.onEvent(fact("thread.deleted", { thread: "a1" }, "a1"))
  await settled()
  expect(ids(rows)).toEqual(["b1"])
  expect(reads("a")).toBe(3)
})

test("the machines' Tasks are one list, each row on its machine, as machines come and go", async () => {
  const arc = machine()
  const devbox = machine()
  devbox.lists.set("a", [task("d1", 25)])
  devbox.lists.set("b", [])
  const closed: string[] = []
  const engines = new Map(
    Object.entries({ first: arc, devbox }).map(([name, { engine }]) => [
      name,
      Object.assign(engine, { close: () => closed.push(name) }),
    ])
  )
  let shown = [{ name: "first", named: keyNamed("arc") }]
  const listeners = new Set<() => void>()
  let now: Listed | undefined
  const stop = followMachines(
    {
      get: () => shown,
      subscribe: (listener) => {
        listeners.add(listener)
        return () => listeners.delete(listener)
      },
      engine: (name) => engines.get(name)!,
    },
    (listed) => (now = listed)
  )
  // Before a list was read there are no rows, and the machine is there.
  expect(now).toMatchObject({ machines: [{ key: "first", name: "arc" }] })
  expect(now?.rows).toBeUndefined()
  expect(now?.complete).toBe(false)
  await settled()
  expect(now?.complete).toBe(true)
  expect(ids(now?.rows)).toEqual(["b1", "a1"])

  shown = [...shown, { name: "devbox", named: keyNamed("devbox") }]
  listeners.forEach((listener) => listener())
  expect(now?.complete).toBe(false)
  await settled()
  expect(now?.complete).toBe(true)
  expect(now?.rows?.map(({ machine, task }) => [machine, task.id])).toEqual([
    ["devbox", "d1"],
    ["first", "b1"],
    ["first", "a1"],
  ])
  expect(now?.machines.map(({ key, status }) => [key, status.state])).toEqual([
    ["first", "open"],
    ["devbox", "open"],
  ])
  expect(now?.machines[1]?.projects.map(({ name }) => name)).toContain(
    "Project a"
  )
  // A rename can take place without a change of Tasks. The labels
  // stay with their machines if the list then comes in another order.
  shown = shown.map((one) => ({ ...one, named: keyNamed("arc") }))
  listeners.forEach((listener) => listener())
  const labels = () => now?.machines.map(({ name }) => name)
  expect(labels()).toEqual(["arc (2)", "arc (1)"])
  shown.reverse()
  listeners.forEach((listener) => listener())
  expect(labels()).toEqual(["arc (1)", "arc (2)"])
  shown.reverse()
  listeners.forEach((listener) => listener())
  const before = now?.rows
  // A background machine changed its look and then went offline.
  // Its kept Task still has that look when the Person returns.
  devbox.paint("dark")
  await settled()
  devbox.say({ state: "away" })
  expect(now?.machines.map(({ look }) => look?.mode)).toEqual(["light", "dark"])
  expect(now?.rows).toBe(before)
  expect(now?.machines[1]?.status.state).toBe("away")
  devbox.say({
    state: "refused",
    refusal: { code: "revoked", message: "Removed." },
  })
  expect(ids(now?.rows)).toEqual(["b1", "a1"])
  expect(now?.machines[1]?.projects).toEqual([])
  expect(now?.machines[1]?.look).toBeUndefined()
  expect(now?.complete).toBe(false)

  // One gone from the hosts is followed no more, and its engine is the
  // hosts' to end.
  shown = [shown[0]!]
  listeners.forEach((listener) => listener())
  expect(ids(now?.rows)).toEqual(["b1", "a1"])
  expect(now?.complete).toBe(true)
  expect(devbox.stopped).toContain("watch")
  expect(devbox.stopped).toContain("look.changed")
  expect(closed).toEqual([])

  stop()
  expect(closed).toEqual(["first"])
})

test("when a host replaces its engine the old listener and rows go with it", async () => {
  const first = machine()
  const next = machine()
  next.lists.set("a", [task("other", 60)])
  next.lists.set("b", [])
  let current = Object.assign(first.engine, { close: vi.fn() })
  const started: Engine[] = []
  const stopped: Engine[] = []
  let take!: () => void
  let rows: Row[] | undefined
  const stop = followMachines(
    {
      get: () => [{ name: "first", named: keyNamed("arc") }],
      subscribe: (hear) => {
        take = hear
        return () => {}
      },
      engine: () => current,
    },
    (listed) => {
      rows = listed.rows
    },
    (_, engine) => {
      started.push(engine)
      return () => {
        stopped.push(engine)
      }
    }
  )
  await settled()
  expect(ids(rows)).toEqual(["b1", "a1"])
  current = Object.assign(next.engine, { close: vi.fn() })
  take()
  expect(rows).toBeUndefined()
  expect(stopped).toEqual([first.engine])
  await settled()
  expect(ids(rows)).toEqual(["other"])
  take()
  expect(started).toEqual([first.engine, next.engine])
  stop()
  expect(stopped).toEqual(started)
})
