import type { TurnView } from "@banda/contract/agents"
import { expect, test } from "vitest"
import { settledTurn } from "./marks"
import { NOTHING } from "../thread/state"

test("the turn a Person sees settled is the latest that began and ended", () => {
  const turn = (id: string, state: TurnView["state"]): TurnView => ({
    id,
    message: "m",
    state,
    can: NOTHING,
  })
  expect(settledTurn([])).toBeUndefined()
  expect(settledTurn([turn("u1", "done"), turn("u2", "running")])).toBe(
    undefined
  )
  expect(
    settledTurn([
      turn("u1", "failed"),
      turn("u2", "withdrawn"),
      turn("u3", "queued"),
    ])
  ).toBe("u1")
})
