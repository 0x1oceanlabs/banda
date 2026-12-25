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
import type { ThreadList } from "@banda/contract/agents"
import type { StartsOnNow } from "@banda/contract/harnesses"
import { FORGETTING, type HostsDevice, KeptHosts } from "@banda/core"
import { HostsContext } from "@banda/core/react"
import { act } from "react"
import { createRoot } from "react-dom/client"
import { afterEach, expect, test, vi } from "vitest"
import { One, type Said } from "./One"
import { NEW, oneOf, oneRoute, type Shown } from "@banda/contract/one"

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })
// Find clears highlights and Go to question looks up the row by ID.
// Happy DOM has no registry and the fixture IDs need no escaping.
vi.stubGlobal("CSS", {
  supports: () => false,
  highlights: new Map(),
  escape: (id: string) => id,
})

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

/** An engine open with the agents module. Only the calls a test names
 * answer. The others stay pending. */
type Answer = (
  method: string,
  args: { thread?: string; task?: string }
) => unknown
function quiet(starts?: Promise<StartsOnNow>, answer?: Answer) {
  const status = starts ? { ...OPEN, machine: "here" as ProjectId } : OPEN
  const asked: string[] = []
  const sent = vi.fn()
  let changed: ((event: Event) => void) | undefined
  let listed: ((event: Event) => void) | undefined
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
            if (
              filter?.module === "agents" &&
              filter.kinds?.includes("thread.archived")
            )
              listed = hear
            return () => {
              if (listed === hear) listed = undefined
              if (changed === hear) changed = undefined
            }
          }
        return (method?: unknown, args = {}) => {
          if (typeof method === "string") {
            asked.push(method)
            const given = answer?.(method, args)
            if (given !== undefined) {
              const result = Promise.resolve(given)
              return name === "commandAt"
                ? result.then((answer) => ({ answer, at: 1 }))
                : result
            }
          }
          if (method === "harnesses.starts_on" && starts) return starts
          if (method === "agents.send") sent(args)
          return name === "read" ||
            name === "command" ||
            name === "commandAt" ||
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
  return {
    engine,
    asked,
    sent,
    changeAccount,
    tell: (event: Event) => listed!(event),
  }
}

const NO_HOSTS: HostsDevice = {
  follow: () => undefined,
  engine: () => Promise.reject(new Error("No other machine here.")),
  start: () => undefined,
}

async function drawn(
  said: Said,
  shown: Shown = THREAD,
  starts?: Promise<StartsOnNow>,
  answer?: Answer
) {
  const { engine, ...calls } = quiet(starts, answer)
  const hosts = new KeptHosts(NO_HOSTS, FORGETTING, engine)
  const root = createRoot(
    document.body.appendChild(document.createElement("div"))
  )
  const draw = (shown: Shown) =>
    act(async () =>
      root.render(
        <HostsContext value={hosts}>
          <One engine={engine} shown={shown} said={said} />
        </HostsContext>
      )
    )
  await draw(shown)
  return { ...calls, root, draw }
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

/** That Thread as its engine reads it, with nothing said in it. */
const READ = {
  at: 0,
  task: { id: "t1", title: "Work", harness: "fake" },
  items: [],
  turns: [],
  now: "starts",
  settings: { mode: "supervised", plan: false, options: {} },
  offer: {
    options: [],
    plans: false,
    slash_commands: [],
    skills: [],
    no_images: false,
  },
  held: false,
}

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
  // Not read yet, so its title is not known (#4476).
  expect(told.title.mock.calls).toEqual([[""]])
  expect(one?.getAttribute("aria-label")).toBe("Task")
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
    unsent: expect.stringContaining("Send once it is back."),
  })
  expect(asked).not.toContain("agents.send")
  act(() => root.unmount())
})

test.each(["terminal.terminal", "browser.browser", "files.file", "nothing"])(
  "a link shows only a kind made by its ID: %s is drawn as nothing (#4283)",
  async (kind) => {
    const place = said()
    const { asked, root } = await drawn(place, { ...THREAD, kind })
    expect(place.title).toHaveBeenLastCalledWith("")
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

test.each([
  ["its own title", "Work", "Work"],
  ["a new one's where it has none", "", "New Task"],
])(
  "a Task that is there says %s, and only once it is read (#4476)",
  async (_, title, told) => {
    const place = said()
    const { root } = await drawn(place, THREAD, undefined, (method) =>
      method === "agents.task"
        ? { ...READ, task: { ...READ.task, title } }
        : undefined
    )
    expect(place.title.mock.calls).toEqual([[""], [told]])
    act(() => root.unmount())
  }
)

test("the phone's own Send follows Close and Reopen without changing the open Task (#3425)", async () => {
  const place = said()
  const told = { ...place, writes: { ...place.writes, tabs: "front" as const } }
  const { tell, sent, root, asked } = await drawn(
    told,
    THREAD,
    Promise.resolve({
      at: 1,
      starts: { id: "fake", default: "fake", fallback: false },
    }),
    (method) => {
      if (method === "agents.task")
        return {
          // Read while closed, before the list sees it open at 1.
          ...READ,
          items: [
            {
              id: "m",
              turn: "u",
              at: 0,
              author: { kind: "person", id: "anna" },
              body: { kind: "message", text: "hello", images: [] },
            },
          ],
          turns: [
            {
              id: "u",
              message: "m",
              state: "done",
              by_person: true,
              can: { fork: true, rewind: false },
            },
          ],
        }
      if (method === "agents.tasks")
        return {
          at: 1,
          tasks: [
            {
              id: "t1",
              agent: "a",
              harness: "fake",
              title: "Work",
              updated_at: 1,
              asking: [],
            },
          ],
        } satisfies ThreadList
    }
  )
  const [send] = told.writes.takes.mock.calls[0]!
  // No Close or Reopen fact will come for the gap between the reads.
  const edit = () =>
    document.querySelector<HTMLButtonElement>('[aria-label="Edit from here"]')
  expect(edit()?.disabled).toBe(false)
  const close: Event = {
    id: "e2",
    seq: 2,
    at: 2,
    version: 1,
    module: "agents",
    kind: "thread.archived",
    subject: "t1",
    author: { kind: "person", id: "anna" },
    payload: { thread: "t1", by: "anna" },
  }
  await act(async () => tell(close))
  expect(edit()).toBeNull()
  expect(told.writes.asking).toHaveBeenLastCalledWith(true)
  expect(await send("keep me")).toEqual({
    unsent: "Reopen this Task to write in it.",
  })
  expect(await send("/side keep it")).toEqual({
    unsent: "Reopen this Task to write in it.",
  })
  expect(asked).not.toContain("agents.side_chat")
  expect(sent).not.toHaveBeenCalled()
  await act(async () =>
    tell({
      ...close,
      id: "e3",
      seq: 3,
      at: 3,
      kind: "thread.unarchived",
      payload: { thread: "t1" },
    })
  )
  expect(told.writes.asking).toHaveBeenLastCalledWith(false)
  expect(edit()?.disabled).toBe(false)
  expect(told.writes.takes).toHaveBeenCalledTimes(1)
  await act(async () => void send("keep me"))
  expect(sent).toHaveBeenCalledExactlyOnceWith(
    expect.objectContaining({ thread: "t1", text: "keep me" })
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

test("selecting a tab preserves the Task's mounted form and gives only the tab a box", async () => {
  const primary = said()
  const place = {
    ...primary,
    writes: { ...primary.writes, tabs: "front" as const },
  }
  const { root, draw } = await drawn(place)
  const task = document.querySelector("[data-one]")
  const tab = { ...THREAD, tab: { kind: "agents.side", shows: "s1" } }
  expect(oneOf(oneRoute(tab))).toEqual(tab)
  expect(oneOf(oneRoute({ ...tab, shows: NEW }))).toBeUndefined()
  expect(
    oneOf(oneRoute({ ...tab, tab: { kind: "agents.side", shows: NEW } }))
  ).toBeUndefined()
  expect(oneOf(oneRoute(tab) + "/extra")).toBeUndefined()
  await draw(tab)
  const both = document.querySelectorAll("[data-one]")
  expect(both).toHaveLength(2)
  expect(both[0]).toBe(task)
  expect(task?.hasAttribute("inert")).toBe(true)
  expect(both[1]?.hasAttribute("inert")).toBe(false)
  expect(primary.writes.takes).toHaveBeenCalledTimes(2)
  expect(primary.writes.asking).toHaveBeenLastCalledWith(false)
  expect(primary.title).toHaveBeenLastCalledWith("Side chat")
  primary.writes.asking.mockClear()
  await draw(THREAD)
  expect(document.querySelectorAll("[data-one]")).toHaveLength(1)
  expect(document.querySelector("[data-one]")).toBe(task)
  expect(task?.hasAttribute("inert")).toBe(false)
  expect(primary.writes.takes).toHaveBeenCalledTimes(3)
  expect(primary.writes.asking).toHaveBeenLastCalledWith(false)
  act(() => root.unmount())
})

test.each(["open", "back", "edited"])(
  "only an open side chat can put an unedited request's reply in the Task's answer (%s)",
  async (how) => {
    const back = how === "back"
    const inserted = how === "open"
    let finish!: () => void
    const sent = new Promise((ok) => {
      finish = () => ok({ turn: "draft" })
    })
    let requestArgs: unknown
    let checks = 0
    const place = said()
    const sideId = "side-" + how
    const after = { ...THREAD, tab: { kind: "agents.side", shows: sideId } }
    const reply = { kind: "message", text: "Keep both" }
    const draft = { kind: "answer", field: 1 }
    const request = {
      id: "request",
      turn: "draft",
      at: 1,
      author: { kind: "person", id: "p" },
      body: {
        kind: "message",
        images: [],
        ...(how === "edited"
          ? { text: "Which do you prefer?" }
          : { text: "You asked for a draft answer", draft }),
      },
    }
    const ask = {
      kind: "question",
      state: "open",
      app: "agents.asks",
      title: "Which layout?",
      choices: [
        { id: "accept", name: "Submit", allows: true, always: false },
        { id: "decline", name: "Skip", allows: false, always: false },
      ],
      form: [
        {
          id: "answer",
          title: "Layout",
          required: true,
          secret: false,
          input: {
            kind: "choice",
            choices: [
              { value: "1", name: "Keep both" },
              { value: "2", name: "Drop one" },
            ],
          },
          other: "answer_custom",
        },
        {
          id: "answer_custom",
          title: "Other",
          required: false,
          secret: false,
          input: { kind: "text", longest: 4000 },
        },
      ],
    }
    const tab = {
      ...place,
      writes: { ...place.writes, tabs: "front" as const },
    }
    const { root, draw, asked } = await drawn(
      tab,
      THREAD,
      Promise.resolve({
        at: 1,
        starts: { id: "fake", default: "fake", fallback: false },
      }),
      (method, args) => {
        const { thread, task } = args
        if (method === "agents.side_chat") return { thread: sideId }
        if (method === "agents.send") {
          if ("text" in args) return { task: sideId, turn: "exchange" }
          requestArgs = args
          return sent
        }
        // The same Question still waits when the draft is ready.
        if (method === "agents.tasks" && task === THREAD.shows) {
          checks++
          return {
            at: 1,
            tasks: [{ id: task, asking: [{ item: "question" }] }],
          }
        }
        if (method !== "agents.task") return
        const side = thread === sideId
        // The reply can already be in the Thread when agents.send
        // answers with the ID of the turn that wrote it.
        const turn = side ? "draft" : "first"
        return {
          at: 1,
          task: { id: thread, title: "Layouts", harness: "fake" },
          turns: [
            ...(side
              ? [
                  {
                    id: "exchange",
                    message: "mine",
                    state: "done",
                    can: { fork: true },
                  },
                ]
              : []),
            {
              id: turn,
              message: side ? request.id : "first",
              state: "done",
              can: { fork: true },
            },
          ],
          items: [
            ...(side
              ? [
                  {
                    id: "mine",
                    turn: "exchange",
                    at: 0,
                    author: { kind: "person", id: "p" },
                    body: { kind: "message", text: "Why?", images: [] },
                  },
                  {
                    id: "explanation",
                    turn: "exchange",
                    at: 0,
                    author: { kind: "agent", id: "a" },
                    body: { kind: "message", text: "They still work." },
                  },
                  request,
                ]
              : []),
            {
              id: side ? "reply" : "question",
              turn,
              at: 1,
              author: { kind: "agent", id: "a" },
              body: side ? reply : ask,
            },
          ],
          settings: { mode: "supervised", plan: false, options: {} },
          offer: {
            options: [],
            plans: false,
            slash_commands: [],
            skills: [],
            no_images: false,
          },
          held: false,
          ...(side && { side_of: "t1" }),
        }
      }
    )
    const click = async (label: string) => {
      const button = [...document.querySelectorAll("button")].find(
        (item) =>
          item.textContent?.includes(label) ||
          item.getAttribute("aria-label") === label
      )
      if (!button) throw new Error(label)
      await act(async () => button.click())
    }
    // Keep the original answer field, even while the side chat is in front.
    const field = document.querySelector<HTMLTextAreaElement>(
      "textarea[data-slot=questionnaire-input]"
    )
    if (!field) throw new Error("Missing answer field")
    await click("Side chat")
    expect(place.opens).toHaveBeenCalledTimes(1)
    await draw(after)
    // History on its own cannot say which Question a reply was for.
    expect(document.body.textContent).not.toContain("Put in my answer")
    const [send] = place.writes.takes.mock.calls.at(-1)!
    await act(async () => {
      expect(await send("Why?")).toEqual({ sent: true })
    })
    await click("Put in my answer")
    expect(asked.filter((method) => method === "agents.send")).toHaveLength(2)
    expect(requestArgs).toEqual({
      thread: sideId,
      discusses: "question",
      draft,
    })
    if (back) await draw(THREAD)
    expect(field.isConnected).toBe(true)
    await act(async () => finish())
    if (back) await draw(after)
    expect(field.isConnected).toBe(true)
    expect(checks).toBe(inserted ? 1 : 0)
    expect(field.value).toBe(inserted ? "Keep both" : "")
    expect(place.opens).toHaveBeenCalledTimes(inserted ? 2 : 1)
    if (inserted) {
      expect(document.body.textContent).toContain("Added to answer")
      expect(place.opens).toHaveBeenLastCalledWith(
        THREAD.project,
        expect.objectContaining({
          kind: THREAD.kind,
          args: expect.objectContaining({ thread: THREAD.shows }),
        })
      )
    }
    expect(place.writes.put).not.toHaveBeenCalled()
    act(() => root.unmount())
  }
)
