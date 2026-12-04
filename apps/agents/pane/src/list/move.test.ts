import { type Engine, type ProjectId, Refused } from "@banda/contract"
import type { ThreadId } from "@banda/contract/agents"
import { expect, test } from "vitest"
import { ask, type Looked, look, type Way } from "./move"

const THREAD = "t1" as ThreadId
const [HERE, THERE] = ["s1" as ProjectId, "s2" as ProjectId]

type Asked = [machine: string, method: string, params: Record<string, unknown>]

/**
 * Two machines' engines, which answer as engines do and keep what they
 * were asked, in order: `answers` by method, a value or what makes one of
 * the params; an `Error` there is thrown.
 */
function machines(
  answers: Record<string, unknown> = {},
  folders = { m1pro: {}, devbox: {} } as Record<string, object>
) {
  const asked: Asked[] = []
  const answer = (machine: string, method: string, params: object) => {
    asked.push([machine, method, params as Record<string, unknown>])
    const given = answers[`${machine}:${method}`] ?? answers[method]
    if (given instanceof Error) return Promise.reject(given)
    if (given !== undefined)
      return Promise.resolve(
        typeof given === "function" ? given(params) : given
      )
    switch (method) {
      case "git.folder_for":
        return Promise.resolve({
          git: true,
          free: true,
          tips: ["c2", "c1"],
          has: machine === "devbox" ? ["c1"] : [],
          ...folders[machine],
        })
      case "git.status":
        return Promise.resolve({ branch: "feat/x", files: [{}, {}], ahead: 1 })
      default:
        return Promise.resolve(null)
    }
  }
  const engine = (machine: string) =>
    ({
      call: (method: string, params: object) => answer(machine, method, params),
      commandAt: (method: string, params: object) =>
        answer(machine, method, params).then((answer) => ({ answer, at: 1 })),
    }) as unknown as Engine
  const way: Way = {
    thread: THREAD,
    from: {
      engine: engine("m1pro"),
      project: HERE,
      machine: "m1pro",
      name: "banda",
    },
    to: {
      engine: engine("devbox"),
      project: THERE,
      machine: "devbox",
      name: "banda",
      host: "dev",
    },
  }
  const methods = () => asked.map(([machine, method]) => `${machine} ${method}`)
  return { way, asked, methods }
}

const goes: Looked = {
  kind: "goes",
  branch: "feat/x",
  changed: 2,
  ahead: 1,
  have: ["c1"],
}

test("both folders are asked, and the folder's work goes when they are one repository and the other is free", async () => {
  const { way, asked } = machines()
  expect(await look(way)).toEqual(goes)
  // The other folder is asked for the commits this one names.
  expect(asked[1]).toEqual([
    "devbox",
    "git.folder_for",
    { commits: ["c2", "c1"] },
  ])
})

test("the Thread moves alone where a folder is no repository, or the other has none of its commits", async () => {
  const stays = async (folders: Record<string, object>) => {
    const looked = await look(machines({}, folders).way)
    return looked.kind === "stays" ? looked.why : looked
  }
  expect(await stays({ m1pro: { git: false } })).toBe(
    "This folder is not a git repository, so the code stays on m1pro."
  )
  expect(await stays({ devbox: { git: false } })).toBe(
    "banda on devbox is not a git repository, so the code stays on m1pro."
  )
  expect(await stays({ devbox: { has: [] } })).toBe(
    "banda on devbox has none of this branch's commits, so the code stays on m1pro."
  )
  // An engine whose Git App is off has no such method.
  const off = new Refused({ code: "not_found", message: "No such method." })
  const looked = await look(machines({ "m1pro:git.folder_for": off }).way)
  expect(looked).toEqual({
    kind: "stays",
    why: "Git is off for this Project, so the code stays on m1pro.",
  })
})

test("a folder there with changes of its own refuses the move, and nothing is packed", async () => {
  const { way, methods } = machines({}, { devbox: { free: false } })
  const looked = await look(way)
  expect(looked).toEqual({
    kind: "refused",
    why: "banda on devbox has changes that are not committed: commit or stash them there, then move the Task.",
  })
  expect(methods().some((asked) => asked.includes("pack"))).toBe(false)
})

test("a move to another machine has it expect the Thread's, then asks the Thread's engine with what it answered", async () => {
  const { way, asked } = machines({
    "devices.list": { host_key: "k-m1pro" },
    "devices.expect": {
      guest: { id: "g1" },
      host_key: "k-devbox",
      doors: ["https://devbox.example.ts.net"],
      port: 4100,
    },
  })
  await ask(way, { message: " go on there ", stop: true })
  expect(asked).toEqual([
    ["m1pro", "devices.list", {}],
    [
      "devbox",
      "devices.expect",
      { key: "k-m1pro", name: "m1pro", project: THERE },
    ],
    [
      "m1pro",
      "agents.move_to",
      {
        thread: THREAD,
        project: THERE,
        name: "banda",
        there: {
          machine: "devbox",
          // The name this machine's hosts.toml has it under.
          host: "dev",
          host_key: "k-devbox",
          device: "g1",
          project: THERE,
          doors: ["https://devbox.example.ts.net"],
          port: 4100,
        },
        message: "go on there",
        stop: true,
      },
    ],
  ])
})

test("a move within a machine asks its engine alone, and one the other machine does not expect is not asked", async () => {
  const { way, asked } = machines()
  const beside = { ...way, to: { ...way.from, project: THERE, name: "notes" } }
  await ask(beside)
  expect(asked).toEqual([
    [
      "m1pro",
      "agents.move_to",
      { thread: THREAD, project: THERE, name: "notes" },
    ],
  ])
  const refuses = machines({
    "devices.list": { host_key: "k" },
    "devices.expect": new Error("No such Project."),
  })
  await expect(ask(refuses.way)).rejects.toThrow("No such Project.")
  expect(refuses.methods()).toEqual([
    "m1pro devices.list",
    "devbox devices.expect",
  ])
})
