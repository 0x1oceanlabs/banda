import { expect, test } from "vitest"
import { folderWords, usualWords } from "./WorksIn"

test("the line says where a new Task will work, by its Project's name", () => {
  expect(folderWords("site")).toBe("site's folder")
})

test("the menu's foot says how the Project's new Tasks start", () => {
  expect(usualWords(false, "banda")).toBe(
    "New Tasks in banda start in its folder"
  )
  expect(usualWords(true, "banda")).toBe("New Tasks in banda start in a copy")
  expect(usualWords(true, undefined)).toBe("New Tasks here start in a copy")
})
