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
      harnesses,
      "codex"
    )
  ).toBe("Work is out: new Tasks start on Codex till Work has room.")
  expect(
    startsOnWords(
      { id: "work", default: "work", out, fallback: false },
      harnesses,
      "codex"
    )
  ).toBe(
    "Work is out: new Tasks start on it still, as no signed-in fallback has room."
  )
  expect(
    startsOnWords(
      { id: "work", default: "work", fallback: false },
      harnesses,
      "codex"
    )
  ).toBeUndefined()
})

test("a default whose account is stopped says why, and no time", () => {
  for (const [account, is] of [
    ["on_hold", "is on hold"],
    ["billing", "has a billing issue"],
  ] as const) {
    // A window of it spent too lends it no reset.
    const out = { until: 5, account, signed_out: false }
    const starts = { id: "codex", default: "work", out, fallback: true }
    expect(startsOnWords(starts, harnesses, "codex")).toBe(
      `Work's account ${is}: new Tasks start on Codex for now.`
    )
    expect(
      startsOnWords(
        { ...starts, id: "work", fallback: false },
        harnesses,
        "codex"
      )
    ).toBe(
      `Work's account ${is}: new Tasks start on it still, as no signed-in fallback has room.`
    )
    // Signed out since, that is what is to be done first.
    const signedOut = { ...out, signed_out: true }
    expect(
      startsOnWords({ ...starts, out: signedOut }, harnesses, "codex")
    ).toMatch(/^Work is signed out: /)
  }
  // One a later engine names is out, as before.
  const out = { account: "closed" as "billing", signed_out: false }
  expect(
    startsOnWords(
      { id: "codex", default: "work", out, fallback: true },
      harnesses,
      "codex"
    )
  ).toBe("Work is out: new Tasks start on Codex till Work has room.")
})

test("a signed-out default is said as one", () => {
  const out = { signed_out: true }
  expect(
    startsOnWords(
      { id: "codex", default: "work", out, fallback: true },
      harnesses,
      "codex"
    )
  ).toBe(
    "Work is signed out: new Tasks start on Codex till Work signs in again."
  )
})

test("with no fallback chosen, none is spoken of", () => {
  const starts = { id: "work", default: "work", fallback: false }
  const says = (signed_out: boolean) =>
    startsOnWords({ ...starts, out: { signed_out } }, harnesses, undefined)
  expect(says(false)).toBe("Work is out: new Tasks start on it still.")
  expect(says(true)).toBe("Work is signed out: new Tasks start on it still.")
})
