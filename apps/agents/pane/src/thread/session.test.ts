import {
  type CommandOptions,
  type Engine,
  Lost,
  type ProjectId,
  Refused,
  type Status,
} from "@banda/contract"
import type { ThreadId, TurnId } from "@banda/contract/agents"
import { Unreachable } from "@banda/core/react"
import { beforeEach, expect, test, vi } from "vitest"
import { presence } from "./presence"

const said = vi.hoisted(() => ({
  errors: [] as string[],
  warnings: [] as string[],
}))
vi.mock("@banda/ui/components/sonner", () => ({
  toast: {
    error: (words: string) => void said.errors.push(words),
    warning: (words: string) => void said.warnings.push(words),
  },
}))

const { becameOf, named, rewindTo, seeWhenPresent, threadArgs } =
  await import("./session")
const { mark, sendingTo } = await import("../list/sent")

const PROJECT = "0196f000-0000-7000-8000-000000000021" as ProjectId
const THREAD = "0196f000-0000-7000-8000-000000000001" as ThreadId
const TURN = "0196f000-0000-7000-8000-000000000011" as TurnId

/** What the window's own seen sends. */
const SEEN = ["agents.read", { thread: THREAD, turn: TURN }, PROJECT]

/** How the host answers a command: it takes it, refuses it as an older
 * host does, or holds it on its way. */
type Answers = "takes" | "refuses" | "holds"

/** An engine in `state`, and the commands it was sent; `go` changes its
 * state, as a connection that breaks and comes back. As the engine sends
 * a command `once`: refused at once while it is not open, never sent, and
 * failed as the connection breaks. */
function engineIn(state: Status["state"], answers: Answers = "takes") {
  const sent: unknown[][] = []
  const watchers = new Set<(status: Status) => void>()
  let status = { state } as Status
  /** How each command held on its way fails. */
  const held: ((error: Error) => void)[] = []
  const engine = {
    get status() {
      return status
    },
    watch: (watcher: (status: Status) => void) => {
      watchers.add(watcher)
      watcher(status)
      return () => void watchers.delete(watcher)
    },
    commandAt: async (
      method: string,
      params: unknown,
      project: string,
      _: string,
      options?: CommandOptions
    ) => {
      if (options?.once && status.state !== "open") throw new Lost()
      sent.push([method, params, project])
      if (answers === "refuses") throw new Error("unknown method")
      if (answers === "holds")
        return new Promise((_, refuse) => held.push(refuse))
      return { answer: null, at: 7 }
    },
  } as unknown as Engine
  const go = (state: Status["state"]) => {
    status = { state } as Status
    if (state !== "open")
      for (const refuse of held.splice(0)) refuse(new Lost())
    for (const watcher of [...watchers]) watcher(status)
  }
  /** Whether anything still watches its status. */
  const watched = () => watchers.size > 0
  return { engine, sent, go, watched }
}

/** Lets a mark's answer come, and what follows it run. */
const answered = () => new Promise((done) => setTimeout(done))

beforeEach(() => {
  said.errors = []
  said.warnings = []
})

test("the mark goes to the Pane's own engine, in its Project, and shows at once", () => {
  const { engine, sent } = engineIn("open")
  seeWhenPresent(engine, PROJECT, THREAD, TURN)
  expect(sent).toEqual([SEEN])
  expect(sendingTo(engine)[THREAD]?.seen?.to).toBe(TURN)
})

test("a host away is not sent the mark to keep for later, and none shows", async () => {
  for (const state of ["connecting", "lost", "refused"] as const) {
    const { engine, sent } = engineIn(state)
    seeWhenPresent(engine, PROJECT, THREAD, TURN)
    await answered()
    expect(sent).toEqual([])
    expect(sendingTo(engine)).toEqual({})
  }
  expect(said.errors).toEqual([])
})

test("a seen not sent as its host was away goes once the host is back, and once only", async () => {
  for (const away of ["connecting", "lost"] as const) {
    const { engine, sent, go, watched } = engineIn(away)
    seeWhenPresent(engine, PROJECT, THREAD, TURN)
    await answered()
    go("connecting")
    expect(sent).toEqual([])
    go("open")
    expect(sent).toEqual([SEEN])
    expect(sendingTo(engine)[THREAD]?.seen?.to).toBe(TURN)
    await answered()
    // Taken, it is done: another break sends it no more.
    expect(watched()).toBe(false)
    go("lost")
    go("open")
    expect(sent).toEqual([SEEN])
  }
  expect(said.errors).toEqual([])
})

test("a seen whose host went while it was on its way goes again once the host is back", async () => {
  const { engine, sent, go } = engineIn("open", "holds")
  seeWhenPresent(engine, PROJECT, THREAD, TURN)
  expect(sent).toEqual([SEEN])
  go("lost")
  await answered()
  expect(sendingTo(engine)).toEqual({})
  go("open")
  expect(sent).toEqual([SEEN, SEEN])
  expect(said.errors).toEqual([])
})

test("a host that refuses it, as an older one, says nothing, and is not sent it again as it comes back", async () => {
  const { engine, sent, go, watched } = engineIn("open", "refuses")
  seeWhenPresent(engine, PROJECT, THREAD, TURN)
  await vi.waitFor(() => expect(sendingTo(engine)).toEqual({}))
  await answered()
  expect(watched()).toBe(false)
  go("lost")
  go("open")
  expect(sent).toEqual([SEEN])
  expect(said.errors).toEqual([])
})

test("a seen the Person took back with Mark as unread stays so as the host comes back", async () => {
  const { engine, sent, go } = engineIn("open")
  seeWhenPresent(engine, PROJECT, THREAD, TURN)
  await answered()
  expect(await mark(engine, PROJECT, THREAD, { seen: null })).toBe(true)
  go("lost")
  go("open")
  await answered()
  expect(sent).toEqual([SEEN, ["agents.unread", { thread: THREAD }, PROJECT]])
})

test("nothing is marked until the Person is there, and nothing once called off", () => {
  const target = new EventTarget()
  const when = presence(target, () => 0)
  const first = engineIn("open")
  seeWhenPresent(first.engine, PROJECT, THREAD, TURN, when)
  expect(first.sent).toEqual([])
  target.dispatchEvent(new Event("keydown"))
  expect(first.sent).toHaveLength(1)

  // The Pane lost the focus before the Person came back.
  const away = new EventTarget()
  const second = engineIn("open")
  const off = seeWhenPresent(
    second.engine,
    PROJECT,
    THREAD,
    TURN,
    presence(away, () => 0)
  )
  off()
  away.dispatchEvent(new Event("keydown"))
  expect(second.sent).toEqual([])
  expect(sendingTo(second.engine)).toEqual({})
})

test("armed again as its host is back, the seen waits for the Person, and nothing once called off", async () => {
  let now = 0
  const target = new EventTarget()
  const when = presence(target, () => now)
  const { engine, sent, go, watched } = engineIn("lost")
  seeWhenPresent(engine, PROJECT, THREAD, TURN, when)
  // The Person is there while the host is away: nothing is sent.
  target.dispatchEvent(new Event("keydown"))
  await answered()
  expect(sent).toEqual([])
  // They left before the host came back.
  now = 120_000
  go("open")
  expect(sent).toEqual([])
  target.dispatchEvent(new Event("keydown"))
  expect(sent).toEqual([SEEN])

  // Called off while the host is away, or while it waits for the Person:
  // nothing goes, and nothing watches the host.
  for (const back of [false, true]) {
    const other = engineIn("lost")
    const off = seeWhenPresent(other.engine, PROJECT, THREAD, TURN, when)
    await answered()
    if (back) {
      now += 120_000
      other.go("open")
    }
    off()
    expect(other.watched()).toBe(false)
    other.go("open")
    target.dispatchEvent(new Event("keydown"))
    expect(other.sent).toEqual([])
  }
  expect(watched()).toBe(false)
})

test("an act on a machine out of reach says so at once in a toast that names it and the act; anything else goes on to the problem line", async () => {
  const away = new Unreachable("arc", "arc is away")
  expect(await named("Stop", () => Promise.reject(away))()).toBeUndefined()
  expect(
    await named("your answer", () => Promise.reject(away.sent()))()
  ).toBeUndefined()
  expect(said.errors).toEqual([
    "arc is away: Stop was not sent.",
    "arc went away; your answer may have gone through.",
  ])
  await expect(
    named("Stop", () => Promise.reject(new Lost()))()
  ).rejects.toBeInstanceOf(Lost)
  expect(await named("Stop", () => Promise.resolve(7))()).toBe(7)
  expect(said.errors).toHaveLength(2)
})

test("a Copy's files gone back is said with a Task that did not go, and with one that may have (#3868)", async () => {
  const away = new Unreachable("arc", "arc is away")
  const refused = new Refused({ code: "conflict", message: "It works." })
  const cut = new Refused({ code: "may_have_run", message: "Cut short." })
  const cases: [Error, boolean][] = [
    [refused, true],
    // Its machine went after the files did: the rewind was not sent.
    [away, true],
    [away.sent(), false],
    [new Lost({ may_have_run: true }), false],
    [cut, false],
  ]
  const asked: string[] = []
  const failing = (error: Error) => {
    const engine = {
      in: () => engine,
      call: async (method: string) => void asked.push(method),
      command: (method: string) => {
        asked.push(method)
        return Promise.reject(error)
      },
    } as unknown as Engine
    return engine
  }
  const copy = { thread: THREAD, worksIn: "a-copy" }
  let may = 0
  const mayHaveGone = () => void may++
  for (const [error, stayed] of cases) {
    said.warnings = []
    asked.length = may = 0
    const went = rewindTo(failing(error), PROJECT, TURN, mayHaveGone, copy)
    if (stayed) await expect(went).rejects.toBe(error)
    // Said whole, so no line says beside it that Edit may have gone.
    else expect(await went).toBe(false)
    expect(asked).toEqual(["agents.may_rewind", "git.rewind", "agents.rewind"])
    expect(said.warnings).toEqual([
      stayed
        ? "The files went back, but the Task did not. Edit from here again."
        : "The files went back; the Task may have too. Look before you edit again.",
    ])
    expect(may).toBe(stayed ? 0 : 1)
  }
  // With no files to go back, nothing of files is said.
  said.warnings = []
  await expect(rewindTo(failing(cut), PROJECT, TURN, mayHaveGone)).rejects.toBe(
    cut
  )
  may = 0
  await expect(
    rewindTo(failing(refused), PROJECT, TURN, mayHaveGone)
  ).rejects.toBe(refused)
  expect(said.warnings).toEqual([])
  // The files' own step lost on its way: the Task was not asked to go.
  const lost = failing(refused)
  lost.call = async (method: string) => {
    if (method === "git.rewind") throw away.sent()
    return undefined as never
  }
  expect(await rewindTo(lost, PROJECT, TURN, mayHaveGone, copy)).toBe(false)
  expect(said.warnings).toEqual([
    "The files may have gone back, but the Task did not. Edit from here again.",
  ])
  expect(may).toBe(0)
})

test("a rewind whose answer was lost went once its turn left its own Task, and did not once a turn came after it", () => {
  const last = "0196f000-0000-7000-8000-000000000012" as TurnId
  const unsure = { thread: THREAD, turn: TURN, last }
  const other = "0196f000-0000-7000-8000-000000000002" as ThreadId
  const turns = (...ids: string[]) => ({
    turns: ids.map((id) => ({ id })) as never,
  })
  expect(becameOf(unsure, THREAD, turns("a", TURN, last))).toBeUndefined()
  expect(becameOf(unsure, THREAD, undefined)).toBeUndefined()
  expect(becameOf(unsure, other, turns("b"))).toBeUndefined()
  expect(becameOf(unsure, THREAD, turns("a"))).toBe("went")
  expect(becameOf(unsure, THREAD, turns())).toBe("went")
  // Sent on in its Task: another window's rewind later is not this one.
  expect(becameOf(unsure, THREAD, turns("a", TURN, last, "b"))).toBe("stayed")
})

test("a Task opened by its ID alone names no Harness or title until it reads its own", () => {
  // As an Agent's `open_pane` and `workspaces.open` give it (#3284).
  const thread = "01a2707a-d74a-771a-a5af-bdb6ca0614dd" as ThreadId
  const whole = { thread, harness: "", title: "" }
  expect(threadArgs({ thread })).toEqual(whole)
  expect(threadArgs({ thread, harness: null, title: null })).toEqual(whole)
  const given = { thread, harness: "fake", title: "Hi" }
  expect(threadArgs(given)).toEqual(given)
})
