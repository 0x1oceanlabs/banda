import { type Engine, Lost, type ProjectId, Refused } from "@banda/contract"
import { expect, test, vi } from "vitest"
import { copyHolding } from "./copies"

const P = "p" as ProjectId
const COPIES = [
  { name: "c1", folder: "/copies/c1" },
  { name: "c2", folder: "/copies/c2" },
]
const on = (call: () => Promise<unknown>) => ({ call }) as unknown as Engine

test("a path's Copy is the one whose folder holds it (#3903)", async () => {
  const engine = on(async () => COPIES)
  expect(await copyHolding(engine, P, "/copies/c2/src/a.ts")).toBe("c2")
  expect(await copyHolding(engine, P, "/copies/c1")).toBe("c1")
  expect(await copyHolding(engine, P, "/copies/c10/a.ts")).toBeUndefined()
  expect(await copyHolding(engine, P, "/work/a.ts")).toBeUndefined()
  const windows = on(async () => [{ name: "c1", folder: "C:\\copies\\c1" }])
  expect(await copyHolding(windows, P, "C:\\copies\\c1\\a.ts")).toBe("c1")
})

test("one from the Project's folder is in none, and nothing is asked", async () => {
  const call = vi.fn(async () => COPIES)
  expect(await copyHolding(on(call), P, "src/a.ts")).toBeUndefined()
  expect(call).not.toHaveBeenCalled()
})

test("a list refused names none, and an answer lost is the asker's to say", async () => {
  const refused = on(async () => {
    throw new Refused({ code: "unknown_method", message: "no" } as never)
  })
  expect(await copyHolding(refused, P, "/copies/c1/a.ts")).toBeUndefined()
  const lost = on(async () => {
    throw new Lost()
  })
  await expect(copyHolding(lost, P, "/copies/c1/a.ts")).rejects.toThrow(Lost)
})
