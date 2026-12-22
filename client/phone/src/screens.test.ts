import type { ProjectId, Status } from "@banda/contract"
import type { ListedThread } from "@banda/contract/agents"
import { expect, test } from "vitest"

import { oneOf } from "@banda/contract/one"

import {
  boxOf,
  grouped,
  missing,
  onSwipe,
  projectOf,
  shows,
  routeTo,
  second,
  asListed,
  startsIn,
  taskOf,
  tabOf,
  waiting,
  waits,
} from "./screens"
import type { Row } from "./tasks"

const P = "p1" as ProjectId
const Q = "p2" as ProjectId
const M = "first"

const row = (
  id: string,
  over: Partial<ListedThread> = {},
  project = P
): Row => ({
  machine: M,
  project,
  in: "Office",
  task: {
    id,
    title: id,
    asking: [],
    archived: false,
    updated_at: 0,
    ...over,
  } as unknown as ListedThread,
})

const held = (row: Row) => ({
  machine: row.machine,
  project: row.project,
  task: row.task.id,
  row,
})

const calls = (what: string) =>
  ({ stands: { calls: what } }) as unknown as Partial<ListedThread>
const asks = calls("asking")

test("a Task waits for its Person when the engine says it calls them", () => {
  for (const what of ["asking", "failed", "woke", "done", "held"])
    expect(waits(row("a", calls(what)).task), what).toBe(true)
  expect(waits(row("a").task)).toBe(false)
  // A Question put off calls no one: the engine says Later, and no call.
  expect(
    waits(
      row("a", {
        asking: [{}],
        stands: { stand: "later" },
      } as unknown as Partial<ListedThread>).task
    )
  ).toBe(false)
  expect(
    waits(
      row("a", { stands: { stand: "working" } } as Partial<ListedThread>).task
    )
  ).toBe(false)
})

test("archiving the chosen Project does not move a draft to the only one left", () => {
  const site = { id: P, name: "Site" }
  const none = { id: Q, name: "No Project", none: true } as const
  const start = { machine: M, starts: P }
  expect(projectOf([site, none], start)).toEqual({ named: site, canPick: true })
  expect(projectOf([none], start)).toEqual({ named: undefined, canPick: true })
  expect(projectOf([none], { machine: M, starts: Q })).toEqual({
    named: none,
    canPick: false,
  })
  expect(projectOf([], start)).toEqual({ named: undefined, canPick: false })
})

test("the count beside back leaves the open Task out", () => {
  const rows = [row("a", asks), row("b"), row("c", calls("done"))]
  expect(waiting(rows, undefined)).toBe(2)
  expect(waiting(rows, rows[0])).toBe(1)
  expect(waiting(rows, rows[1])).toBe(2)
  expect(waiting([], undefined)).toBe(0)
})

test("the first swipe opens what waits then, and later updates keep that page", () => {
  const first = held(row("a"))
  const next = { ...held(row("a")), machine: "studio" }
  expect(onSwipe(undefined, undefined)).toBeUndefined()
  const chosen = onSwipe(undefined, next)
  expect(chosen).toEqual({ machine: "studio", project: P, task: "a" })
  expect(onSwipe(chosen, next)).toBe(chosen)
  expect(onSwipe(chosen, first)).not.toBe(chosen)
  const start = { machine: M, starts: Q }
  expect(onSwipe(start, start)).toBe(start)
})

test("the second screen holds the Task the Person chose, as the list has it now", () => {
  const rows = [row("a"), row("b", asks), row("c")]
  expect(second(rows, { machine: M, project: P, task: "c" })).toEqual(
    held(rows[2]!)
  )
  const same = row("c", {}, Q)
  expect(
    second([...rows, same], { machine: M, project: Q, task: "c" })
  ).toEqual(held(same))
  const renamed = [row("a"), row("c", { title: "Renamed" })]
  expect(second(renamed, { machine: M, project: P, task: "c" })).toEqual(
    held(renamed[1]!)
  )
})

test("with nothing chosen it holds the first Task that waits, else the latest", () => {
  const rows = [row("a"), row("b", asks), row("c", calls("failed"))]
  expect(second(rows, undefined)).toEqual(held(rows[1]!))
  const quiet = [row("a"), row("b")]
  expect(second(quiet, undefined)).toEqual(held(quiet[0]!))
  expect(second([], undefined)).toBeUndefined()
})

test("a Task the list has no more gives its place to the next by the rule", () => {
  const rows = [row("a"), row("b", asks)]
  expect(second(rows, { machine: M, project: P, task: "gone" })).toEqual(
    held(rows[1]!)
  )
})

test("a Task that started here holds its place until the list has it", () => {
  const rows = [row("a", asks)]
  const started = {
    machine: M,
    project: Q,
    task: "new",
    started: true,
  } as const
  expect(second(rows, started)).toEqual({ machine: M, project: Q, task: "new" })
  const listed = [row("new", {}, Q), ...rows]
  expect(second(listed, started)).toEqual(held(listed[0]!))
  // Once listed it is a Task as any other: gone later, it gives its place.
  expect(asListed(started, second(rows, started))).toBe(started)
  const plain = asListed(started, second(listed, started))
  expect(plain).toEqual({ machine: M, project: Q, task: "new" })
  expect(second(rows, plain)).toEqual(held(rows[0]!))
})

test("a Task being started stays on the second screen whatever the list says", () => {
  expect(second([row("a", asks)], { machine: M, starts: Q })).toEqual({
    machine: M,
    starts: Q,
  })
  expect(second([], { machine: M, starts: Q })).toEqual({
    machine: M,
    starts: Q,
  })
})

test("a new Task starts on the machine and in the Project of the Task beside it, else the first", () => {
  const projects = [
    { id: P, name: "Office" },
    { id: Q, name: "site" },
  ]
  const status = { state: "open" } as Status
  const one = [{ key: M, projects, status }]
  const at = (starts: ProjectId, machine = M) => ({ machine, starts })
  expect(startsIn(one, held(row("a", {}, Q)))).toEqual(at(Q))
  expect(startsIn(one, held(row("a", {}, "gone" as ProjectId)))).toEqual(at(P))
  expect(startsIn(one, undefined)).toEqual(at(P))
  // Pressing New again keeps the Project the Person named for it.
  expect(startsIn(one, { machine: M, starts: Q })).toEqual(at(Q))
  expect(boxOf({ machine: M, starts: P })).toBe(
    boxOf({ machine: M, starts: Q })
  )
  expect(boxOf(held(row("a")))).toBe("a")
  expect(startsIn([], undefined)).toBeUndefined()
  // Of several machines, the one of the Task beside it; a Project of
  // another machine's is none of it, and one whose Projects were not
  // read yet starts nothing.
  const R = "p3" as ProjectId
  const two = [
    ...one,
    { key: "devbox", status, projects: [{ id: R, name: "infra" }] },
  ]
  expect(
    startsIn(two, { ...held(row("a", {}, R)), machine: "devbox" })
  ).toEqual(at(R, "devbox"))
  expect(startsIn(two, undefined)).toEqual(at(P))
  const offline = { ...one[0]!, status: { state: "lost" } as Status }
  expect(startsIn([offline], undefined)).toBeUndefined()
  // Back, then New must not address an open draft to another Project
  // after its own is archived, nor to a machine that happens to be up.
  const draft = at(Q)
  const archived = { ...one[0]!, projects: [projects[0]!] }
  expect(startsIn([archived], draft)).toEqual(draft)
  expect(startsIn([offline, two[1]!], draft)).toEqual(draft)
  expect(startsIn([offline], draft)).toBeUndefined()
  // Choosing the other machine explicitly still moves the draft.
  expect(startsIn([two[1]!], draft)).toEqual(at(R, "devbox"))
  expect(startsIn([offline, two[1]!], held(row("a")))).toEqual(at(R, "devbox"))
  expect(
    startsIn([{ key: M, status, projects: [] }, two[1]!], held(row("a", {}, Q)))
  ).toEqual(at(R, "devbox"))
})

test("New never gives an orphaned draft to another admission, even with the same Project ID", () => {
  const projects = [{ id: P, name: "Site" }]
  const admitted = {
    key: "arc.old",
    status: { state: "open" } as Status,
    projects,
  }
  const other = { ...admitted, key: "arc.new" }
  const old = { machine: admitted.key, starts: P }
  const refused: Status = {
    state: "refused",
    refusal: { code: "revoked", message: "Removed" },
  }
  for (const seen of [[other], [{ ...admitted, status: refused }, other]]) {
    const chosen = missing(seen, old) ? undefined : old
    const reopened = startsIn(seen, second([], chosen), true)
    expect(reopened).toEqual({ machine: other.key, starts: P, choose: true })
    expect(projectOf(projects, reopened)).toEqual({
      named: undefined,
      canPick: true,
    })
    expect(startsIn(seen, reopened, true)).toEqual(reopened)
  }
  // Only an explicit choice addresses those words. A fresh, empty box
  // still gets a default, and Back alone retains a live choice.
  const selected = { machine: other.key, starts: P }
  expect(projectOf(projects, selected).named).toEqual(projects[0])
  expect(startsIn([other], undefined, false)).toEqual(selected)
  expect(startsIn([admitted], old, true)).toEqual(old)
  expect(startsIn([other], held(row("b")), true)?.choose).toBe(true)
})

test("losing the link keeps a Task in view, losing its machine returns to the list", () => {
  const chose = held(row("one"))
  const other = { key: "other", status: { state: "open" } as Status }
  expect(missing([other], chose)).toBe(true)
  expect(missing([other], undefined)).toBe(false)
  expect(missing([other, { key: M, status: { state: "away" } }], chose)).toBe(
    false
  )
  const status: Status = {
    state: "refused",
    refusal: { code: "revoked", message: "Removed" },
  }
  expect(missing([other, { key: M, status }], chose)).toBe(true)
  expect(missing([other, { key: M, status }], { machine: M, starts: P })).toBe(
    true
  )
})

test("a Task chosen is the one on its machine", () => {
  const rows = [row("a", asks), { ...row("a", asks), machine: "devbox" }]
  const chose = { machine: "devbox", project: P, task: "a" }
  expect(second(rows, chose)).toEqual(held(rows[1]!))
  expect(waiting(rows, rows[1])).toBe(1)
  const first = held(rows[0]!)
  const other = held(rows[1]!)
  expect(boxOf(first)).not.toBe(boxOf(other))
  expect(routeTo(first)).toBe(routeTo(other))
  // Only local draft names contain the machine. Both engines read raw IDs.
  expect(boxOf(first, "s")).toBe("s")
  expect(boxOf(other, "s")).toBe("devbox:s")
  expect(boxOf(other, "s")).not.toBe(boxOf(other))
  expect(routeTo(other, "s")).toBe(routeTo(first, "s"))
  expect(boxOf({ machine: M, starts: P })).toBe(
    boxOf({ machine: "devbox", starts: Q })
  )
})

test("the page's route names a Task's Thread, or one not started, and the place writes", () => {
  expect(oneOf(`#${routeTo(held(row("t 1")))}`)).toEqual({
    project: P,
    kind: "agents.task",
    shows: "t 1",
    writes: true,
  })
  expect(oneOf(`#${routeTo({ machine: M, starts: Q })}`)).toEqual({
    project: Q,
    kind: "agents.task",
    shows: "new",
    writes: true,
  })
})

test("only a Task's Pane is the Task a Thread started as", () => {
  expect(taskOf({ kind: "agents.task", args: { thread: "t1" } })).toBe("t1")
  expect(taskOf({ kind: "agents.task", args: {} })).toBeUndefined()
  expect(taskOf({ kind: "agents.task", args: { thread: 1 } })).toBeUndefined()
  expect(taskOf({ kind: "files.file", args: { thread: "t1" } })).toBeUndefined()
})

test("the list lies in three groups: the Person's turn, open, and at work", () => {
  const working = { stands: { stand: "working" } } as Partial<ListedThread>
  const rows = [
    row("w", working),
    row("o1"),
    row("a", asks),
    row("d", calls("done")),
    row("o2", { stands: { stand: "later" } } as Partial<ListedThread>),
  ]
  expect(
    grouped(rows).map(({ group, data }) => [
      group,
      data.map(({ task }) => task.id),
    ])
  ).toEqual([
    ["turn", ["a", "d"]],
    ["open", ["o1", "o2"]],
    ["working", ["w"]],
  ])
  // A group of none is left out.
  expect(grouped([row("o1")]).map(({ group }) => group)).toEqual(["open"])
})

test("a Task's Mark shows what calls first, then where it stands", () => {
  const of = (stands: object) =>
    shows(row("a", { stands } as Partial<ListedThread>).task)
  expect(of({ stand: "turn", calls: "asking" })).toBe("asks")
  expect(of({ stand: "turn", calls: "held" })).toBe("asks")
  for (const call of ["failed", "done", "woke"])
    expect(of({ stand: "working", calls: call })).toBe(call)
  for (const stand of ["working", "later", "waits_on"])
    expect(of({ stand })).toBe(stand)
  expect(of({ stand: "turn" })).toBe("open")
  expect(shows(row("a").task)).toBe("open")
})

test("the side chat of this Task has its own box and Back returns to this Task alone", () => {
  const task = held(row("t"))
  const route = routeTo(task)
  const opens = {
    says: "opens" as const,
    route: "#" + route,
    project: P,
    pane: { kind: "agents.side", args: { thread: "s" } },
  }
  expect(tabOf(route, opens)).toBe("s")
  expect(tabOf(route, { ...opens, project: Q })).toBeUndefined()
  expect(tabOf(routeTo(held(row("other"))), opens)).toBeUndefined()
  const side = routeTo(task, "s")
  expect(boxOf(task)).toBe("t")
  expect(boxOf(task, "s")).toBe("s")
  expect(oneOf("#" + side)).toEqual({
    project: P,
    kind: "agents.task",
    shows: "t",
    writes: true,
    tab: { kind: "agents.side", shows: "s" },
  })
  const back = {
    ...opens,
    route: "#" + side,
    pane: { kind: "agents.task", args: { thread: "t" } },
  }
  expect(tabOf(side, back)).toBeNull()
  expect(
    tabOf(side, {
      ...back,
      pane: { kind: "agents.task", args: { thread: "another" } },
    })
  ).toBeUndefined()
  expect(tabOf(side, { ...opens, route: "#" + side })).toBeUndefined()
  for (const id of ["", "t", "new", "s/s"])
    expect(
      tabOf(route, {
        ...opens,
        pane: { kind: "agents.side", args: { thread: id } },
      })
    ).toBeUndefined()
  const newTask = { machine: M, starts: P }
  expect(routeTo(newTask, "s")).toBe(routeTo(newTask))
  expect(boxOf(newTask, "s")).toBe(boxOf(newTask))
})

test("returning from the list keeps the Task and rejects a late tab from the last visit", () => {
  const task = held(row("t"))
  const before = routeTo(task)
  const now = routeTo(task, undefined, 1)
  const opened = {
    says: "opens" as const,
    route: "#" + before,
    project: P,
    pane: { kind: "agents.side", args: { thread: "s" } },
  }
  expect(tabOf(now, opened)).toBeUndefined()
  expect(tabOf(now, { ...opened, route: "#" + now })).toBe("s")
  expect(oneOf("#" + now)).toEqual(oneOf("#" + before))
  const side = routeTo(task, "s", 1)
  expect(oneOf("#" + side)).toEqual(oneOf("#" + routeTo(task, "s")))
  const newTask = { machine: M, starts: P }
  expect(routeTo(newTask, undefined, 1)).toBe(routeTo(newTask))
})
