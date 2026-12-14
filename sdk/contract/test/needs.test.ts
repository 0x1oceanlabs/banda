import { expect, test } from "vitest"
import { Needs, lacks } from "../src/needs"

const WORDS =
  "Banda on arc is 0.2554.0, older than this window's 0.2700.0: update Banda on arc."

/** A window's needs, welcomed by an engine on arc at `version`. */
function welcomed(version: string): Needs {
  const needs = new Needs(() => Promise.resolve(null))
  needs.welcomed({ named: { name: "arc" } as never, version }, false)
  return needs
}

test("a call an older engine does not take says which Banda to update, by the name it gives (ADR 0183, decision 4)", () => {
  const needs = welcomed("0.2554.0")
  const param = {
    code: "invalid" as const,
    message: "The call's parameters do not fit: the method takes no `role`.",
    unknown: "role",
  }
  expect(needs.said(param, "agents.tasks", "0.2700.0")).toEqual({
    ...param,
    message: WORDS,
  })
  const method = {
    code: "invalid" as const,
    message: 'There is no method "members.list".',
    unknown: "members.list",
  }
  expect(needs.said(method, "members.list", "0.2700.0")).toEqual({
    ...method,
    message: WORDS,
  })
  // Words alone are never read: a refusal that names nothing is as it
  // came (P4-3, #3387).
  const words = { code: "invalid" as const, message: method.message }
  expect(needs.said(words, "members.list", "0.2700.0")).toBe(words)
  // A method no Banda has is the engine's to say: mistyped, say.
  const typo = { ...method, unknown: "agnets.tasks" }
  expect(needs.said(typo, "agnets.tasks", "0.2700.0")).toBe(typo)
  // Any other refusal is as it came; so is one of an engine as new, and
  // any where this window's build says no version.
  const other = { code: "not_found" as const, message: "No such Task." }
  expect(needs.said(other, "agents.tasks", "0.2700.0")).toBe(other)
  expect(welcomed("0.2700.0").said(param, "agents.tasks", "0.2700.0")).toBe(
    param
  )
  expect(needs.said(param, "agents.tasks", "")).toBe(param)
})

test("an engine without a method says so by its name; its words, or a refusal of the method's own, are not that", () => {
  const none = 'There is no method "agents.upload".'
  expect(
    lacks(
      { code: "invalid", message: "Update Banda.", unknown: "agents.upload" },
      "agents.upload"
    )
  ).toBe(true)
  expect(lacks({ code: "invalid", message: none }, "agents.upload")).toBe(false)
  expect(
    lacks(
      { code: "invalid", message: none, unknown: "agents.upload" },
      "agents.keep"
    )
  ).toBe(false)
  expect(
    lacks(
      { code: "invalid", message: "A file can be at most 20 MB." },
      "agents.upload"
    )
  ).toBe(false)
})
