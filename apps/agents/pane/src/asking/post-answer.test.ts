import type { Field } from "@banda/contract/agents"
import { expect, test } from "vitest"
import type { Values } from "./form"
import { pageName, postAnswer } from "./post-answer"
import cases from "./post-answer.cases.json"

/** The card shows the answer the engine posts, case by case: the
 * engine's test writes it (`posts.rs`), and this makes it again (#4297). */
test("the card's answer is the engine's", () => {
  expect(cases.length).toBeGreaterThan(0)
  for (const { form, values, answer } of cases) {
    const made = postAnswer(form as Field[], values as Values)
    expect(made ?? null).toBe(answer)
  }
})

test("a page is named by its repository and number", () => {
  const pull = "https://github.com/o/r/pull/8"
  expect(pageName(pull)).toBe("o/r#8")
  expect(pageName("https://github.com/o/r/issues/12")).toBe("o/r#12")
  expect(pageName("https://example.com/x")).toBe("https://example.com/x")
})
