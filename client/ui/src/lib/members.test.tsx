// @vitest-environment happy-dom
import {
  type Engine,
  type Member,
  type PersonId,
  Refused,
} from "@banda/contract"
import type { Reach } from "@banda/core/react"
import { act } from "react"
import { createRoot } from "react-dom/client"
import { afterEach, beforeEach, expect, test, vi } from "vitest"
import { useMember } from "./members"

const flags = globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }
beforeEach(() => {
  flags.IS_REACT_ACT_ENVIRONMENT = true
})
const mounted: ReturnType<typeof createRoot>[] = []
afterEach(() => {
  for (const root of mounted.splice(0)) act(() => root.unmount())
})

const ANN = "ann" as PersonId
const BOB = "bob" as PersonId
const MEMBERS = [
  { person: ANN, role: "member", name: "Ann" },
  { person: BOB, role: "member", name: "Bob" },
] as Member[]

/** A machine whose members read as `answers` say, one a read. */
function machine(...answers: (readonly Member[] | Error)[]) {
  const read = { times: 0 }
  const engine = {
    call: async () => {
      const said = answers[read.times++]
      if (said instanceof Error) throw said
      return said
    },
  } as unknown as Engine
  return { read, engine }
}

function Name({ reach, person }: { reach: Reach; person?: PersonId }) {
  return <i>{useMember(reach, person)?.name ?? "?"}</i>
}

async function draw(reach: Reach, ...people: (PersonId | undefined)[]) {
  const box = document.createElement("div")
  const root = createRoot(box)
  mounted.push(root)
  const show = (reach: Reach) =>
    act(async () =>
      root.render(
        people.map((person, i) => <Name key={i} {...{ reach, person }} />)
      )
    )
  await show(reach)
  return {
    said: () => [...box.querySelectorAll("i")].map((i) => i.textContent),
    show,
  }
}

test("rows drawn together read their machine's members once", async () => {
  const { read, engine } = machine(MEMBERS)
  const rows = await draw({ engine }, ANN, BOB, undefined, "gone" as PersonId)
  expect(rows.said()).toEqual(["Ann", "Bob", "?", "?"])
  expect(read.times).toBe(1)
})

test("a row of the Person's own Arc reads none", async () => {
  const { read, engine } = machine(MEMBERS)
  await draw({ engine }, undefined)
  expect(read.times).toBe(0)
})

test("a read a broken connection cut is made again while its row is drawn", async () => {
  vi.useFakeTimers()
  try {
    const { read, engine } = machine(new Error("closed"), MEMBERS)
    const rows = await draw({ engine }, ANN)
    expect(rows.said()).toEqual(["?"])
    await act(async () => vi.advanceTimersByTimeAsync(500))
    expect(rows.said()).toEqual(["Ann"])
    expect(read.times).toBe(2)
  } finally {
    vi.useRealTimers()
  }
})

test("a connection no row is drawn from is read no more", async () => {
  vi.useFakeTimers()
  try {
    const { read, engine } = machine(new Error("closed"), MEMBERS)
    const rows = await draw({ engine }, ANN)
    await rows.show({ engine: machine(MEMBERS).engine })
    await act(async () => vi.advanceTimersByTimeAsync(5000))
    expect(read.times).toBe(1)
  } finally {
    vi.useRealTimers()
  }
})

test("a read that was refused is asked again by the next row drawn", async () => {
  const refused = new Refused({ code: "forbidden", message: "No." })
  const { read, engine } = machine(refused, MEMBERS)
  expect((await draw({ engine }, ANN)).said()).toEqual(["?"])
  expect(read.times).toBe(1)
  expect((await draw({ engine }, ANN)).said()).toEqual(["Ann"])
})

test("a machine out of reach keeps the names it said, and says them anew once back", async () => {
  const renamed = [{ ...MEMBERS[0], name: "Anna" }] as Member[]
  const { read, engine } = machine(MEMBERS, renamed)
  const at = (state: string) =>
    ({ host: "h", shown: { state: { state } }, engine }) as unknown as Reach
  const rows = await draw(at("live"), ANN)
  expect(rows.said()).toEqual(["Ann"])
  await rows.show(at("away"))
  expect(rows.said()).toEqual(["Ann"])
  expect(read.times).toBe(1)
  await rows.show(at("live"))
  expect(rows.said()).toEqual(["Anna"])
})
