import { beforeEach, expect, test, vi } from "vitest"
import { type Engine, Lost, type ProjectId, Refused } from "@banda/contract"
import { type Here, Unreachable } from "@banda/core/react"
import {
  cleanTitle,
  namingNow,
  startNaming,
  stopNaming,
} from "@banda/ui/lib/naming"
import type { Args, WindowApi } from "@banda/ui/module"
import type { Listed, Lists, PaneState } from "@banda/ui/pane"

const said = vi.hoisted(() => ({
  toasts: [] as { words: string; undo?: () => void }[],
  errors: [] as string[],
}))
const copied = vi.hoisted(() => ({ texts: [] as string[] }))
vi.mock("@banda/ui/lib/clipboard", () => ({
  copyText: (text: string) => {
    copied.texts.push(text)
    return Promise.resolve()
  },
}))
vi.mock("@banda/ui/components/sonner", () => ({
  toast: Object.assign(
    (words: string, more?: { action?: { onClick: () => void } }) =>
      said.toasts.push({ words, undo: more?.action?.onClick }),
    { error: (words: string) => said.errors.push(words) }
  ),
}))
const { makeArc, threadItems, suggestTitle } = await import("./items")
const { sendingTo } = await import("./sent")

const S1 = "s1" as ProjectId

const listed = (more: Partial<Listed> = {}): Listed => ({
  id: "t1",
  title: "посмотри шапку pane",
  mark: "rest",
  changed: 1,
  pane: { kind: "agents.task", args: {} },
  ...more,
})

/**
 * A Window whose lists hold `item` in Project s1, in focus, and whose
 * engines answer as an engine does: `agents.rename` names it,
 * `agents.suggest_title` suggests `title`, `agents.fork` makes t2, and
 * `agents.task` reads `view`. What each engine was asked, by its host,
 * it keeps, and what the Window was asked to run.
 */
function fake(
  item: Listed,
  title: string | Error | Promise<string> = "",
  view?: unknown
) {
  const named: (string | null)[] = []
  const asked: { host: string | undefined; name: string }[] = []
  const sent: [string, unknown][] = []
  const ran: [string, Args | undefined][] = []
  const tops: [string | null, Args | undefined][] = []
  const opened: unknown[][] = []
  const command = (host: string | undefined) => {
    return (name: string, args: { title?: string }) => {
      asked.push({ host, name })
      sent.push([name, args])
      if (name === "agents.rename") {
        named.push(args.title ?? null)
        return Promise.resolve()
      }
      if (name === "agents.fork")
        return Promise.resolve({ thread: "t2", title: "fork" })
      if (name === "agents.side_chat")
        return Promise.resolve({ thread: "t3", title: "Side chat" })
      return title instanceof Error
        ? Promise.reject(title)
        : Promise.resolve(title)
    }
  }
  // One engine for each host, as the Window keeps them.
  const engines = new Map<string | undefined, Engine>()
  const engineOf = (host: string | undefined) => {
    const kept = engines.get(host)
    if (kept) return kept
    const asks = command(host)
    const engine = {
      status: { state: "open" },
      watch: () => () => undefined,
      command: asks,
      call: () => Promise.resolve(view),
      // As the engine sends a command `once`: refused at once while it is
      // not open, and never sent.
      commandAt: (
        name: string,
        args: { title?: string },
        _project?: ProjectId,
        _command?: string,
        options?: { once?: boolean }
      ) =>
        options?.once && engine.status.state !== "open"
          ? Promise.reject(new Lost())
          : asks(name, args).then((answer) => ({ answer, at: 3 })),
    } as unknown as Engine
    engines.set(host, engine)
    return engine
  }
  const lists: Lists = { [S1]: [item] }
  const here = {
    pane: { id: "e1", project: S1, subject: item.id },
  } as Here
  const window = {
    here: { get: () => here, subscribe: () => () => undefined },
    items: { get: () => lists, subscribe: () => () => undefined },
    sessionOf: (_project: ProjectId, pane?: PaneState) =>
      engineOf(
        typeof pane?.args.host === "string" ? pane.args.host : undefined
      ),
    run: (action: string, args?: Args) => void ran.push([action, args]),
    // This machine has s1 and s2, and arc has a1.
    machines: () => [
      { state: "live", projects: [{ id: S1 }, { id: "s2" }] },
      { host: "arc", state: "live", projects: [{ id: "a1" }] },
    ],
    top: (part: string | null, args?: Args) => void tops.push([part, args]),
    open: (...how: unknown[]) => void opened.push(how),
  } as unknown as WindowApi
  return { window, named, asked, sent, ran, tops, opened, here, engineOf }
}

const action = (id: string) => {
  const found = threadItems.find((one) => one.id === id)
  if (!found) throw new Error(`no ${id}`)
  return found
}

const AT = { now: 0, archived: false }

beforeEach(() => {
  said.toasts = []
  said.errors = []
  copied.texts = []
  stopNaming()
})

test("a field's title is one line, its ends trimmed; an empty one gives back the first message's", () => {
  expect(cleanTitle("  Fix \n the   list ")).toBe("Fix the list")
  const { window, named } = fake(listed())
  const rename = action("task.rename")
  const at = { project: "s1", item: "t1" }
  rename.run(window, { ...at, title: " " })
  rename.run(window, { ...at, title: "Fix  the list" })
  // The title it has already is kept: the engine is told so (#3896).
  rename.run(window, { ...at, title: "посмотри шапку pane " })
  expect(named).toEqual([null, "Fix the list", "посмотри шапку pane"])
})

test("Rename with no title opens the field where it was asked; by its key, in the header", () => {
  const { window } = fake(listed())
  action("task.rename").run(window, {
    project: "s1",
    item: "t1",
    from: "row",
  })
  expect(namingNow(S1, "t1")?.where).toBe("row")
  stopNaming()
  action("task.rename").run(window)
  expect(namingNow(S1, "t1")?.where).toBe("head")
  stopNaming()
  // One its Person only reads opens none (#4286).
  const reads = fake({ ...listed(), manages: false })
  action("task.rename").run(reads.window)
  expect(namingNow(S1, "t1")).toBeNull()
})

test("Suggest renames in one press, and Undo gives back the title before", async () => {
  const { window, named } = fake(listed(), "Переименование треда")
  await suggestTitle(window, { project: S1, listed: listed() })
  expect(named).toEqual(["Переименование треда"])
  expect(said.toasts.map((toast) => toast.words)).toEqual([
    "Renamed to Переименование треда",
  ])
  said.toasts[0].undo?.()
  expect(named).toEqual(["Переименование треда", "посмотри шапку pane"])
})

test("Undo after a rename by hand gives back the Person's title", async () => {
  const item = listed({ title: "Flaky test", was: "fix flaky motion" })
  const { window, named } = fake(item, "Flaky motion.spec")
  await suggestTitle(window, { project: S1, listed: item })
  said.toasts[0].undo?.()
  expect(named).toEqual(["Flaky motion.spec", "Flaky test"])
})

test("a suggestion the title already says renames nothing", async () => {
  const item = listed({ title: "Flaky test" })
  const { window, named } = fake(item, "Flaky test")
  await suggestTitle(window, { project: S1, listed: item })
  expect(named).toEqual([])
  expect(said.toasts.map((toast) => toast.words)).toEqual([
    "The title already says it",
  ])
})

test("a suggestion refused says why", async () => {
  const { window } = fake(listed(), new Error("no model"))
  await suggestTitle(window, { project: S1, listed: listed() })
  expect(said.errors).toEqual(["Something went wrong. Try again."])
})

test("Shift+F2 with the field open puts the model's title in it, and renames nothing", async () => {
  const { window, named } = fake(listed(), "From the model")
  startNaming(S1, "t1", "head")
  action("task.suggest-title").run(window)
  expect(namingNow(S1, "t1")?.asking).toBe(true)
  await vi.waitFor(() =>
    expect(namingNow(S1, "t1")?.offered).toEqual({
      title: "From the model",
      n: 1,
    })
  )
  expect(namingNow(S1, "t1")?.asking).toBe(false)
  expect(named).toEqual([])
})

test("another host's Thread is suggested a title and renamed on its own engine", async () => {
  const item = listed({
    pane: { kind: "agents.task", args: { host: "arc" } },
  })
  const { window, asked } = fake(item, "There")
  action("task.suggest-title").run(window, { project: "s1", item: "t1" })
  await vi.waitFor(() => expect(asked).toHaveLength(2))
  expect(asked).toEqual([
    { host: "arc", name: "agents.suggest_title" },
    { host: "arc", name: "agents.rename" },
  ])
})

test("by its key, another host's Thread is suggested a title on its own engine, as from its header's menu: keys share the router (ADR 0106, law 3)", async () => {
  const item = listed({
    pane: { kind: "agents.task", args: { host: "arc" } },
  })
  const { window, asked, here } = fake(item, "There")
  ;(here.pane as { host?: string }).host = "arc"
  action("task.suggest-title").run(window)
  await vi.waitFor(() => expect(asked).toHaveLength(2))
  expect(asked).toEqual([
    { host: "arc", name: "agents.suggest_title" },
    { host: "arc", name: "agents.rename" },
  ])
})

test("Previous title gives back the one before; a Thread never renamed has no row", () => {
  const item = listed({ title: "Now", was: "Before" })
  const { window, named } = fake(item)
  const previous = action("agents.previous-title")
  expect(previous.row(listed(), AT)).toBeNull()
  expect(previous.row(item, AT)?.title).toBe("Previous title")
  previous.run(window, { project: "s1", item: "t1" })
  expect(named).toEqual(["Before"])
})

test("Mark as unread works both ways, on the Thread's host, and only on a Thread with a finished turn", () => {
  const mark = action("task.unread")
  const at = { project: "s1", item: "t1" }
  const sent = [true, false, undefined].flatMap((seen) => {
    const one = fake(listed({ seen }))
    mark.run(one.window, at)
    return one.sent
  })
  expect(sent).toEqual([
    ["agents.unread", { thread: "t1" }],
    // Read: the latest turn that ended, as the host knows it.
    ["agents.read", { thread: "t1" }],
  ])
  expect(mark.row(listed({ seen: true }), AT)?.title).toBe("Mark as unread")
  expect(mark.row(listed({ seen: false }), AT)?.title).toBe("Mark as read")
  expect(mark.row(listed(), AT)).toBeNull()

  // Another host's Thread is marked on its engine, never on this one's.
  const arc = fake(
    listed({
      seen: true,
      pane: { kind: "agents.task", args: { host: "arc" } },
    })
  )
  mark.run(arc.window, at)
  expect(arc.asked).toEqual([{ host: "arc", name: "agents.unread" }])
  expect(sendingTo(arc.engineOf("arc")).t1?.seen?.to).toBeNull()
  expect(sendingTo(arc.engineOf(undefined))).toEqual({})
})

test("Make a Project is a row of a Thread in No Project alone, and the Window's dialog does it", () => {
  const make = action("agents.make-project")
  const scratch = { id: S1, scratch: true } as never
  expect(make.row(listed(), AT)).toBeNull()
  expect(make.row(listed(), { ...AT, project: scratch })?.title).toBe(
    "Make a Project from it…"
  )
  const { window, ran } = fake(listed())
  make.run(window, { project: "s1", item: "t1" })
  expect(ran).toEqual([["project.make", { project: "s1" }]])
})

test("a Task becomes an Arc that hears the Project named, or every one, and goes back; without saying which, nothing (#3842)", async () => {
  const { window, sent } = fake(listed())
  const at = { project: "s1", task: "t1" }
  makeArc.run(window, { ...at, arc: true, hears: "s2" })
  makeArc.run(window, { ...at, arc: true })
  makeArc.run(window, { ...at, arc: false })
  makeArc.run(window, at)
  expect(sent).toEqual([
    ["agents.make_arc", { task: "t1", arc: true, hears: ["s2"] }],
    ["agents.make_arc", { task: "t1", arc: true }],
    ["agents.make_arc", { task: "t1", arc: false }],
  ])
  await vi.waitFor(() => expect(said.toasts).toHaveLength(2))
  // What its engine refuses, a toast says.
  const no = fake(listed(), new Error("not here"))
  makeArc.run(no.window, { ...at, arc: true })
  await vi.waitFor(() => expect(said.errors).toHaveLength(1))
})

test("Threads acts on its own Items alone", () => {
  const item = listed({ pane: { kind: "files.file", args: {} } })
  const { window, named } = fake(item)
  action("task.rename").run(window, {
    project: "s1",
    item: "t1",
    title: "x",
  })
  expect(named).toEqual([])
})

test("Later with a time puts it off at once, puts the Thread away, and Undo wakes it", async () => {
  const { window, sent, ran } = fake(listed({ mark: "working" }))
  const at = { project: "s1", item: "t1" }
  action("task.later").run(window, { ...at, until: 5_000, resume: true })
  await vi.waitFor(() => expect(said.toasts).toHaveLength(1))
  expect(sent).toEqual([
    ["agents.later", { thread: "t1", until: 5_000, resume: true }],
  ])
  expect(ran).toEqual([["pane.put-away", at]])
  expect(said.toasts[0].words).toMatch(/^Later, until /)
  said.toasts[0].undo?.()
  expect(sent.at(-1)).toEqual(["agents.wake", { thread: "t1" }])
})

test("Undo of a scheduled retry names only that failed turn, even when an older host refuses the field (#5101)", async () => {
  const { window, sent, ran } = fake(
    listed({ archived: "closed" }),
    new Refused({
      code: "invalid",
      unknown: "resume_turn",
      message: "Update Banda on devbox.",
    })
  )
  action("task.later").run(window, {
    project: "s1",
    item: "t1",
    until: 5000,
    restore: true,
    resumeTurn: "u1",
  })
  await vi.waitFor(() => expect(said.errors).toHaveLength(1))
  expect(sent).toEqual([
    ["agents.later", { thread: "t1", until: 5000, resume_turn: "u1" }],
  ])
  expect(ran).toEqual([])
  expect(said.toasts).toEqual([])
})

test("restoring Later on Undo keeps the card open even after the host replies (#3425)", async () => {
  let finish!: (answer: string) => void
  const reply = new Promise<string>((resolve) => {
    finish = resolve
  })
  const { window, sent, ran } = fake(listed({ archived: "closed" }), reply)
  const at = { project: "s1", item: "t1" }
  action("task.later").run(window, { ...at, someday: true, restore: true })
  expect(sent).toEqual([["agents.later", { thread: "t1", someday: true }]])
  window.run("pane.pick", at)
  finish("ok")
  await reply
  expect(ran).toEqual([["pane.pick", at]])
  expect(said.toasts).toEqual([])
})

test("Later till its turn ends sends no time", async () => {
  const { window, sent } = fake(listed({ mark: "working" }))
  action("task.later").run(window, { project: "s1", item: "t1", done: true })
  await vi.waitFor(() =>
    expect(said.toasts.map((toast) => toast.words)).toEqual([
      "Later, until it's done",
    ])
  )
  expect(sent).toEqual([["agents.later", { thread: "t1" }]])
})

test("Later Someday sends no time but Someday, and its toast says so (ADR 0098, decision 12)", async () => {
  const { window, sent, ran } = fake(listed({ mark: "asking" }))
  const at = { project: "s1", item: "t1" }
  action("task.later").run(window, { ...at, someday: true })
  await vi.waitFor(() =>
    expect(said.toasts.map((toast) => toast.words)).toEqual(["Later, someday"])
  )
  expect(sent).toEqual([["agents.later", { thread: "t1", someday: true }]])
  expect(ran).toEqual([["pane.put-away", at]])
})

test("Later asked for no time opens the Window's picker, for the Thread named or the one in focus", () => {
  const { window, sent, ran } = fake(listed())
  action("task.later").run(window)
  action("task.later").run(window, { project: "s1", item: "t1" })
  expect(sent).toEqual([])
  expect(ran).toEqual([
    ["sidebar.later-picker", { project: "s1", item: "t1" }],
    ["sidebar.later-picker", { project: "s1", item: "t1" }],
  ])
})

test("a closed Task offers no Later picker or side chat, but Undo can restore a Later (#3425)", () => {
  const item = listed({ archived: "closed" })
  const { window, sent, ran } = fake(item)
  const later = action("task.later")
  expect(later.row(item, AT)).toBeNull()
  later.run(window)
  action("agents.side.open").run(window)
  expect(ran).toEqual([])
  expect(sent).toEqual([])
  later.run(window, { someday: true })
  expect(sent).toEqual([["agents.later", { thread: "t1", someday: true }]])
})

test("Wake now wakes it; what the engine refuses, a toast says", async () => {
  const { window, sent } = fake(listed())
  action("task.wake").run(window, { project: "s1", item: "t1" })
  expect(sent).toEqual([["agents.wake", { thread: "t1" }]])
  // An engine that refuses all but a rename.
  const refused = fake(listed(), new Error("no"))
  action("task.wake").run(refused.window, { project: "s1", item: "t1" })
  await vi.waitFor(() => expect(said.errors).toHaveLength(1))
})

test("Stop waiting is there only while the Task waits, and stops it on its engine; a refusal is a toast (#3323)", async () => {
  const stop = action("agents.task.stop-waiting")
  const waiting = listed({ waitsOn: [{ label: "#7", since: 0 }] })
  expect(stop.row(waiting, AT)?.title).toBe("Stop waiting")
  expect(stop.row(listed(), AT)).toBeNull()
  expect(stop.row(listed({ waitsOn: [] }), AT)).toBeNull()
  const { window, sent } = fake(waiting)
  stop.run(window, { project: "s1", item: "t1" })
  expect(sent).toEqual([["agents.stop_waiting", { thread: "t1" }]])
  const refused = fake(waiting, new Error("This Task waits on nothing."))
  stop.run(refused.window, { project: "s1", item: "t1" })
  await vi.waitFor(() => expect(said.errors).toHaveLength(1))
})

test("another host's Thread is put off and woken on its own engine", async () => {
  const item = listed({
    pane: { kind: "agents.task", args: { host: "arc" } },
  })
  const { window, asked } = fake(item)
  action("task.later").run(window, { project: "s1", item: "t1", until: 9 })
  action("task.wake").run(window, { project: "s1", item: "t1" })
  await vi.waitFor(() => expect(said.toasts).toHaveLength(1))
  expect(asked).toEqual([
    { host: "arc", name: "agents.later" },
    { host: "arc", name: "agents.wake" },
  ])
})

test("Later… is on while the Thread asks too, and Wake now takes its place while it sleeps", () => {
  const later = action("task.later")
  const wake = action("task.wake")
  const sleeping = listed({ later: { at: 0, until: 100 } })
  expect(later.row(listed(), AT)).toMatchObject({ title: "Later…" })
  expect(later.row(listed(), AT)?.off).toBeUndefined()
  // Its Person may put off a question: it waits (ADR 0098, decision 11).
  expect(later.row(listed({ mark: "asking" }), AT)?.off).toBeUndefined()
  expect(later.row(sleeping, AT)).toBeNull()
  expect(wake.row(sleeping, AT)?.title).toBe("Wake now")
  expect(wake.row(sleeping, { ...AT, now: 100 })).toBeNull()
  expect(wake.row(listed(), AT)).toBeNull()
})

/**
 * A Window as `fake` makes it, whose engine holds each command until the
 * test answers it or refuses it, as a far host's answer comes late.
 */
function held(item: Listed) {
  const one = fake(item)
  const waiting: { answer: () => void; refuse: (error: Error) => void }[] = []
  const engine = one.engineOf(undefined)
  Object.assign(engine, {
    commandAt: (name: string, args: unknown) => {
      one.sent.push([name, args])
      return new Promise((resolve, reject) =>
        waiting.push({
          answer: () => resolve({ answer: null, at: 3 }),
          refuse: reject,
        })
      )
    },
  })
  /** Whatever the answers start, as their `then`s run. */
  const heard = () => new Promise((resolve) => setTimeout(resolve))
  return { ...one, engine, waiting, heard }
}

test("Archive goes to the Thread's host with what the sidebar list asks, and puts the Thread away at once", async () => {
  const archive = action("agents.archive-task")
  expect(archive.row(listed(), AT)).toBeNull()
  const at = { project: "s1", item: "t1" }
  const { window, sent, ran } = fake(listed())
  archive.run(window, { ...at, archived: true })
  expect(sent).toEqual([["agents.archive", { thread: "t1" }]])
  expect(ran).toEqual([["pane.put-away", { ...at, group: true }]])
  archive.run(window, { ...at, archived: false })
  expect(sent.at(-1)).toEqual(["agents.unarchive", { thread: "t1" }])
  // Asked for neither, it does nothing.
  archive.run(window, at)
  expect(sent).toHaveLength(2)
  await Promise.resolve()
  expect(ran).toHaveLength(1)
})

test("Pin goes to the Thread's host with what the card's menu asks, draws no row, and puts nothing away (#3205)", async () => {
  const pin = action("agents.pin-task")
  expect(pin.row(listed(), AT)).toBeNull()
  const at = { project: "s1", item: "t1" }
  const { window, sent, ran } = fake(listed())
  pin.run(window, { ...at, pinned: true })
  expect(sent).toEqual([["agents.pin", { thread: "t1", pinned: true }]])
  pin.run(window, { ...at, pinned: false })
  expect(sent.at(-1)).toEqual(["agents.pin", { thread: "t1", pinned: false }])
  // Asked for neither, it does nothing.
  pin.run(window, at)
  expect(sent).toHaveLength(2)
  await Promise.resolve()
  expect(ran).toEqual([])
})

test("Archive puts the Thread away on the press, and its answer, however late, closes nothing (#974)", async () => {
  const archive = action("agents.archive-task")
  const at = { project: "s1", item: "t1" }

  // Brought back before the host answered: its Panes, opened again, stay.
  const back = held(listed())
  archive.run(back.window, { ...at, archived: true })
  expect(back.ran).toEqual([["pane.put-away", { ...at, group: true }]])
  archive.run(back.window, { ...at, archived: false })
  back.waiting[0]!.answer()
  back.waiting[1]!.answer()
  await back.heard()
  expect(back.ran).toEqual([["pane.put-away", { ...at, group: true }]])

  // Opened from Archive before the host answered: its answer puts
  // nothing away, so that Pane stays.
  const opened = held(listed())
  archive.run(opened.window, { ...at, archived: true })
  expect(opened.ran).toEqual([["pane.put-away", { ...at, group: true }]])
  opened.waiting[0]!.answer()
  await opened.heard()
  expect(opened.ran).toEqual([["pane.put-away", { ...at, group: true }]])
  expect(said.errors).toEqual([])
})

test("an archive its host refuses, or whose host goes, comes back in the list with a toast; its Panes stay closed", async () => {
  const at = { project: "s1", item: "t1" }
  for (const error of [new Error("at work"), new Lost()]) {
    said.errors = []
    const { window, ran, engine, waiting, heard } = held(listed())
    action("agents.archive-task").run(window, { ...at, archived: true })
    expect(sendingTo(engine).t1?.archived?.to.archived).toBe(true)
    expect(ran).toEqual([["pane.put-away", { ...at, group: true }]])
    waiting[0]!.refuse(error)
    await vi.waitFor(() => expect(said.errors).toHaveLength(1))
    await heard()
    // Shown as its host lists it again, and nothing opens its Panes.
    expect(sendingTo(engine)).toEqual({})
    expect(ran).toEqual([["pane.put-away", { ...at, group: true }]])
  }
})

test("an archive whose host is away is not sent, and keeps the Thread's Panes, with a toast", async () => {
  const { window, sent, ran, engineOf } = fake(listed())
  Object.assign(engineOf(undefined), { status: { state: "lost" } })
  action("agents.archive-task").run(window, {
    project: "s1",
    item: "t1",
    archived: true,
  })
  await vi.waitFor(() => expect(said.errors).toHaveLength(1))
  expect(sent).toEqual([])
  expect(ran).toEqual([])
})

test("Delete goes to the Thread's host for the Thread it names, and puts it away once the host took it", async () => {
  const remove = action("agents.delete-task")
  expect(remove.row(listed(), AT)).toBeNull()
  const at = { project: "s1", item: "t1" }
  const { window, sent, ran } = fake(listed())
  // Never the one in focus: a delete is never a guess.
  remove.run(window)
  remove.run(window, { project: "s1" })
  expect(sent).toEqual([])
  remove.run(window, at)
  expect(sent).toEqual([["agents.delete", { thread: "t1" }]])
  expect(ran).toEqual([])
  await vi.waitFor(() =>
    expect(ran).toEqual([["pane.put-away", { ...at, group: true }]])
  )
  expect(said.errors).toEqual([])
})

test("Move asks the Thread's host to move it whole, and puts its Panes here away once it moved", async () => {
  const move = action("agents.move-task")
  expect(move.row(listed(), AT)?.title).toBe("Move to Project…")
  expect(move.row(listed({ archived: true }), AT)).toBeNull()
  // Its dialog takes the focus once the menu closed.
  expect(move.later).toBe(true)
  const at = { project: "s1", item: "t1" }
  const { window, sent, ran, tops } = fake(listed())
  // Asked for the Project it is in, it does nothing.
  move.run(window, { ...at, to: "s1" })
  expect([sent, tops]).toEqual([[], []])
  move.run(window, { ...at, to: "s2" })
  expect(sent).toEqual([["agents.move_task", { thread: "t1", project: "s2" }]])
  await vi.waitFor(() => expect(ran).toEqual([["pane.put-away", at]]))
  expect(said.errors).toEqual([])
  expect(tops).toEqual([])
})

test("Move with no Project, or one on another machine, opens Move Thread, and sends nothing yet", () => {
  const move = action("agents.move-task")
  const at = { project: "s1", item: "t1" }
  const { window, sent, tops } = fake(listed())
  move.run(window, at)
  // arc's Project: the dialog says first what goes and what stays.
  move.run(window, { ...at, to: "a1" })
  // One no machine the Window reaches has is not this machine's either.
  move.run(window, { ...at, to: "gone" })
  expect(tops).toEqual([
    ["agents.move", at],
    ["agents.move", { ...at, to: "a1" }],
    ["agents.move", { ...at, to: "gone" }],
  ])
  expect(sent).toEqual([])

  // arc's Thread moves at once to another Project of arc's.
  const theirs = listed({
    host: "arc",
    pane: { kind: "agents.task", args: { host: "arc" } },
  })
  const arc = fake(theirs)
  move.run(arc.window, { ...at, to: "a1" })
  expect(arc.asked).toEqual([{ host: "arc", name: "agents.move_task" }])
  expect(arc.tops).toEqual([])

  // An Arc's dialog says first what goes with it (ADR 0227, decision 9).
  const its = fake(listed({ arc: {} }))
  move.run(its.window, { ...at, to: "s2" })
  expect(its.tops).toEqual([["agents.move", { ...at, to: "s2" }]])
  expect(its.sent).toEqual([])
})

test("a delete its host refuses keeps the Thread's Panes with a toast, and one whose host is away is not sent", async () => {
  const at = { project: "s1", item: "t1" }
  const refusal = { code: "conflict", message: "This Task is at work." }
  const refused = fake(listed(), new Refused(refusal as never))
  action("agents.delete-task").run(refused.window, at)
  await vi.waitFor(() => expect(said.errors).toEqual(["This Task is at work."]))
  expect(refused.ran).toEqual([])

  said.errors = []
  const { window, sent, ran, engineOf } = fake(listed())
  Object.assign(engineOf(undefined), { status: { state: "lost" } })
  action("agents.delete-task").run(window, at)
  await vi.waitFor(() => expect(said.errors).toHaveLength(1))
  expect(sent).toEqual([])
  expect(ran).toEqual([])
})

test("another host's Thread is deleted on its own engine", () => {
  const item = listed({
    pane: { kind: "agents.task", args: { host: "arc" } },
  })
  const { window, asked } = fake(item)
  action("agents.delete-task").run(window, { project: "s1", item: "t1" })
  expect(asked).toEqual([{ host: "arc", name: "agents.delete" }])
})

test("a move its host refuses keeps the Thread and its Panes where they were, with a toast", async () => {
  const atWork = "This Task is at work: move it once its turn ends."
  const refused = new Refused({ code: "conflict", message: atWork })
  const { window, ran } = fake(listed(), refused)
  action("agents.move-task").run(window, {
    project: "s1",
    item: "t1",
    to: "s2",
  })
  await vi.waitFor(() => expect(said.errors).toHaveLength(1))
  expect(said.errors).toEqual([atWork])
  expect(ran).toEqual([])

  // One whose host is away is not sent, so it never lands later.
  said.errors = []
  const away = fake(listed())
  Object.assign(away.engineOf(undefined), { status: { state: "lost" } })
  action("agents.move-task").run(away.window, {
    project: "s1",
    item: "t1",
    to: "s2",
  })
  await vi.waitFor(() => expect(said.errors).toHaveLength(1))
  expect(away.sent).toEqual([])
  expect(away.ran).toEqual([])
})

test("another host's Thread is archived on its own engine", () => {
  const item = listed({
    pane: { kind: "agents.task", args: { host: "arc" } },
  })
  const { window, asked } = fake(item)
  action("agents.archive-task").run(window, {
    project: "s1",
    item: "t1",
    archived: true,
  })
  expect(asked).toEqual([{ host: "arc", name: "agents.archive" }])
})

test("another host's Thread the Window does not reach now is renamed, put off to Later, woken, marked, archived and deleted nowhere: each is refused at once, in that host's words, and its Panes stay", async () => {
  const item = listed({
    seen: true,
    pane: { kind: "agents.task", args: { host: "arc" } },
  })
  const { window, asked, ran } = fake(item)
  const away = Object.assign(window, {
    sessionOf: () => {
      throw new Unreachable("arc", "arc is away")
    },
  })
  const at = { project: "s1", item: "t1" }
  action("task.rename").run(away, { ...at, title: "New" })
  action("task.later").run(away, { ...at, until: 9 })
  action("task.wake").run(away, at)
  action("task.unread").run(away, at)
  action("agents.archive-task").run(away, { ...at, archived: true })
  action("agents.delete-task").run(away, at)
  await vi.waitFor(() => expect(said.errors).toHaveLength(6))
  // Each names the machine and what was not sent.
  expect(new Set(said.errors)).toEqual(
    new Set([
      "arc is away: Rename was not sent.",
      "arc is away: Later was not sent.",
      "arc is away: Wake now was not sent.",
      "arc is away: Mark as unread was not sent.",
      "arc is away: Archive was not sent.",
      "arc is away: Delete was not sent.",
    ])
  )
  expect(asked).toEqual([])
  expect(ran).toEqual([])
})

/** A turn of t1, as `agents.task` reads it: what it may do now. */
const turnOf = (id: string, state: string, can: { stop?: true; fork?: true }) =>
  ({ id, state, can: { stop: false, fork: false, ...can } }) as never

test("the card's Stop, Fork and Copy have no row of their own: the Window draws them (ADR 0098, decision 14)", () => {
  for (const id of ["agents.stop-task", "agents.fork-task", "agents.copy-task"])
    expect(action(id).row(listed(), AT)).toBeNull()
})

test("Stop stops the turn that runs, on the Thread's host; one that ended has nothing to stop", async () => {
  const at = { project: "s1", item: "t1" }
  const turns = [
    turnOf("u1", "done", {}),
    turnOf("u2", "running", { stop: true }),
    turnOf("u3", "queued", { stop: true }),
  ]
  const { window, sent } = fake(listed(), "", { items: [], turns })
  action("agents.stop-task").run(window, at)
  await vi.waitFor(() =>
    expect(sent).toEqual([["agents.stop", { turn: "u2" }]])
  )
  const ended = fake(listed(), "", {
    items: [],
    turns: [turnOf("u1", "done", {})],
  })
  action("agents.stop-task").run(ended.window, at)
  await new Promise((done) => setTimeout(done, 0))
  expect(ended.sent).toEqual([])
  expect(said.errors).toEqual([])
})

test("Fork forks at its last reply that may be, and opens the fork; with none, a toast says so", async () => {
  const at = { project: "s1", item: "t1" }
  const thread = listed({ harness: "claude" })
  const turns = [
    turnOf("u1", "done", { fork: true }),
    turnOf("u2", "done", { fork: true }),
    // Neither replied: one failed, one was stopped as it waited (#5461).
    turnOf("u3", "failed", { fork: true }),
    turnOf("u4", "stopped", { fork: true }),
    turnOf("u5", "failed", {}),
  ]
  const wrote = (turn: string | undefined, kind: string) =>
    ({ turn, author: { kind }, body: { kind: "message" } }) as never
  const items = [
    wrote("u1", "agent"),
    wrote("u2", "agent"),
    wrote("u3", "person"),
    wrote(undefined, "person"),
    wrote("u5", "agent"),
  ]
  const { window, sent, ran } = fake(thread, "", { items, turns })
  action("agents.fork-task").run(window, at)
  await vi.waitFor(() =>
    expect(ran).toEqual([
      ["agents.show", { project: "s1", thread: "t2", harness: "claude" }],
    ])
  )
  expect(sent).toEqual([["agents.fork", { turn: "u2" }]])
  const none = fake(thread, "", {
    items: [wrote("u3", "person"), wrote("u5", "agent")],
    turns: turns.slice(2),
  })
  action("agents.fork-task").run(none.window, at)
  await vi.waitFor(() =>
    expect(said.toasts.map(({ words }) => words)).toEqual([
      "Nothing to fork yet",
    ])
  )
  expect(none.sent).toEqual([])
})

test("Side chat opens the one its host gives in the Task's Group, and asks it the words given", async () => {
  const at = { project: "s1", item: "t1", ask: "why two plans?" }
  const { window, sent, ran, opened } = fake(
    listed({ harness: "claude", agent: "a1" })
  )
  action("agents.side.open").run(window, at)
  await vi.waitFor(() =>
    expect(sent).toEqual([
      ["agents.side_chat", { thread: "t1" }],
      ["agents.send", { thread: "t3", text: "why two plans?" }],
    ])
  )
  // The Task first, so its Group is there to join.
  expect(ran.map(([id]) => id)).toEqual(["pane.pick"])
  expect(opened).toEqual([
    [
      { kind: "agents.side", args: { thread: "t3", harness: "claude" } },
      "s1",
      { again: false, beside: "a1" },
    ],
  ])
  const quiet = fake(listed())
  action("agents.side.open").run(quiet.window, { project: "s1", item: "t1" })
  await vi.waitFor(() => expect(quiet.opened).toHaveLength(1))
  expect(quiet.sent).toEqual([["agents.side_chat", { thread: "t1" }]])
  expect(said.errors).toEqual([])
})

test("Side chat only drafts a quote, even when the action also names a message to send", async () => {
  const { window, sent, opened } = fake(listed())
  const put = vi
    .spyOn(await import("../thread/ask-about"), "quoteIn")
    .mockImplementation(() => {})
  try {
    const side = action("agents.side.open")
    expect(side.runsAsPerson).toEqual(["ask", "quote"])
    // A bare act is allowed to open the tab. It reads no selection.
    side.run(window)
    await vi.waitFor(() => expect(opened).toHaveLength(1))
    expect(put).not.toHaveBeenCalled()
    side.run(window, {
      project: S1,
      item: "t1",
      quote: "**why**",
      ask: "send?",
    })
    await vi.waitFor(() => expect(opened).toHaveLength(2))
    expect(sent).toEqual([
      ["agents.side_chat", { thread: "t1" }],
      ["agents.side_chat", { thread: "t1" }],
    ])
    expect(put.mock.calls).toEqual([[S1, "t3", "**why**"]])
  } finally {
    put.mockRestore()
  }
})

test("a late open from the previous Project leaves the moved tab and its current Question alone", async () => {
  const { openedSide, destinationOf } = await import("../thread/Outcome")
  const { window, sent, ran, opened } = fake(listed())
  action("agents.side.open").run(window, { ask: "Why?" })
  // The Task has already moved by the time the reply from s1 arrives.
  const s2 = "s2" as ProjectId
  vi.spyOn(window.items, "get").mockReturnValue({ [s2]: [listed()] })
  openedSide(s2, "t3", "t1", "q")
  const current = destinationOf(s2, "t3")
  await vi.waitFor(() => expect(said.errors).toHaveLength(1))
  expect(destinationOf(s2, "t3")).toBe(current)
  expect(opened).toEqual([])
  expect(ran).toEqual([])
  expect(sent).toEqual([["agents.side_chat", { thread: "t1" }]])
  expect(said.errors).toEqual([
    "The Task moved or closed. Your message wasn’t sent.",
  ])
})

test("a message supplied with Side chat keeps its explicit Question even if it closes while opening", async () => {
  const { followDiscussions } = await import("../thread/Outcome")
  const { window, sent } = fake(listed())
  const stop = followDiscussions("s1", "t1", { items: [] })
  try {
    action("agents.side.open").run(window, {
      project: "s1",
      item: "t1",
      question: "q",
      ask: "Why?",
    })
    // Let the engine refuse the stale selection. Never send without it.
    await vi.waitFor(() =>
      expect(sent).toEqual([
        ["agents.side_chat", { thread: "t1" }],
        ["agents.send", { thread: "t3", text: "Why?", discusses: "q" }],
      ])
    )
  } finally {
    stop()
  }
})

test("a refused side message still opens the tab and puts the words there", async () => {
  const { window, opened } = fake(listed(), new Error("offline"))
  const drafts = vi.spyOn(await import("../thread/ask-about"), "draftIn")
  try {
    action("agents.side.open").run(window, {
      project: S1,
      item: "t1",
      ask: "why two plans?",
    })
    await vi.waitFor(() => expect(said.errors).toHaveLength(1))
    expect(opened).toHaveLength(1)
    expect(drafts).toHaveBeenCalledWith(S1, "t3", "why two plans?")
  } finally {
    drafts.mockRestore()
  }
})

test("Copy as Markdown puts what was said in the Thread on the clipboard", async () => {
  const items = [
    {
      author: { kind: "person", id: "p" },
      body: { kind: "message", text: "hello" },
    },
    {
      author: { kind: "agent", id: "a1" },
      body: { kind: "message", text: "**hi**" },
    },
  ]
  const thread = listed({ agent: "a1", by: "Claude Code" })
  const { window } = fake(thread, "", { items, turns: [] })
  action("agents.copy-task").run(window, { project: "s1", item: "t1" })
  await vi.waitFor(() =>
    expect(copied.texts).toEqual([
      "# посмотри шапку pane\n\n## You\n\nhello\n\n## Claude Code\n\n**hi**\n",
    ])
  )
})

test("Archive is mine once Close is offered; only Close or its Undo acts for everyone (#3425)", () => {
  const actionOf = action("agents.archive-task")
  const at = { project: "s1", item: "t1" }
  const can = { archive: true, pin: true, delete: false, close: true }
  const both = fake(listed({ can }))
  actionOf.run(both.window, { ...at, archived: true })
  actionOf.run(both.window, { ...at, archived: false, scope: "mine" })
  actionOf.run(both.window, { ...at, archived: true, scope: "everyone" })
  expect(both.sent).toEqual([
    ["agents.archive", { thread: "t1", mine: true }],
    ["agents.unarchive", { thread: "t1", mine: true }],
    ["agents.archive", { thread: "t1", close: true }],
  ])
  const away = fake(listed({ archived: "mine" }))
  actionOf.run(away.window, { ...at, archived: false })
  expect(away.sent).toEqual([
    ["agents.unarchive", { thread: "t1", mine: true }],
  ])
  const closed = fake(
    listed({ archived: "closed", can: { ...can, close: false, reopen: true } })
  )
  actionOf.run(closed.window, { ...at, archived: false })
  actionOf.run(closed.window, { ...at, archived: true, scope: "everyone" })
  expect(closed.sent).toEqual([])
  actionOf.run(closed.window, { ...at, archived: false, scope: "mine" })
  actionOf.run(closed.window, { ...at, archived: false, scope: "everyone" })
  expect(closed.sent).toEqual([
    ["agents.unarchive", { thread: "t1", mine: true }],
    ["agents.unarchive", { thread: "t1" }],
  ])
  const old = fake(listed())
  actionOf.run(old.window, { ...at, archived: true, scope: "everyone" })
  actionOf.run(old.window, { ...at, archived: true, scope: "wrong" })
  expect(old.sent).toEqual([])
})

test("a stale ordinary Archive never falls back to Reopen when the host refuses (#5081)", async () => {
  const can = { archive: true, pin: true, delete: false }
  const actionOf = action("agents.archive-task")
  const back = { project: "s1", item: "t1", archived: false }
  const done = vi.fn()
  const stale = fake(
    listed({ archived: true, can: { ...can, close: false } }),
    new Error("now closed")
  )
  actionOf.run(stale.window, back, done)
  await expect(done.mock.calls[0]![0]).resolves.toBe(false)
  expect(stale.sent).toEqual([
    ["agents.unarchive", { thread: "t1", only_plain: true }],
  ])
  const older = fake(listed({ archived: true, can }))
  actionOf.run(older.window, back)
  expect(older.sent).toEqual([["agents.unarchive", { thread: "t1" }]])
})

test("Undo of an ordinary Archive cannot remove a newer personal mark, even after routing (#5081)", () => {
  const can = { archive: true, pin: true, delete: false, close: false }
  const actionOf = action("agents.archive-task")
  const undo = { project: "s1", item: "t1", archived: false, scope: "plain" }
  const original = fake(listed({ archived: true, can }))
  actionOf.run(original.window, undo)
  expect(original.sent).toEqual([
    ["agents.unarchive", { thread: "t1", only_plain: true }],
  ])
  const changed = fake(listed({ archived: "mine", can }))
  actionOf.run(changed.window, undo)
  actionOf.run(changed.window, { ...undo, archived: true })
  expect(changed.sent).toEqual([])
})

test("the archive action reports the reply to Undo, including a refused stale Close (#5081)", async () => {
  const item = listed({ archived: "closed", closeId: "first" })
  const undo = {
    project: "s1",
    item: "t1",
    archived: false,
    scope: "everyone",
    closeId: "first",
  }
  const done = vi.fn()
  const archive = action("agents.archive-task")
  const refused = fake(item, new Error("another Close"))
  archive.run(refused.window, undo, done)
  await expect(done.mock.calls[0]![0]).resolves.toBe(false)
  expect(said.errors).toHaveLength(1)
  const accepted = fake(item)
  archive.run(accepted.window, undo, done)
  expect(accepted.sent).toEqual([
    ["agents.unarchive", { thread: "t1", undo_close: "first" }],
  ])
  await expect(done.mock.calls[1]![0]).resolves.toBe(true)
})

test("an Arc's place goes to its host; one of an older Banda, whose Arcs say none, is sent nothing, and a toast says what to do (ADR 0227)", async () => {
  const put = action("agents.place-arc")
  const at = { project: "s1", item: "t1", place: "08" }
  const arc = fake(listed({ host: "arc", arc: { place: "18" } }))
  put.run(arc.window, at)
  expect(arc.sent).toEqual([["agents.place_arc", { task: "t1", place: "08" }]])
  expect(said.errors).toEqual([])

  const older = fake(listed({ host: "arc", arc: {} }))
  put.run(older.window, at)
  expect(older.sent).toEqual([])
  expect(said.errors).toEqual([
    "arc runs an older Banda: update it to put its Arcs in order.",
  ])
  // A Task has none.
  const task = fake(listed())
  put.run(task.window, at)
  expect(task.sent).toEqual([])
})
