import type { MarkState } from "@banda/ui/lib/mark-state"
import type { Stand } from "@banda/ui/status"
import { expect, test } from "vitest"
import { actsOf } from "./acts"

const acts = (stand: Stand, mark: MarkState) => actsOf(stand, { mark })

test("each place offers d10's acts, Later first (ADR 0098, decision 10)", () => {
  // Your turn: Asks can only be put off; Done, Failed and Woke archive too.
  expect(acts("turn", "asking")).toEqual(["later"])
  expect(acts("turn", "done")).toEqual(["later", "archive"])
  expect(acts("turn", "failed")).toEqual(["later", "archive"])
  expect(acts("turn", "idle")).toEqual(["later", "archive"])
  expect(acts("open", "idle")).toEqual(["later", "archive"])
  // At work: Later, whose picker offers "When it's done" first.
  expect(acts("working", "working")).toEqual(["later"])
  expect(acts("later", "idle")).toEqual(["wake"])
  expect(acts("later", "asking")).toEqual(["wake"])
  expect(acts("archived", "idle")).toEqual(["unarchive"])
  expect(actsOf("archived", { mark: "idle", archived: "closed" })).toEqual([])
  // A held message from an untrusted Project can call on a closed Task.
  expect(actsOf("turn", { mark: "asking", archived: "closed" })).toEqual([])
})

test("a Woke card that asks again is never archived while it asks (decision 11)", () => {
  expect(acts("turn", "asking")).not.toContain("archive")
})

test("its engine's word wins: no Archive where it says none (P1-11)", () => {
  const can = { archive: false, delete: false, pin: true }
  expect(actsOf("turn", { mark: "done", can })).toEqual(["later"])
  expect(actsOf("open", { mark: "idle", arc: { main: true } })).toEqual([
    "later",
  ])
})

test("a card its Person only reads offers no act (#4286)", () => {
  for (const stand of ["turn", "open", "working", "later", "archived"] as const)
    expect(actsOf(stand, { mark: "idle", manages: false })).toEqual([])
})
