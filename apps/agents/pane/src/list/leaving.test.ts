import { type ProjectId, Refused } from "@banda/contract"
import { Unreachable } from "@banda/core/react"
import { leavesOf, trustedOn } from "@banda/ui/lib/arc-leaving"
import type { Args, WindowApi } from "@banda/ui/module"
import type { Listed, Lists, PaneState } from "@banda/ui/pane"
import { beforeEach, expect, test, vi } from "vitest"

const said = vi.hoisted(() => ({
  toasts: [] as string[],
  errors: [] as string[],
}))
vi.mock("@banda/ui/components/sonner", () => ({
  toast: Object.assign((words: string) => said.toasts.push(words), {
    error: (words: string) => said.errors.push(words),
  }),
}))
const { handWork, LEAVING } = await import("./leaving")
const { makeArc, threadItems } = await import("./items")

const [HOME, SITE] = ["home", "site"] as ProjectId[]
const item = (id: string, more: Partial<Listed> = {}): Listed => ({
  id,
  title: id,
  mark: "rest",
  changed: 1,
  pane: {
    kind: "agents.task",
    args: { task: id, ...(more.host ? { host: more.host } : {}) },
  },
  ...more,
})
const arc = (id: string, of: Listed["arc"] = {}, more: Partial<Listed> = {}) =>
  item(id, { arc: { place: id, ...of }, ...more })

/** A Window with `lists`, whose engines take all but what `refuses` says of
 * a call by its method and its Task. */
function fake(
  lists: Lists,
  refuses: (method: string, of: string) => Error | undefined = () => undefined,
  untrusted?: ProjectId
) {
  const sent: string[] = []
  const tops: [string | null, Args | undefined][] = []
  const answers: ((yes: boolean) => void)[] = []
  const commandAt = (method: string, args: Record<string, string>) => {
    const of = args.task ?? args.thread
    const more = args.to ?? (method === "agents.hear" ? args.tasks : undefined)
    sent.push([method, of, ...(more ? [more] : [])].join(" "))
    const error = refuses(method, of)
    return error ? Promise.reject(error) : Promise.resolve({ at: 1 })
  }
  const window = {
    items: { get: () => lists, subscribe: () => () => undefined },
    sessionOf: (_: ProjectId, pane?: PaneState) => {
      if (pane?.args.host === "gone")
        throw new Unreachable("gone is away", "gone")
      return { status: { state: "open" }, commandAt }
    },
    machines: () => [
      {
        projects: [HOME, SITE].map((id) => ({ id, trusted: id !== untrusted })),
      },
      { host: "old", named: { name: "Old" }, projects: [] },
    ],
    run: () => undefined,
    here: { get: () => ({ pane: null }), subscribe: () => () => undefined },
    top: (part: string, args: Args, answer: (yes: boolean) => void) => {
      tops.push([part, args])
      answers.push(answer)
    },
  } as unknown as WindowApi
  return { window, sent, tops, answers }
}

const LISTS = {
  [HOME]: [arc("banda", { every: true }), arc("cloud")],
  [SITE]: [item("a", { parent: "banda" }), item("b", { parent: "banda" })],
} as Lists
const at = (lists: Lists, id: string) => {
  for (const [project, items] of Object.entries(lists))
    for (const listed of items)
      if (listed.id === id) return { project: project as ProjectId, listed }
  throw new Error(id)
}
const hand = (window: WindowApi, lists = LISTS) =>
  handWork(
    window,
    at(lists, "banda"),
    leavesOf(lists, at(lists, "banda"), trustedOn(window.machines())),
    at(lists, "cloud")
  )
const action = (id: string) => threadItems.find((one) => one.id === id)!

beforeEach(() => {
  said.toasts = []
  said.errors = []
})

test("its work goes to the Arc picked: that it is told of what it leads first, then each Task, then that it is told of every Task, and the one that goes is told no more", async () => {
  const { window, sent } = fake(LISTS)
  expect(await hand(window)).toBeUndefined()
  expect(sent).toEqual([
    "agents.hear cloud started",
    "agents.hand_on a cloud",
    "agents.hand_on b cloud",
    "agents.hear cloud person",
    "agents.stop_waiting banda",
  ])
  expect(said.toasts).toEqual(["Its work went to cloud"])
})

test("one Task refused is named with why, and the Arc is still told of every Task, as the one picked is not", async () => {
  const { window, sent } = fake(LISTS, (method, of) =>
    method === "agents.hand_on" && of === "b"
      ? new Refused({ code: "conflict", message: "Not now." })
      : undefined
  )
  expect(await hand(window)).toBe("“b”: Not now.")
  expect(sent).toEqual([
    "agents.hear cloud started",
    "agents.hand_on a cloud",
    "agents.hand_on b cloud",
  ])
  expect(said.toasts).toEqual([])
})

test("nothing goes while a machine of it is away: the Arc's own, or a Task's", async () => {
  const [banda, cloud] = LISTS[HOME]!
  const [a, b] = LISTS[SITE]!
  const away = (one: Listed) =>
    ({ ...one, pane: { ...one.pane, args: { host: "gone" } } }) as Listed
  for (const more of [
    { [HOME]: [away(banda), cloud] },
    { [SITE]: [a, away(b)] },
  ]) {
    const lists = { ...LISTS, ...more } as Lists
    const { window, sent } = fake(lists)
    expect(await hand(window, lists)).toBe("gone: handing on was not sent.")
    expect(sent).toEqual([])
  }
})

test("an Arc that names its Projects is told of what it leads too, in any Project", async () => {
  const of = async (arc: Listed["arc"]) => {
    const [banda, cloud] = LISTS[HOME]!
    const lists = { ...LISTS, [HOME]: [banda, { ...cloud, arc }] } as Lists
    const { window, sent } = fake(lists)
    await hand(window, lists)
    return sent.filter((one) => one.startsWith("agents.hear"))
  }
  const started = "agents.hear cloud started"
  expect(await of({ hears: [HOME] })).toEqual([
    started,
    "agents.hear cloud person",
  ])
  expect(await of({ every: true, hears: [HOME] })).toEqual([started])
  expect(await of({ every: true })).toEqual([])
})

test("an Arc that may not be told of every Task is given none; a machine of an older Banda says so", async () => {
  const no = fake(
    LISTS,
    () => new Refused({ code: "conflict", message: "No." })
  )
  expect(await hand(no.window)).toBe("“cloud”: No.")
  expect(no.sent).toEqual(["agents.hear cloud started"])

  const lists = {
    ...LISTS,
    [SITE]: [
      item("a", { parent: "banda", host: "old" }),
      item("b", { parent: "banda", host: "old" }),
    ],
  } as Lists
  const { window } = fake(lists, (method, of) =>
    of === "a" || of === "b"
      ? new Refused({ code: "invalid", message: "no", unknown: method })
      : undefined
  )
  expect(await hand(window, lists)).toBe(
    "Old runs an older Banda: update it to hand an Arc's work on. 1 more was not handed on."
  )
})

test("an Arc of a Project not trusted hears nothing, so it stands for none and takes no work", async () => {
  const lists = {
    [HOME]: [arc("banda", { every: true })],
    [SITE]: [arc("cloud", { every: true })],
  } as Lists
  const trusts = fake(lists)
  const archives = { project: HOME, item: "banda", archived: true }
  action("agents.archive-task").run(trusts.window, archives)
  expect(trusts.sent).toEqual(["agents.archive banda"])
  const not = fake(lists, undefined, SITE)
  action("agents.archive-task").run(not.window, archives)
  expect(not.tops).toHaveLength(1)
  expect(not.sent).toEqual([])
})

test("an Arc archived or turned back asks first where something is lost, and says to who asked whether it went; else it goes at once", async () => {
  const { window, sent, tops, answers } = fake(LISTS)
  const archive = action("agents.archive-task")
  const report = vi.fn()
  const banda = { project: HOME, item: "banda" }
  archive.run(window, { ...banda, archived: true }, report)
  expect(sent).toEqual([])
  expect(tops).toEqual([[LEAVING, { ...banda, how: "archive" }]])
  answers[0]!(false)
  await expect(report.mock.calls[0]![0]).resolves.toBe(false)

  makeArc.run(window, { project: HOME, task: "banda", arc: false })
  expect(tops[1]).toEqual([LEAVING, { ...banda, how: "back" }])
  expect(sent).toEqual([])
  answers[1]!(true)
  expect(sent).toEqual(["agents.make_arc banda"])

  // Nothing is lost with this one.
  archive.run(window, { project: HOME, item: "cloud", archived: true })
  expect(sent).toEqual(["agents.make_arc banda", "agents.archive cloud"])
  expect(tops).toHaveLength(2)
})

test("an Arc is deleted once its work is handed on, and not where any of it is refused", async () => {
  const lists = {
    ...LISTS,
    [HOME]: [arc("banda", {}, { archived: true }), arc("cloud")],
  } as Lists
  const remove = action("agents.delete-task")
  const asks = { project: HOME, item: "banda", to: "cloud" }
  const goes = fake(lists)
  remove.run(goes.window, asks)
  await vi.waitFor(() =>
    expect(goes.sent).toEqual([
      "agents.hear cloud started",
      "agents.hand_on a cloud",
      "agents.hand_on b cloud",
      "agents.delete banda",
    ])
  )
  const stays = fake(lists, (_, of) =>
    of === "a"
      ? new Refused({ code: "conflict", message: "Not now." })
      : undefined
  )
  remove.run(stays.window, asks)
  await vi.waitFor(() => expect(said.errors).toEqual(["“a”: Not now."]))
  expect(stays.sent).not.toContain("agents.delete banda")

  // Brought back or at work since it was asked: its work stays with it.
  const can = { delete: false } as Listed["can"]
  const busy = fake({
    ...lists,
    [HOME]: [arc("banda", {}, { can }), arc("cloud")],
  } as Lists)
  remove.run(busy.window, asks)
  await vi.waitFor(() => expect(said.errors).toHaveLength(2))
  expect(busy.sent).toEqual([])
})
