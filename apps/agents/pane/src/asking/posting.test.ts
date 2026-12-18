import type { Field } from "@banda/contract/agents"
import { expect, test } from "vitest"
import type { Values } from "./form"
import { pageName, pageNumber, postAnswer, postWords } from "./posting"
import cases from "./posting.cases.json"

/** The card shows the words the engine posts, case by case: the engine's
 * test writes them (`posts.rs`), and these make them again (#4297). */
test("the card's words are the engine's", () => {
  expect(cases.length).toBeGreaterThan(0)
  for (const { title, form, values, words } of cases) {
    const answer = postAnswer(form as Field[], values as Values)
    expect(answer === undefined ? null : postWords(title, answer)).toBe(words)
  }
})

test("a page is named by its repository and number", () => {
  const pull = "https://github.com/o/r/pull/8"
  expect(pageName(pull)).toBe("o/r#8")
  expect(pageNumber("https://github.com/o/r/issues/12")).toBe("#12")
  expect(pageName("https://example.com/x")).toBe("https://example.com/x")
})
