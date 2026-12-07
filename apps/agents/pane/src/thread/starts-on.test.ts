import { expect, test } from "vitest"
import type { HarnessView } from "@banda/contract/harnesses"
import { startsOnWords } from "./starts-on"

// Where a new Thread starts is its machine's engine's answer (ADR 0167,
// decision 5), tested there (`accounts/starts.rs`); the window says it.
const entry = (id: string) =>
  ({
    id,
    name: id[0]!.toUpperCase() + id.slice(1),
    enabled: true,
  }) as HarnessView
const harnesses = [entry("claude"), entry("work"), entry("codex")]

test("the settings say where new Threads start while the default is out", () => {
  const out = { until: undefined, signed_out: false }
  expect(
    startsOnWords(
      { id: "codex", default: "work", out, fallback: true },
      harnesses
    )
  ).toBe("Work is out: new Tasks start on Codex till Work has room.")
  expect(
    startsOnWords(
      { id: "work", default: "work", out, fallback: false },
      harnesses
    )
  ).toBe(
    "Work is out: new Tasks start on it still, as no signed-in fallback has room."
  )
  expect(
    startsOnWords({ id: "work", default: "work", fallback: false }, harnesses)
  ).toBeUndefined()
})

test("a signed-out default is said as one", () => {
  const out = { signed_out: true }
  expect(
    startsOnWords(
      { id: "codex", default: "work", out, fallback: true },
      harnesses
    )
  ).toBe(
    "Work is signed out: new Tasks start on Codex till Work signs in again."
  )
})
