import { type Engine, Lost, type ProjectId, Refused } from "@banda/contract"
import type { Item, ThreadId, TurnId, TurnView } from "@banda/contract/agents"
import { Unreachable } from "@banda/core/react"
import { expect, test, vi } from "vitest"

const said = vi.hoisted(() => ({ warnings: [] as string[] }))
vi.mock("@banda/ui/components/sonner", () => ({
  toast: { warning: (words: string) => void said.warnings.push(words) },
}))

const putBack = vi.hoisted(() => vi.fn())
vi.mock("../composer/drafts", () => ({ putBack }))

const { becameOf, editWith, rewindTo } = await import("./rewind")

const PROJECT = "0196f000-0000-7000-8000-000000000021" as ProjectId
const THREAD = "0196f000-0000-7000-8000-000000000001" as ThreadId
const TURN = "0196f000-0000-7000-8000-000000000011" as TurnId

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
    items: [],
  })
  expect(becameOf(unsure, THREAD, turns("a", TURN, last))).toBeUndefined()
  expect(becameOf(unsure, THREAD, undefined)).toBeUndefined()
  expect(becameOf(unsure, other, turns("b"))).toBeUndefined()
  expect(becameOf(unsure, THREAD, turns("a"))).toBe("went")
  expect(becameOf(unsure, THREAD, turns())).toBe("went")
  // Read again in pages, it holds every turn since its first message: its
  // turn is among them, or before them on a page not read, or gone.
  const [before, after] = ["10", "13"].map((end) => TURN.replace(/11$/, end))
  const paged = (first: string, ...ids: string[]) => ({
    turns: ["a", first, ...ids].map((id) => ({
      id,
      message: `of ${id}`,
    })) as never,
    items: [{ id: "a notice" }, { id: `of ${first}` }] as never,
    earlier: "e" as never,
  })
  expect(becameOf(unsure, THREAD, paged(last))).toBeUndefined()
  expect(becameOf(unsure, THREAD, paged(after))).toBeUndefined()
  expect(becameOf(unsure, THREAD, paged(before))).toBe("went")
  expect(becameOf(unsure, THREAD, paged(before, after))).toBe("went")
  // Its first message was tried again since.
  const { turns: ran, ...rest } = paged(before)
  const again = { id: after, message: `of ${before}` } as never
  const tried = { ...rest, turns: [...ran, again] as never }
  expect(becameOf(unsure, THREAD, tried)).toBe("went")
  // Sent on in its Task: another window's rewind later is not this one.
  expect(becameOf(unsure, THREAD, turns("a", TURN, last, "b"))).toBe("stayed")
})

test("an edit needs a box, and an edit underway keeps the message if a Close takes its box away (#3425)", async () => {
  const box = { putBack: vi.fn() }
  const composer: { current: typeof box | null } = { current: box }
  const turn = { id: TURN } as TurnView
  const body = { kind: "message", text: "keep me", images: [{ id: "i" }] }
  const message = { body } as Item
  const rewind = vi.fn(async () => true)
  await editWith(null, composer, rewind, turn, message)
  expect(rewind).not.toHaveBeenCalled()

  const editing = editWith(THREAD, composer, rewind, turn, message)
  composer.current = null
  await editing
  expect(box.putBack).not.toHaveBeenCalled()
  expect(putBack).toHaveBeenCalledWith(THREAD, body.text, body.images)
  await editWith(THREAD, composer, rewind, turn, message)
  expect(rewind).toHaveBeenCalledTimes(1)
})
